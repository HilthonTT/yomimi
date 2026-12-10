mod history;
mod airing;
mod local;
mod playlists;

use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use yomimi_core::{
    LibraryEntry, ListStatus, MangaDownload, MediaDetails, MediaKind, MediaSummary, ReaderPrefs,
    Settings, SourceLink,
};

pub use local::ScannedRow;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
pub struct Store {
    pub pool: SqlitePool,
}

impl Store {
    pub async fn open(path: &Path) -> anyhow::Result<Self> {
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .foreign_keys(false);
        let pool = SqlitePoolOptions::new().max_connections(4).connect_with(opts).await?;
        Self::from_pool(pool).await
    }

    pub async fn in_memory() -> anyhow::Result<Self> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(false);
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await?;
        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> anyhow::Result<Self> {
        sqlx::migrate!("./migrations").run(&pool).await.context("migrating database")?;
        Ok(Self { pool })
    }

    // ---- media cache -------------------------------------------------------

    pub async fn upsert_media(&self, m: &MediaSummary) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO media (id, kind, title, summary, cover_url, banner_url, total_units, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, title=excluded.title,
               summary=excluded.summary, cover_url=excluded.cover_url, banner_url=excluded.banner_url,
               total_units=excluded.total_units, updated_at=excluded.updated_at",
        )
        .bind(m.id)
        .bind(m.kind.as_str())
        .bind(m.title.display())
        .bind(serde_json::to_string(m)?)
        .bind(&m.cover)
        .bind(&m.banner)
        .bind(m.total_units())
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn cache_details(&self, d: &MediaDetails) -> anyhow::Result<()> {
        self.upsert_media(&d.summary).await?;
        sqlx::query("UPDATE media SET details = ? WHERE id = ?")
            .bind(serde_json::to_string(d)?)
            .bind(d.summary.id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn cached_details(&self, id: i64) -> anyhow::Result<Option<MediaDetails>> {
        let row: Option<(Option<String>,)> = sqlx::query_as("SELECT details FROM media WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row.and_then(|r| r.0) {
            Some(json) => Some(serde_json::from_str(&json)?),
            None => None,
        })
    }

    pub async fn cached_media(&self, id: i64) -> anyhow::Result<Option<MediaSummary>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT summary FROM media WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some((json,)) => Some(serde_json::from_str(&json)?),
            None => None,
        })
    }

    // ---- library -----------------------------------------------------------

    const LIBRARY_SELECT: &'static str = "SELECT m.summary, l.status, l.progress, l.position_s, l.score, l.synced, l.updated_at
         FROM library l JOIN media m ON m.id = l.media_id";

    fn library_row(row: &SqliteRow) -> anyhow::Result<LibraryEntry> {
        let summary: String = row.try_get(0)?;
        let status: String = row.try_get(1)?;
        Ok(LibraryEntry {
            media: serde_json::from_str(&summary)?,
            status: ListStatus::parse(&status).unwrap_or(ListStatus::Planning),
            progress: row.try_get(2)?,
            position: row.try_get(3)?,
            score: row.try_get(4)?,
            synced: row.try_get::<i64, _>(5)? != 0,
            updated_at: row.try_get(6)?,
        })
    }

    pub async fn library(&self, kind: Option<MediaKind>) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!(
            "{} WHERE (?1 IS NULL OR m.kind = ?1) ORDER BY l.updated_at DESC",
            Self::LIBRARY_SELECT
        );
        let rows = sqlx::query(&sql)
            .bind(kind.map(|k| k.as_str()))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn search_library(&self, q: &str) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!(
            "{} WHERE m.title LIKE ?1 OR m.summary LIKE ?1 ORDER BY l.updated_at DESC LIMIT 20",
            Self::LIBRARY_SELECT
        );
        let pattern = format!("%{}%", q.replace('%', "\\%"));
        let rows = sqlx::query(&sql).bind(pattern).fetch_all(&self.pool).await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn entry(&self, media_id: i64) -> anyhow::Result<Option<LibraryEntry>> {
        let sql = format!("{} WHERE l.media_id = ?", Self::LIBRARY_SELECT);
        let row = sqlx::query(&sql).bind(media_id).fetch_optional(&self.pool).await?;
        row.as_ref().map(Self::library_row).transpose()
    }

    /// Writes progress locally and marks the row for the next sync.
    pub async fn set_progress(
        &self,
        media: &MediaSummary,
        progress: f64,
        position: Option<f64>,
    ) -> anyhow::Result<LibraryEntry> {
        self.upsert_media(media).await?;
        let completed = media.total_units().is_some_and(|t| t > 0 && progress >= t as f64);
        let status = if completed { "COMPLETED" } else { "CURRENT" };
        sqlx::query(
            "INSERT INTO library (media_id, status, progress, position_s, synced, updated_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)
             ON CONFLICT(media_id) DO UPDATE SET
               progress = ?3, position_s = ?4,
               updated_at = CASE WHEN library.progress = ?3 AND library.status = ?2
                                 THEN MAX(?5, library.updated_at) ELSE MAX(?5, library.updated_at + 1) END,
               synced = CASE WHEN library.progress = ?3 AND library.status = ?2 THEN library.synced ELSE 0 END,
               status = CASE WHEN ?2 = 'COMPLETED' THEN 'COMPLETED'
                             WHEN library.status IN ('PLANNING','PAUSED','DROPPED') THEN 'CURRENT'
                             ELSE library.status END",
        )
        .bind(media.id)
        .bind(status)
        .bind(progress)
        .bind(position)
        .bind(now())
        .execute(&self.pool)
        .await?;
        self.entry(media.id).await?.context("library row missing")
    }

    /// Saves the resume position without touching sync state.
    pub async fn set_position(&self, media_id: i64, position: Option<f64>) -> anyhow::Result<()> {
        sqlx::query("UPDATE library SET position_s = ?, updated_at = MAX(?, updated_at) WHERE media_id = ?")
            .bind(position)
            .bind(now())
            .bind(media_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_status(
        &self,
        media: &MediaSummary,
        status: ListStatus,
        score: Option<f64>,
    ) -> anyhow::Result<LibraryEntry> {
        self.upsert_media(media).await?;
        sqlx::query(
            "INSERT INTO library (media_id, status, progress, score, synced, updated_at)
             VALUES (?1, ?2, 0, ?3, 0, ?4)
             ON CONFLICT(media_id) DO UPDATE SET status = ?2, score = COALESCE(?3, library.score),
               synced = 0, updated_at = MAX(?4, library.updated_at + 1)",
        )
        .bind(media.id)
        .bind(status.as_str())
        .bind(score)
        .bind(now())
        .execute(&self.pool)
        .await?;
        self.entry(media.id).await?.context("library row missing")
    }

    pub async fn remove_entry(&self, media_id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM library WHERE media_id = ?")
            .bind(media_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Replaces local rows with the remote list, keeping local rows that have unsynced changes.
    pub async fn import_remote(&self, entries: &[LibraryEntry]) -> anyhow::Result<usize> {
        let mut n = 0;
        for e in entries {
            self.upsert_media(&e.media).await?;
            let res = sqlx::query(
                "INSERT INTO library (media_id, status, progress, score, synced, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)
                 ON CONFLICT(media_id) DO UPDATE SET status = ?2, progress = ?3, score = ?4,
                   synced = 1, updated_at = MAX(library.updated_at, ?5)
                 WHERE library.synced = 1",
            )
            .bind(e.media.id)
            .bind(e.status.as_str())
            .bind(e.progress)
            .bind(e.score)
            .bind(e.updated_at)
            .execute(&self.pool)
            .await?;
            n += res.rows_affected() as usize;
        }
        Ok(n)
    }

    pub async fn unsynced(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!("{} WHERE l.synced = 0", Self::LIBRARY_SELECT);
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn unsynced_count(&self) -> anyhow::Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM library WHERE synced = 0")
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    /// Marks a row synced unless it changed again after `seen_at`.
    pub async fn mark_synced(&self, media_id: i64, seen_at: i64) -> anyhow::Result<()> {
        sqlx::query("UPDATE library SET synced = 1 WHERE media_id = ? AND updated_at <= ?")
            .bind(media_id)
            .bind(seen_at)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- settings ----------------------------------------------------------

    pub async fn get_value(&self, key: &str) -> anyhow::Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn set_value(&self, key: &str, value: &str) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
            .bind(key)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn settings(&self) -> anyhow::Result<Settings> {
        Ok(match self.get_value("settings").await? {
            Some(json) => serde_json::from_str(&json).unwrap_or_default(),
            None => Settings::default(),
        })
    }

    pub async fn save_settings(&self, s: &Settings) -> anyhow::Result<()> {
        self.set_value("settings", &serde_json::to_string(s)?).await
    }

    pub async fn reader_prefs(&self, media_id: i64) -> anyhow::Result<Option<ReaderPrefs>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT prefs FROM reader_prefs WHERE media_id = ?")
            .bind(media_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.and_then(|r| serde_json::from_str(&r.0).ok()))
    }

    pub async fn set_reader_prefs(&self, media_id: i64, prefs: &ReaderPrefs) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO reader_prefs (media_id, prefs) VALUES (?, ?) ON CONFLICT(media_id) DO UPDATE SET prefs = excluded.prefs")
            .bind(media_id)
            .bind(serde_json::to_string(prefs)?)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- source links ------------------------------------------------------

    pub async fn source_links(&self, media_id: i64) -> anyhow::Result<Vec<SourceLink>> {
        let rows: Vec<(i64, String, String, String)> = sqlx::query_as(
            "SELECT media_id, source_id, entry_id, entry_title FROM source_links WHERE media_id = ?",
        )
        .bind(media_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(media_id, source_id, entry_id, entry_title)| SourceLink {
                media_id,
                source_id,
                entry_id,
                entry_title,
            })
            .collect())
    }

    pub async fn set_source_link(&self, l: &SourceLink) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO source_links (media_id, source_id, entry_id, entry_title) VALUES (?, ?, ?, ?)
             ON CONFLICT(media_id, source_id) DO UPDATE SET entry_id = excluded.entry_id, entry_title = excluded.entry_title",
        )
        .bind(l.media_id)
        .bind(&l.source_id)
        .bind(&l.entry_id)
        .bind(&l.entry_title)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ---- extensions --------------------------------------------------------

    pub async fn extension_enabled(&self, id: &str) -> anyhow::Result<bool> {
        let row: Option<(i64,)> = sqlx::query_as("SELECT enabled FROM extensions WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.is_none_or(|r| r.0 != 0))
    }

    pub async fn upsert_extension(&self, id: &str, kind: MediaKind, version: &str) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO extensions (id, kind, version) VALUES (?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, version = excluded.version",
        )
        .bind(id)
        .bind(kind.as_str())
        .bind(version)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn set_extension_enabled(&self, id: &str, enabled: bool) -> anyhow::Result<()> {
        sqlx::query("UPDATE extensions SET enabled = ? WHERE id = ?")
            .bind(enabled as i64)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn remove_extension(&self, id: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM extensions WHERE id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    // ---- manga downloads ---------------------------------------------------

    const DOWNLOAD_SELECT: &'static str =
        "SELECT id, media_id, title, unit, path, state, bytes_done, bytes_total, error FROM downloads";

    fn download_row(r: &SqliteRow) -> anyhow::Result<MangaDownload> {
        Ok(MangaDownload {
            id: r.try_get(0)?,
            media_id: r.try_get(1)?,
            title: r.try_get(2)?,
            chapter: r.try_get(3)?,
            path: r.try_get(4)?,
            state: r.try_get(5)?,
            pages_done: r.try_get::<Option<i64>, _>(6)?.unwrap_or(0),
            pages_total: r.try_get(7)?,
            error: r.try_get(8)?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn queue_download(
        &self,
        id: &str,
        media_id: Option<i64>,
        title: &str,
        chapter: f64,
        source_id: &str,
        chapter_id: &str,
        path: &str,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO downloads (id, media_id, title, unit, source_id, chapter_id, path, state, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'queued', ?)",
        )
        .bind(id)
        .bind(media_id)
        .bind(title)
        .bind(chapter)
        .bind(source_id)
        .bind(chapter_id)
        .bind(path)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn downloads(&self) -> anyhow::Result<Vec<MangaDownload>> {
        let sql = format!("{} ORDER BY created_at DESC", Self::DOWNLOAD_SELECT);
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        rows.iter().map(Self::download_row).collect()
    }

    pub async fn download(&self, id: &str) -> anyhow::Result<Option<MangaDownload>> {
        let sql = format!("{} WHERE id = ?", Self::DOWNLOAD_SELECT);
        let row = sqlx::query(&sql).bind(id).fetch_optional(&self.pool).await?;
        row.as_ref().map(Self::download_row).transpose()
    }

    /// The finished download for a chapter, used to read offline.
    pub async fn downloaded_chapter(&self, media_id: i64, chapter: f64) -> anyhow::Result<Option<MangaDownload>> {
        let sql = format!(
            "{} WHERE media_id = ? AND unit = ? AND state = 'done' LIMIT 1",
            Self::DOWNLOAD_SELECT
        );
        let row = sqlx::query(&sql).bind(media_id).bind(chapter).fetch_optional(&self.pool).await?;
        row.as_ref().map(Self::download_row).transpose()
    }

    /// Claims the oldest queued download and returns (download, source_id, chapter_id).
    pub async fn next_queued(&self) -> anyhow::Result<Option<(MangaDownload, String, String)>> {
        let row: Option<(String, String, String)> = sqlx::query_as(
            "UPDATE downloads SET state = 'active'
             WHERE id = (SELECT id FROM downloads WHERE state = 'queued' ORDER BY created_at LIMIT 1)
             RETURNING id, source_id, chapter_id",
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some((id, source, chapter)) = row else { return Ok(None) };
        Ok(self.download(&id).await?.map(|d| (d, source, chapter)))
    }

    pub async fn update_download(
        &self,
        id: &str,
        state: &str,
        done: i64,
        total: Option<i64>,
        error: Option<&str>,
    ) -> anyhow::Result<()> {
        sqlx::query("UPDATE downloads SET state = ?, bytes_done = ?, bytes_total = ?, error = ? WHERE id = ?")
            .bind(state)
            .bind(done)
            .bind(total)
            .bind(error)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn requeue_interrupted(&self) -> anyhow::Result<()> {
        sqlx::query("UPDATE downloads SET state = 'queued' WHERE state = 'active'")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_download(&self, id: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM downloads WHERE id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    // ---- torrents ----------------------------------------------------------

    pub async fn tag_torrent(&self, info_hash: &str, media_id: Option<i64>, episode: Option<f64>) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO torrents (info_hash, media_id, episode, added_at) VALUES (?, ?, ?, ?)
             ON CONFLICT(info_hash) DO UPDATE SET media_id = excluded.media_id, episode = excluded.episode",
        )
        .bind(info_hash)
        .bind(media_id)
        .bind(episode)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn torrent_tags(&self) -> anyhow::Result<Vec<(String, Option<i64>, Option<f64>)>> {
        Ok(sqlx::query_as("SELECT info_hash, media_id, episode FROM torrents")
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn untag_torrent(&self, info_hash: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM torrents WHERE info_hash = ?").bind(info_hash).execute(&self.pool).await?;
        Ok(())
    }

    // ---- export / import ---------------------------------------------------

    pub async fn export_json(&self) -> anyhow::Result<serde_json::Value> {
        Ok(serde_json::json!({
            "version": 1,
            "settings": self.settings().await?,
            "library": self.library(None).await?,
        }))
    }

    pub async fn import_json(&self, v: &serde_json::Value) -> anyhow::Result<usize> {
        if let Some(s) = v.get("settings") {
            let s: Settings = serde_json::from_value(s.clone())?;
            self.save_settings(&s).await?;
        }
        let mut n = 0;
        if let Some(lib) = v.get("library") {
            let entries: Vec<LibraryEntry> = serde_json::from_value(lib.clone())?;
            for e in &entries {
                self.upsert_media(&e.media).await?;
                sqlx::query(
                    "INSERT INTO library (media_id, status, progress, position_s, score, synced, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?)
                     ON CONFLICT(media_id) DO UPDATE SET status = excluded.status, progress = excluded.progress,
                       position_s = excluded.position_s, score = excluded.score, synced = excluded.synced,
                       updated_at = excluded.updated_at
                     WHERE excluded.updated_at >= library.updated_at",
                )
                .bind(e.media.id)
                .bind(e.status.as_str())
                .bind(e.progress)
                .bind(e.position)
                .bind(e.score)
                .bind(e.synced as i64)
                .bind(e.updated_at)
                .execute(&self.pool)
                .await?;
                n += 1;
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests;
