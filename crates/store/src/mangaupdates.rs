use std::collections::HashMap;

use sqlx::{AssertSqlSafe, Row};
use yomimi_core::{LibraryEntry, MediaSummary};

use crate::Store;

/// Manga whose status, whole-chapter progress or score differ from what MangaUpdates was last sent.
/// MangaUpdates has no anime.
const PENDING: &str = "LEFT JOIN mangaupdates_sync s ON s.media_id = l.media_id
     WHERE m.kind = 'manga'
       AND (s.media_id IS NULL OR s.status <> l.status OR s.progress <> CAST(l.progress AS INTEGER) OR s.score IS NOT l.score)";

impl Store {
    pub async fn mangaupdates_pending(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!("{} {PENDING}", Self::LIBRARY_SELECT);
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn mangaupdates_pending_count(&self) -> anyhow::Result<i64> {
        let sql =
            format!("SELECT COUNT(*) FROM library l JOIN media m ON m.id = l.media_id {PENDING}");
        let (n,): (i64,) = sqlx::query_as(AssertSqlSafe(sql))
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    /// The score last sent to MangaUpdates, by media id.
    pub async fn mangaupdates_sent_scores(
        &self,
        ids: &[i64],
    ) -> anyhow::Result<HashMap<i64, Option<f64>>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT media_id, score FROM mangaupdates_sync WHERE media_id IN ({marks})"
            );
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for id in chunk {
                q = q.bind(id);
            }
            for r in q.fetch_all(&self.pool).await? {
                out.insert(r.get::<i64, _>(0), r.get::<Option<f64>, _>(1));
            }
        }
        Ok(out)
    }

    pub async fn mangaupdates_mark_pushed(&self, e: &LibraryEntry) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO mangaupdates_sync (media_id, status, progress, score) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(media_id) DO UPDATE SET status = ?2, progress = ?3, score = ?4",
        )
        .bind(e.media.id)
        .bind(e.status.as_str())
        .bind(e.progress.floor() as i64)
        .bind(e.score)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Treats the whole manga library as sent, so logging in doesn't push everything.
    pub(crate) async fn mangaupdates_mark_all_pushed(&self) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO mangaupdates_sync (media_id, status, progress, score)
             SELECT l.media_id, l.status, CAST(l.progress AS INTEGER), l.score
             FROM library l JOIN media m ON m.id = l.media_id WHERE m.kind = 'manga'
             ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress, score = excluded.score",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn mangaupdates_reset(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM mangaupdates_sync")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Known series by media id. None for manga that weren't found.
    pub async fn mangaupdates_ids(&self, ids: &[i64]) -> anyhow::Result<HashMap<i64, Option<i64>>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT media_id, series_id FROM mangaupdates_ids WHERE media_id IN ({marks})"
            );
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for id in chunk {
                q = q.bind(id);
            }
            for r in q.fetch_all(&self.pool).await? {
                out.insert(r.get::<i64, _>(0), r.get::<Option<i64>, _>(1));
            }
        }
        Ok(out)
    }

    pub async fn set_mangaupdates_id(
        &self,
        media_id: i64,
        series_id: Option<i64>,
    ) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO mangaupdates_ids (media_id, series_id) VALUES (?, ?) ON CONFLICT(media_id) DO UPDATE SET series_id = excluded.series_id")
            .bind(media_id)
            .bind(series_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Sends one manga again at the next sync.
    pub async fn mangaupdates_resend(&self, media_id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM mangaupdates_sync WHERE media_id = ?")
            .bind(media_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Library manga that weren't found on MangaUpdates, last changed first.
    pub async fn mangaupdates_missing(&self) -> anyhow::Result<Vec<MediaSummary>> {
        let sql = format!(
            "{} JOIN mangaupdates_ids i ON i.media_id = l.media_id WHERE i.series_id IS NULL ORDER BY l.updated_at DESC",
            Self::LIBRARY_SELECT
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter()
            .map(|r| Self::library_row(r).map(|e| e.media))
            .collect()
    }
}
