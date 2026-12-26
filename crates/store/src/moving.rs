//! Moving titles from one source to another.

use yomimi_core::{SourceEntry, SourceMove, SourceTitle};

use crate::{Store, now};

impl Store {
    /// Every source with matched or bookmarked titles, and how many.
    pub async fn source_usage(&self) -> anyhow::Result<Vec<(String, i64)>> {
        Ok(sqlx::query_as(
            "SELECT source_id, COUNT(*) FROM (SELECT source_id FROM source_links UNION ALL SELECT source_id FROM bookmarks)
             GROUP BY source_id ORDER BY COUNT(*) DESC, source_id",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn titles_on_source(&self, source_id: &str) -> anyhow::Result<Vec<SourceTitle>> {
        let links: Vec<(i64, String, String, Option<f64>)> = sqlx::query_as(
            "SELECT s.media_id, s.entry_id, s.entry_title, l.progress FROM source_links s
             LEFT JOIN library l ON l.media_id = s.media_id WHERE s.source_id = ? ORDER BY s.entry_title COLLATE NOCASE",
        )
        .bind(source_id)
        .fetch_all(&self.pool)
        .await?;
        let mut out: Vec<SourceTitle> = links
            .into_iter()
            .map(|(media_id, id, title, chapter)| SourceTitle {
                media_id: Some(media_id),
                entry: SourceEntry {
                    id,
                    title,
                    cover: None,
                },
                chapter: chapter.filter(|c| *c > 0.0),
            })
            .collect();
        out.extend(
            self.bookmarks()
                .await?
                .into_iter()
                .filter(|b| b.source_id == source_id)
                .map(|b| SourceTitle {
                    media_id: None,
                    entry: b.entry,
                    chapter: b.seen,
                }),
        );
        Ok(out)
    }

    /// Moves titles in one go: if one fails, none are moved. Returns how many were still there to move.
    pub async fn move_titles(
        &self,
        from: &str,
        to: &str,
        moves: &[SourceMove],
    ) -> anyhow::Result<usize> {
        anyhow::ensure!(from != to, "Choose a different source to move to.");
        let mut tx = self.pool.begin().await?;
        let mut moved = 0;
        for m in moves {
            let done = if let Some(media_id) = m.media_id {
                let gone = sqlx::query("DELETE FROM source_links WHERE media_id = ? AND source_id = ? AND entry_id = ?")
                    .bind(media_id)
                    .bind(from)
                    .bind(&m.entry_id)
                    .execute(&mut *tx)
                    .await?;
                if gone.rows_affected() > 0 {
                    sqlx::query(
                        "INSERT INTO source_links (media_id, source_id, entry_id, entry_title) VALUES (?, ?, ?, ?)
                         ON CONFLICT(media_id, source_id) DO UPDATE SET entry_id = excluded.entry_id, entry_title = excluded.entry_title",
                    )
                    .bind(media_id)
                    .bind(to)
                    .bind(&m.to.id)
                    .bind(&m.to.title)
                    .execute(&mut *tx)
                    .await?;
                }
                gone.rows_affected() > 0
            } else {
                // Without the new source's chapters, the last known one stands in, so nothing is marked new.
                let old: Option<(Option<String>, Option<f64>, i64)> =
                    sqlx::query_as("DELETE FROM bookmarks WHERE source_id = ? AND entry_id = ? RETURNING cover, seen, added_at")
                        .bind(from)
                        .bind(&m.entry_id)
                        .fetch_optional(&mut *tx)
                        .await?;
                if let Some((cover, seen, added_at)) = &old {
                    sqlx::query(
                        "INSERT INTO bookmarks (source_id, entry_id, title, cover, seen, latest, added_at) VALUES (?, ?, ?, ?, ?, ?, ?)
                         ON CONFLICT(source_id, entry_id) DO UPDATE SET
                           seen = MAX(COALESCE(bookmarks.seen, excluded.seen), COALESCE(excluded.seen, bookmarks.seen)),
                           latest = MAX(COALESCE(bookmarks.latest, excluded.latest), COALESCE(excluded.latest, bookmarks.latest))",
                    )
                    .bind(to)
                    .bind(&m.to.id)
                    .bind(&m.to.title)
                    .bind(m.to.cover.as_ref().or(cover.as_ref()))
                    .bind(seen)
                    .bind(m.latest.or(*seen))
                    .bind(if *added_at > 0 { *added_at } else { now() })
                    .execute(&mut *tx)
                    .await?;
                    for sql in [
                        "UPDATE OR REPLACE follows SET source_id = ?, entry_id = ? WHERE source_id = ? AND entry_id = ?",
                        "UPDATE OR REPLACE follow_chapters SET source_id = ?, entry_id = ? WHERE source_id = ? AND entry_id = ?",
                    ] {
                        sqlx::query(sql)
                            .bind(to)
                            .bind(&m.to.id)
                            .bind(from)
                            .bind(&m.entry_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                }
                old.is_some()
            };
            moved += usize::from(done);
        }
        tx.commit().await?;
        Ok(moved)
    }
}
