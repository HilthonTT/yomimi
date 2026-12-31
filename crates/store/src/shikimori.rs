use std::collections::HashMap;

use sqlx::AssertSqlSafe;
use yomimi_core::LibraryEntry;

use crate::Store;

/// Titles whose status, whole-number progress or score differ from what Shikimori was last sent.
const PENDING: &str = "LEFT JOIN shikimori_sync s ON s.media_id = l.media_id
     WHERE s.media_id IS NULL OR s.status <> l.status OR s.progress <> CAST(l.progress AS INTEGER) OR s.score IS NOT l.score";

impl Store {
    pub async fn shikimori_pending(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!("{} {PENDING}", Self::LIBRARY_SELECT);
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn shikimori_pending_count(&self) -> anyhow::Result<i64> {
        let sql = format!("SELECT COUNT(*) FROM library l {PENDING}");
        let (n,): (i64,) = sqlx::query_as(AssertSqlSafe(sql))
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    /// The score last sent to Shikimori, by media id.
    pub async fn shikimori_sent_scores(
        &self,
        ids: &[i64],
    ) -> anyhow::Result<HashMap<i64, Option<f64>>> {
        self.sent_scores("shikimori_sync", ids).await
    }

    pub async fn shikimori_mark_pushed(&self, e: &LibraryEntry) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO shikimori_sync (media_id, status, progress, score) VALUES (?1, ?2, ?3, ?4)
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

    /// Treats the whole library as sent, so logging in doesn't push everything.
    pub(crate) async fn shikimori_mark_all_pushed(&self) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO shikimori_sync (media_id, status, progress, score)
             SELECT l.media_id, l.status, CAST(l.progress AS INTEGER), l.score
             FROM library l WHERE true
             ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress, score = excluded.score",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn shikimori_reset(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM shikimori_sync")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
