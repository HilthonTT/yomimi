//! Backup files: everything a person would miss after reinstalling, without passwords or tokens.

use anyhow::Context;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use yomimi_core::{
    AutoRule, Bookmark, HistoryEntry, LibraryEntry, MediaSummary, Note, Playlist, ReaderPrefs,
    Settings, SourceLink,
};

use crate::Store;

const VERSION: u64 = 2;

#[derive(Deserialize)]
struct PrefsRow {
    media_id: i64,
    prefs: ReaderPrefs,
}

/// Reads one part of a backup. Parts missing from older files are skipped.
fn part<T: DeserializeOwned>(v: &serde_json::Value, key: &str) -> anyhow::Result<Option<T>> {
    let Some(p) = v.get(key) else { return Ok(None) };
    serde_json::from_value(p.clone()).map(Some).with_context(|| {
        format!("This backup's {} couldn't be read. The file may be damaged or made by a newer version of yomimi", key.replace('_', " "))
    })
}

impl Store {
    pub async fn export_json(&self) -> anyhow::Result<serde_json::Value> {
        let mut settings = self.settings().await?;
        settings.torrent_client.password.clear();
        settings.incognito = false;
        let links: Vec<(i64, String, String, String)> =
            sqlx::query_as("SELECT media_id, source_id, entry_id, entry_title FROM source_links")
                .fetch_all(&self.pool)
                .await?;
        let links: Vec<SourceLink> = links
            .into_iter()
            .map(|(media_id, source_id, entry_id, entry_title)| SourceLink {
                media_id,
                source_id,
                entry_id,
                entry_title,
            })
            .collect();
        let prefs: Vec<(i64, String)> = sqlx::query_as("SELECT media_id, prefs FROM reader_prefs")
            .fetch_all(&self.pool)
            .await?;
        let prefs: Vec<serde_json::Value> = prefs
            .into_iter()
            .filter_map(|(id, p)| Some(serde_json::json!({ "media_id": id, "prefs": serde_json::from_str::<ReaderPrefs>(&p).ok()? })))
            .collect();
        let playlists = self.playlists().await?;
        let rules = self.auto_rules().await?;

        // Playlists and rules only hold ids; keep the titles so they work before anything is looked up.
        let mut ids: Vec<i64> = playlists
            .iter()
            .flat_map(|p| p.items.iter().map(|i| i.media_id))
            .collect();
        ids.extend(rules.iter().map(|r| r.media_id));
        ids.sort_unstable();
        ids.dedup();
        let mut media = vec![];
        for id in ids {
            media.extend(self.cached_media(id).await?);
        }

        Ok(serde_json::json!({
            "version": VERSION,
            "settings": settings,
            "library": self.library(None).await?,
            "bookmarks": self.bookmarks().await?,
            "follows": self.chosen_follows().await?,
            "notes": self.notes().await?,
            "history": self.history(None, -1).await?,
            "playlists": playlists,
            "auto_rules": rules,
            "source_links": links,
            "reader_prefs": prefs,
            "media": media,
        }))
    }

