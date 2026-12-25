use yomimi_core::Note;

use crate::{Store, now};

impl Store {
    pub async fn note(&self, media_id: i64) -> anyhow::Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT text FROM notes WHERE media_id = ?")
                .bind(media_id)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Saves the note about a title. A blank one deletes it.
    pub async fn set_note(&self, media_id: i64, text: &str) -> anyhow::Result<()> {
        if text.trim().is_empty() {
            sqlx::query("DELETE FROM notes WHERE media_id = ?")
                .bind(media_id)
                .execute(&self.pool)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO notes (media_id, text, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(media_id) DO UPDATE SET text = excluded.text, updated_at = excluded.updated_at",
        )
        .bind(media_id)
        .bind(text)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn notes(&self) -> anyhow::Result<Vec<Note>> {
        let rows: Vec<(i64, String, i64)> =
            sqlx::query_as("SELECT media_id, text, updated_at FROM notes ORDER BY media_id")
                .fetch_all(&self.pool)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(media_id, text, updated_at)| Note {
                media_id,
                text,
                updated_at,
            })
            .collect())
    }

    /// Restores a note from a backup, unless the one here is newer.
    pub(crate) async fn import_note(&self, n: &Note) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO notes (media_id, text, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(media_id) DO UPDATE SET text = excluded.text, updated_at = excluded.updated_at
             WHERE excluded.updated_at > notes.updated_at",
        )
        .bind(n.media_id)
        .bind(&n.text)
        .bind(n.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
