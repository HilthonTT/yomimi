use sqlx::Row;
use sqlx::sqlite::SqliteRow;
use yomimi_core::{Bookmark, SourceEntry};

use crate::{Store, now};

fn decode(r: &SqliteRow) -> Bookmark {
    Bookmark {
        source_id: r.get("source_id"),
        source_name: String::new(),
        entry: SourceEntry {
            id: r.get("entry_id"),
            title: r.get("title"),
            cover: r.get("cover"),
        },
        seen: r.get("seen"),
        latest: r.get("latest"),
        added_at: r.get("added_at"),
    }
}

impl Store {
    pub async fn bookmarks(&self) -> anyhow::Result<Vec<Bookmark>> {
        let rows = sqlx::query("SELECT * FROM bookmarks ORDER BY title COLLATE NOCASE")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.iter().map(decode).collect())
    }

    pub async fn add_bookmark(
        &self,
        source_id: &str,
        entry: &SourceEntry,
        latest: Option<f64>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO bookmarks (source_id, entry_id, title, cover, seen, latest, added_at) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(source_id, entry_id) DO UPDATE SET title = excluded.title,
               cover = COALESCE(excluded.cover, bookmarks.cover)",
        )
        .bind(source_id)
        .bind(&entry.id)
        .bind(&entry.title)
        .bind(&entry.cover)
        .bind(latest)
        .bind(latest)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn import_bookmark(&self, b: &Bookmark) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT OR IGNORE INTO bookmarks (source_id, entry_id, title, cover, seen, latest, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&b.source_id)
        .bind(&b.entry.id)
        .bind(&b.entry.title)
        .bind(&b.entry.cover)
        .bind(b.seen)
        .bind(b.latest)
        .bind(if b.added_at > 0 { b.added_at } else { now() })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn remove_bookmark(&self, source_id: &str, entry_id: &str) -> anyhow::Result<()> {
        for sql in [
            "DELETE FROM bookmarks WHERE source_id = ? AND entry_id = ?",
            "DELETE FROM follows WHERE source_id = ? AND entry_id = ?",
            "DELETE FROM follow_chapters WHERE source_id = ? AND entry_id = ?",
        ] {
            sqlx::query(sql)
                .bind(source_id)
                .bind(entry_id)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    pub async fn bookmark_latest(
        &self,
        source_id: &str,
        entry_id: &str,
        latest: f64,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE bookmarks SET latest = MAX(COALESCE(latest, ?), ?), seen = COALESCE(seen, ?)
             WHERE source_id = ? AND entry_id = ?",
        )
        .bind(latest)
        .bind(latest)
        .bind(latest)
        .bind(source_id)
        .bind(entry_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn bookmark_seen(
        &self,
        source_id: &str,
        entry_id: &str,
        latest: f64,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE bookmarks SET latest = MAX(COALESCE(latest, ?), ?), seen = MAX(COALESCE(latest, ?), ?)
             WHERE source_id = ? AND entry_id = ?",
        )
        .bind(latest)
        .bind(latest)
        .bind(latest)
        .bind(latest)
        .bind(source_id)
        .bind(entry_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