    /// Restores a backup and returns how many library titles it held. The whole file is read
    /// before anything is saved, so a damaged one changes nothing.
    pub async fn import_json(&self, v: &serde_json::Value) -> anyhow::Result<usize> {
        if v.get("version")
            .and_then(|n| n.as_u64())
            .is_some_and(|n| n > VERSION)
        {
            anyhow::bail!(
                "This backup was made by a newer version of yomimi. Update yomimi, then import it again."
            );
        }
        let settings: Option<Settings> = part(v, "settings")?;
        let bookmarks: Vec<Bookmark> = part(v, "bookmarks")?.unwrap_or_default();
        let follows: Vec<crate::Follow> = part(v, "follows")?.unwrap_or_default();
        let notes: Vec<Note> = part(v, "notes")?.unwrap_or_default();
        let library: Vec<LibraryEntry> = part(v, "library")?.unwrap_or_default();
        let history: Vec<HistoryEntry> = part(v, "history")?.unwrap_or_default();
        let playlists: Vec<Playlist> = part(v, "playlists")?.unwrap_or_default();
        let rules: Vec<AutoRule> = part(v, "auto_rules")?.unwrap_or_default();
        let links: Vec<SourceLink> = part(v, "source_links")?.unwrap_or_default();
        let prefs: Vec<PrefsRow> = part(v, "reader_prefs")?.unwrap_or_default();
        let media: Vec<MediaSummary> = part(v, "media")?.unwrap_or_default();

        if let Some(mut s) = settings {
            let current = self.settings().await?;
            // Restoring a backup must not start or stop recording behind the person's back.
            s.incognito = current.incognito;
            // The folder may not exist on this computer.
            s.auto_backup.folder = current.auto_backup.folder;
            let current = current.torrent_client;
            let client = &mut s.torrent_client;
            // Backups have no password. Keep the saved one if it's for the same client.
            if client.password.is_empty()
                && client.url == current.url
                && client.username == current.username
            {
                client.password = current.password;
            }
            self.save_settings(&s).await?;
        }
        for m in &media {
            if self.cached_media(m.id).await?.is_none() {
                self.upsert_media(m).await?;
            }
        }
        for b in &bookmarks {
            self.import_bookmark(b).await?;
        }
        for f in &follows {
            self.save_follow(f).await?;
        }
        for n in &notes {
            self.import_note(n).await?;
        }
        for e in &library {
            self.upsert_media(&e.media).await?;
            sqlx::query(
                "INSERT INTO library (media_id, status, progress, position_s, position_unit, score, synced, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress,
                   position_s = excluded.position_s, position_unit = excluded.position_unit, score = excluded.score, synced = excluded.synced,
                   updated_at = excluded.updated_at
                 WHERE excluded.updated_at >= library.updated_at",
            )
            .bind(e.media.id)
            .bind(e.status.as_str())
            .bind(e.progress)
            .bind(e.position)
            .bind(e.position_unit)
            .bind(e.score)
            .bind(e.synced as i64)
            .bind(e.updated_at)
            .execute(&self.pool)
            .await?;
        }
        for h in &history {
            self.upsert_media(&h.media).await?;
            sqlx::query(
                "INSERT INTO history (media_id, unit, position, total, updated_at) VALUES (?, ?, ?, ?, ?)
                 ON CONFLICT(media_id) DO UPDATE SET unit = excluded.unit, position = excluded.position,
                   total = excluded.total, updated_at = excluded.updated_at
                 WHERE excluded.updated_at > history.updated_at",
            )
            .bind(h.media.id)
            .bind(h.unit)
            .bind(h.position)
            .bind(h.total)
            .bind(h.updated_at)
            .execute(&self.pool)
            .await?;
        }
        // Older backups don't say which chapter a saved place is in, but the history may.
        sqlx::query(
            "UPDATE library SET position_unit = CASE
                 WHEN (SELECT kind FROM media WHERE id = library.media_id) = 'anime' THEN progress + 1
                 ELSE (SELECT h.unit FROM history h WHERE h.media_id = library.media_id AND h.unit > library.progress)
               END
             WHERE position_s IS NOT NULL AND position_unit IS NULL",
        )
        .execute(&self.pool)
        .await?;
        // Ids belong to the other database, so a playlist counts as already here when its content matches.
        let existing = self.playlists().await?;
        for mut p in playlists.into_iter().rev() {
            let same = |o: &Playlist| {
                o.name == p.name
                    && o.items.len() == p.items.len()
                    && o.items
                        .iter()
                        .zip(&p.items)
                        .all(|(a, b)| a.media_id == b.media_id && a.episode == b.episode)
            };
            if !existing.iter().any(same) {
                p.id = 0;
                self.save_playlist(&p).await?;
            }
        }
        for r in &rules {
            self.save_auto_rule(r).await?;
        }
        for l in &links {
            self.set_source_link(l).await?;
        }
        for p in &prefs {
            self.set_reader_prefs(p.media_id, &p.prefs).await?;
        }
        Ok(library.len())
    }
}
