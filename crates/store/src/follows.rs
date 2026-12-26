//! Bookmarks as the command line follows them: where to start, and a backup source.

use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;
use yomimi_core::SourceEntry;

use crate::{Store, now};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub source_id: String,
    pub entry_id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Follow {
    pub source_id: String,
    pub entry: SourceEntry,
    /// Only chapters after this one count as new.
    pub start: f64,
    /// Whether checking everything downloads this title too.
    pub auto: bool,
    #[serde(default)]
    pub backup: Option<Backup>,
    /// How many days the main source gets before a chapter is taken from the backup.
    pub backup_days: u32,
    /// The newest chapter known.
    #[serde(default)]
    pub latest: Option<f64>,
}

/// A chapter a check has already dealt with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowChapter {
    pub number: f64,
    /// False while it's only on the backup source and the main one still has time.
    pub queued: bool,
    pub first_seen: i64,
}

fn decode(r: &SqliteRow) -> Follow {
    let backup = match (r.get("backup_source"), r.get("backup_entry")) {
        (Some(source_id), Some(entry_id)) => Some(Backup {
            source_id,
            entry_id,
            title: r
                .get::<Option<String>, _>("backup_title")
                .unwrap_or_default(),
        }),
        _ => None,
    };
    Follow {
        source_id: r.get("source_id"),
        entry: SourceEntry {
            id: r.get("entry_id"),
            title: r.get("title"),
            cover: r.get("cover"),
        },
        start: r.get("start"),
        auto: r.get("auto"),
        backup,
        backup_days: r.get("backup_days"),
        latest: r.get("latest"),
    }
}

impl Store {
    /// Every bookmark. The ones made in the app start after the last chapter seen there and
    /// aren't downloaded on their own.
    pub async fn follows(&self) -> anyhow::Result<Vec<Follow>> {
        let rows = sqlx::query(
            "SELECT b.source_id, b.entry_id, b.title, b.cover, b.latest,
               COALESCE(f.start, b.seen, 0.0) AS start, COALESCE(f.auto, 0) AS auto,
               f.backup_source, f.backup_entry, f.backup_title, COALESCE(f.backup_days, 2) AS backup_days
             FROM bookmarks b LEFT JOIN follows f ON f.source_id = b.source_id AND f.entry_id = b.entry_id
             ORDER BY b.title COLLATE NOCASE, b.source_id, b.entry_id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(decode).collect())
    }

    /// Only the titles whose way of following was chosen, for backups.
    pub(crate) async fn chosen_follows(&self) -> anyhow::Result<Vec<Follow>> {
        let chosen: Vec<(String, String)> =
            sqlx::query_as("SELECT source_id, entry_id FROM follows")
                .fetch_all(&self.pool)
                .await?;
        let mut all = self.follows().await?;
        all.retain(|f| {
            chosen
                .iter()
                .any(|(s, e)| *s == f.source_id && *e == f.entry.id)
        });
        Ok(all)
    }

    /// Adds the title to the bookmarks if needed, and saves how it's followed.
    pub async fn save_follow(&self, f: &Follow) -> anyhow::Result<()> {
        self.add_bookmark(&f.source_id, &f.entry, f.latest).await?;
        let b = f.backup.as_ref();
        sqlx::query(
            "INSERT OR REPLACE INTO follows (source_id, entry_id, start, auto, backup_source, backup_entry, backup_title, backup_days)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&f.source_id)
        .bind(&f.entry.id)
        .bind(f.start)
        .bind(f.auto)
        .bind(b.map(|b| &b.source_id))
        .bind(b.map(|b| &b.entry_id))
        .bind(b.map(|b| &b.title))
        .bind(f.backup_days)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn follow_chapters(
        &self,
        source_id: &str,
        entry_id: &str,
    ) -> anyhow::Result<Vec<FollowChapter>> {
        let rows: Vec<(f64, bool, i64)> = sqlx::query_as(
            "SELECT number, queued, first_seen FROM follow_chapters WHERE source_id = ? AND entry_id = ?",
        )
        .bind(source_id)
        .bind(entry_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(number, queued, first_seen)| FollowChapter {
                number,
                queued,
                first_seen,
            })
            .collect())
    }

    /// Remembers a chapter. When it was first seen stays as it is.
    pub async fn mark_follow_chapter(
        &self,
        source_id: &str,
        entry_id: &str,
        number: f64,
        queued: bool,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO follow_chapters (source_id, entry_id, number, queued, first_seen) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(source_id, entry_id, number) DO UPDATE SET queued = MAX(queued, excluded.queued)",
        )
        .bind(source_id)
        .bind(entry_id)
        .bind(number)
        .bind(queued)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::SourceMove;

    fn entry(id: &str) -> SourceEntry {
        SourceEntry {
            id: id.into(),
            title: format!("Title {id}"),
            cover: None,
        }
    }

    #[tokio::test]
    async fn follows_are_bookmarks_and_leave_with_them() {
        let s = Store::in_memory().await.unwrap();
        s.add_bookmark("a", &entry("1"), Some(7.0)).await.unwrap();
        let listed = s.follows().await.unwrap().remove(0);
        assert_eq!((listed.start, listed.auto), (7.0, false));

        let follow = Follow {
            start: 3.0,
            auto: true,
            backup: Some(Backup {
                source_id: "b".into(),
                entry_id: "x".into(),
                title: "X".into(),
            }),
            backup_days: 1,
            ..listed
        };
        s.save_follow(&follow).await.unwrap();
        s.mark_follow_chapter("a", "1", 4.0, true).await.unwrap();
        s.mark_follow_chapter("a", "1", 4.0, false).await.unwrap();
        assert_eq!(s.follows().await.unwrap(), std::slice::from_ref(&follow));
        assert!(
            s.follow_chapters("a", "1").await.unwrap()[0].queued,
            "a queued chapter stays queued"
        );

        let to = SourceMove {
            media_id: None,
            entry_id: "1".into(),
            to: entry("2"),
            latest: None,
        };
        s.move_titles("a", "c", &[to]).await.unwrap();
        let moved = s.follows().await.unwrap().remove(0);
        assert_eq!((moved.source_id.as_str(), moved.start), ("c", 3.0));
        assert_eq!(s.follow_chapters("c", "2").await.unwrap().len(), 1);

        s.remove_bookmark("c", "2").await.unwrap();
        assert!(s.follow_chapters("c", "2").await.unwrap().is_empty());
        s.add_bookmark("c", &entry("2"), Some(9.0)).await.unwrap();
        assert_eq!(s.follows().await.unwrap()[0].start, 9.0, "starts afresh");
    }

    #[tokio::test]
    async fn backups_keep_how_titles_are_followed() {
        let s = Store::in_memory().await.unwrap();
        s.add_bookmark("a", &entry("1"), Some(7.0)).await.unwrap();
        let follow = Follow {
            source_id: "a".into(),
            entry: entry("2"),
            start: 3.0,
            auto: true,
            backup: Some(Backup {
                source_id: "b".into(),
                entry_id: "x".into(),
                title: "X".into(),
            }),
            backup_days: 5,
            latest: Some(8.0),
        };
        s.save_follow(&follow).await.unwrap();
        let saved = s.export_json().await.unwrap();
        assert_eq!(
            saved["follows"].as_array().unwrap().len(),
            1,
            "a plain bookmark isn't listed as followed"
        );

        let restored = Store::in_memory().await.unwrap();
        restored.import_json(&saved).await.unwrap();
        assert_eq!(
            restored.follows().await.unwrap(),
            s.follows().await.unwrap()
        );
    }
}
