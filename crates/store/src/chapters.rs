//! New chapters found on the sources titles are matched to or bookmarked on.

use sqlx::Row;
use yomimi_core::{Chapter, ChapterUpdate, MediaSummary, SourceEntry};

use crate::Store;

/// How long new chapters stay listed.
const DAYS_KEPT: i64 = 60;
/// Most to list from one check of one title, in case a source renumbers everything.
const MAX_NEW: usize = 100;

impl Store {
    /// Compares a title's chapters with the last check and lists the new ones, which it returns.
    /// The first check only remembers where the title is.
    pub async fn record_chapters(
        &self,
        source_id: &str,
        entry: &SourceEntry,
        media_id: Option<i64>,
        chapters: &[Chapter],
        at: i64,
    ) -> anyhow::Result<Vec<f64>> {
        let Some(newest) = chapters
            .iter()
            .map(|c| c.number)
            .filter(|n| n.is_finite())
            .reduce(f64::max)
        else {
            return Ok(vec![]);
        };
        let mut tx = self.pool.begin().await?;
        let known: Option<f64> = sqlx::query_scalar(
            "SELECT newest FROM chapter_checks WHERE source_id = ? AND entry_id = ?",
        )
        .bind(source_id)
        .bind(&entry.id)
        .fetch_optional(&mut *tx)
        .await?;
        let mut fresh: Vec<&Chapter> = match known {
            Some(k) => chapters
                .iter()
                .filter(|c| c.number.is_finite() && c.number > k)
                .collect(),
            None => vec![],
        };
        // Several groups can release the same chapter.
        fresh.sort_by(|a, b| a.number.total_cmp(&b.number));
        fresh.dedup_by(|a, b| a.number == b.number);
        let fresh = &fresh[fresh.len().saturating_sub(MAX_NEW)..];
        for c in fresh {
            sqlx::query(
                "INSERT OR IGNORE INTO chapter_updates (source_id, entry_id, media_id, title, cover, number, chapter_title, found_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(source_id)
            .bind(&entry.id)
            .bind(media_id)
            .bind(&entry.title)
            .bind(&entry.cover)
            .bind(c.number)
            .bind(&c.title)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "INSERT INTO chapter_checks (source_id, entry_id, newest) VALUES (?, ?, ?)
             ON CONFLICT(source_id, entry_id) DO UPDATE SET newest = MAX(newest, excluded.newest)",
        )
        .bind(source_id)
        .bind(&entry.id)
        .bind(newest)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM chapter_updates WHERE found_at < ?")
            .bind(at - DAYS_KEPT * 86_400)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(fresh.iter().map(|c| c.number).collect())
    }

    /// New chapters of titles still in the library or bookmarked, latest first.
    pub async fn chapter_updates(&self) -> anyhow::Result<Vec<ChapterUpdate>> {
        let rows = sqlx::query(
            "SELECT u.*, m.summary, COALESCE(u.number <= CASE WHEN u.media_id IS NULL THEN b.seen ELSE l.progress END, 0) AS read
             FROM chapter_updates u
             LEFT JOIN library l ON l.media_id = u.media_id
             LEFT JOIN media m ON m.id = l.media_id
             LEFT JOIN bookmarks b ON u.media_id IS NULL AND b.source_id = u.source_id AND b.entry_id = u.entry_id
             WHERE l.media_id IS NOT NULL OR b.entry_id IS NOT NULL
             ORDER BY u.found_at DESC, u.source_id, u.entry_id, u.number DESC LIMIT 500",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| ChapterUpdate {
                source_id: r.get("source_id"),
                source_name: String::new(),
                entry: SourceEntry {
                    id: r.get("entry_id"),
                    title: r.get("title"),
                    cover: r.get("cover"),
                },
                media: r
                    .get::<Option<String>, _>("summary")
                    .and_then(|s| serde_json::from_str::<MediaSummary>(&s).ok()),
                number: r.get("number"),
                chapter_title: r.get("chapter_title"),
                found_at: r.get("found_at"),
                read: r.get("read"),
            })
            .collect())
    }
}
