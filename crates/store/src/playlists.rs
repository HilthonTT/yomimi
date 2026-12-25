use sqlx::Row;
use yomimi_core::{Playlist, PlaylistItem};

use crate::{Store, now};

fn decode(id: i64, name: String, items: &str) -> Playlist {
    let items: Vec<(i64, f64)> = serde_json::from_str(items).unwrap_or_default();
    Playlist {
        id,
        name,
        items: items
            .into_iter()
            .map(|(media_id, episode)| PlaylistItem {
                media_id,
                episode,
                media: None,
                available: false,
            })
            .collect(),
    }
}

impl Store {
    pub async fn playlists(&self) -> anyhow::Result<Vec<Playlist>> {
        let rows = sqlx::query("SELECT id, name, items FROM playlists ORDER BY updated_at DESC")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|r| decode(r.get("id"), r.get("name"), r.get::<&str, _>("items")))
            .collect())
    }

    pub async fn playlist(&self, id: i64) -> anyhow::Result<Option<Playlist>> {
        let row = sqlx::query("SELECT id, name, items FROM playlists WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| decode(r.get("id"), r.get("name"), r.get::<&str, _>("items"))))
    }

    pub async fn save_playlist(&self, p: &Playlist) -> anyhow::Result<i64> {
        let items: Vec<(i64, f64)> = p.items.iter().map(|i| (i.media_id, i.episode)).collect();
        let json = serde_json::to_string(&items)?;
        if p.id > 0 {
            sqlx::query("UPDATE playlists SET name = ?, items = ?, updated_at = ? WHERE id = ?")
                .bind(&p.name)
                .bind(json)
                .bind(now())
                .bind(p.id)
                .execute(&self.pool)
                .await?;
            return Ok(p.id);
        }
        Ok(sqlx::query_scalar(
            "INSERT INTO playlists (name, items, updated_at) VALUES (?, ?, ?) RETURNING id",
        )
        .bind(&p.name)
        .bind(json)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn delete_playlist(&self, id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM playlists WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
