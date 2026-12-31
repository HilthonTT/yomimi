use std::collections::HashMap;

use sqlx::{AssertSqlSafe, Row};
use yomimi_core::LibraryEntry;

use crate::Store;

/// Anime whose status, whole-episode progress or score differ from what Simkl was last sent.
/// Simkl has no manga.
const PENDING: &str = "LEFT JOIN simkl_sync s ON s.media_id = l.media_id
     WHERE m.kind = 'anime'
       AND (s.media_id IS NULL OR s.status <> l.status OR s.progress <> CAST(l.progress AS INTEGER) OR s.score IS NOT l.score)";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SimklSent {
    pub progress: i64,
    pub score: Option<f64>,
    /// Episodes sent as watched. Less than `progress` when the title was on the list before logging in.
    pub watched: i64,
}

impl Store {
    pub async fn simkl_pending(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!("{} {PENDING}", Self::LIBRARY_SELECT);
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn simkl_pending_count(&self) -> anyhow::Result<i64> {
        let sql =
            format!("SELECT COUNT(*) FROM library l JOIN media m ON m.id = l.media_id {PENDING}");
        let (n,): (i64,) = sqlx::query_as(AssertSqlSafe(sql))
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    /// What Simkl was last sent, by media id.
    pub async fn simkl_sent(&self, ids: &[i64]) -> anyhow::Result<HashMap<i64, SimklSent>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT media_id, progress, score, watched FROM simkl_sync WHERE media_id IN ({marks})"
            );
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for id in chunk {
                q = q.bind(id);
            }
            for r in q.fetch_all(&self.pool).await? {
                out.insert(
                    r.get(0),
                    SimklSent {
                        progress: r.get(1),
                        score: r.get(2),
                        watched: r.get(3),
                    },
                );
            }
        }
        Ok(out)
    }

    pub async fn simkl_mark_pushed(&self, e: &LibraryEntry) -> anyhow::Result<()> {
        sqlx::query(
            // Watching again sends no episodes, so Simkl keeps the ones it has.
            "INSERT INTO simkl_sync (media_id, status, progress, score, watched) VALUES (?1, ?2, ?3, ?4, IIF(?2 = 'REPEATING', 0, ?3))
             ON CONFLICT(media_id) DO UPDATE SET status = ?2, progress = ?3, score = ?4,
               watched = CASE WHEN ?2 = 'REPEATING' THEN watched WHEN ?3 < progress THEN ?3 ELSE MAX(watched, ?3) END",
        )
        .bind(e.media.id)
        .bind(e.status.as_str())
        .bind(e.progress.floor() as i64)
        .bind(e.score)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Treats the whole anime library as sent, so logging in doesn't push everything.
    pub(crate) async fn simkl_mark_all_pushed(&self) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO simkl_sync (media_id, status, progress, score)
             SELECT l.media_id, l.status, CAST(l.progress AS INTEGER), l.score
             FROM library l JOIN media m ON m.id = l.media_id WHERE m.kind = 'anime'
             ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress, score = excluded.score,
               watched = 0",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn simkl_reset(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM simkl_sync")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
