use sqlx::Row;
use yomimi_core::{HistoryEntry, MediaKind, MediaSummary};

use crate::{Store, now};

impl Store {
    pub async fn record_history(
        &self,
        media: &MediaSummary,
        unit: f64,
        position: Option<f64>,
        total: Option<f64>,
    ) -> anyhow::Result<()> {
        self.upsert_media(media).await?;
        sqlx::query(
            "INSERT INTO history (media_id, unit, position, total, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(media_id) DO UPDATE SET unit = ?2, position = ?3, total = ?4, updated_at = ?5",
        )
        .bind(media.id)
        .bind(unit)
        .bind(position)
        .bind(total)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn history(
        &self,
        kind: Option<MediaKind>,
        limit: i64,
    ) -> anyhow::Result<Vec<HistoryEntry>> {
        let rows = sqlx::query(
            "SELECT m.summary, h.unit, h.position, h.total, h.updated_at
             FROM history h JOIN media m ON m.id = h.media_id
             WHERE (?1 IS NULL OR m.kind = ?1)
             ORDER BY h.updated_at DESC LIMIT ?2",
        )
        .bind(kind.map(|k| k.as_str()))
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(HistoryEntry {
                    media: serde_json::from_str(r.try_get::<&str, _>(0)?)?,
                    unit: r.try_get(1)?,
                    position: r.try_get(2)?,
                    total: r.try_get(3)?,
                    updated_at: r.try_get(4)?,
                })
            })
            .collect()
    }

    pub async fn delete_history(&self, media_id: Option<i64>) -> anyhow::Result<()> {
        match media_id {
            Some(id) => {
                sqlx::query("DELETE FROM history WHERE media_id = ?")
                    .bind(id)
                    .execute(&self.pool)
                    .await?
            }
            None => {
                sqlx::query("DELETE FROM history")
                    .execute(&self.pool)
                    .await?
            }
        };
        Ok(())
    }
}
