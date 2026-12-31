use std::collections::HashMap;

use sqlx::{AssertSqlSafe, Row};
use yomimi_core::LibraryEntry;

use crate::Store;

const PENDING: &str = "LEFT JOIN kitsu_sync s ON s.media_id = l.media_id
     WHERE s.media_id IS NULL OR s.status <> l.status OR s.progress <> CAST(l.progress AS INTEGER) OR s.score IS NOT l.score";

impl Store {
    pub async fn kitsu_ids(&self, ids: &[i64]) -> anyhow::Result<HashMap<i64, Option<String>>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql =
                format!("SELECT media_id, kitsu_id FROM kitsu_ids WHERE media_id IN ({marks})");
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for id in chunk {
                q = q.bind(id);
            }
            for r in q.fetch_all(&self.pool).await? {
                out.insert(r.get::<i64, _>(0), r.get::<Option<String>, _>(1));
            }
        }
        Ok(out)
    }

    pub async fn set_kitsu_id(&self, media_id: i64, kitsu_id: Option<&str>) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO kitsu_ids (media_id, kitsu_id) VALUES (?, ?) ON CONFLICT(media_id) DO UPDATE SET kitsu_id = excluded.kitsu_id")
            .bind(media_id)
            .bind(kitsu_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn kitsu_pending(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!("{} {PENDING}", Self::LIBRARY_SELECT);
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn kitsu_pending_count(&self) -> anyhow::Result<i64> {
        let (n,): (i64,) = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT COUNT(*) FROM library l {PENDING}"
        )))
        .fetch_one(&self.pool)
        .await?;
        Ok(n)
    }

    /// The score last sent, by media id.
    pub async fn kitsu_sent_scores(
        &self,
        ids: &[i64],
    ) -> anyhow::Result<HashMap<i64, Option<f64>>> {
        self.sent_scores("kitsu_sync", ids).await
    }

    pub async fn kitsu_mark_pushed(&self, e: &LibraryEntry) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO kitsu_sync (media_id, status, progress, score) VALUES (?1, ?2, ?3, ?4)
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

    pub(crate) async fn kitsu_mark_all_pushed(&self) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO kitsu_sync (media_id, status, progress, score)
             SELECT media_id, status, CAST(progress AS INTEGER), score FROM library WHERE true
             ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress, score = excluded.score",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn kitsu_reset(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM kitsu_sync")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
