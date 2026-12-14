mod airing;
mod bookmarks;
mod history;
mod local;
mod kitsu;
mod mal;
mod playlists;
mod simkl;

use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use yomimi_core::{
    DownloadSettings, Grouping, JobItem, LibraryEntry, ListStatus, MangaDownload, MediaDetails, MediaKind,
    MediaSummary, OutputFormat, ReaderPrefs, Settings, SourceLink, num_str, range_label,
};

pub use local::ScannedRow;

pub fn lenient_settings(json: &str) -> (Settings, bool) {
    if let Ok(s) = serde_json::from_str(json) {
        return (s, false);
    }
    let Ok(serde_json::Value::Object(stored)) = serde_json::from_str::<serde_json::Value>(json) else {
        return (Settings::default(), true);
    };
    let mut merged = match serde_json::to_value(Settings::default()) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => return (Settings::default(), true),
    };
    for (key, value) in stored {
        let mut trial = merged.clone();
        trial.insert(key, value);
        if serde_json::from_value::<Settings>(serde_json::Value::Object(trial.clone())).is_ok() {
            merged = trial;
        }
    }
    (serde_json::from_value(serde_json::Value::Object(merged)).unwrap_or_default(), true)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownloadJob {
    pub download: MangaDownload,
    pub source_id: String,
    pub volume: Option<String>,
    pub items: Vec<JobItem>,
    pub options: DownloadSettings,
}

pub struct NewJob<'a> {
    pub id: &'a str,
    pub media_id: Option<i64>,
    pub title: &'a str,
    pub series: &'a str,
    pub source_id: &'a str,
    pub path: &'a str,
    pub kind: Grouping,
    pub volume: Option<&'a str>,
    pub items: &'a [JobItem],
    pub options: &'a DownloadSettings,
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

    pub async fn library_stats(&self) -> anyhow::Result<yomimi_core::LibraryStats> {
        let sql = "SELECT m.summary, l.status, l.progress, l.position_s, l.score, l.synced, l.updated_at, m.details
             FROM library l JOIN media m ON m.id = l.media_id";
        let rows = sqlx::query(sql).fetch_all(&self.pool).await?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in &rows {
            let details: Option<String> = row.try_get(7)?;
            let details = details.and_then(|d| serde_json::from_str::<MediaDetails>(&d).ok());
            entries.push((Self::library_row(row)?, details));
        }
        Ok(yomimi_core::LibraryStats::compute(&entries))
    }

    pub async fn search_library(&self, q: &str) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!(
            "{} WHERE m.title LIKE ?1 ESCAPE '\\' \
             OR json_extract(m.summary, '$.title.romaji') LIKE ?1 ESCAPE '\\' \
             OR json_extract(m.summary, '$.title.english') LIKE ?1 ESCAPE '\\' \
             OR json_extract(m.summary, '$.title.native') LIKE ?1 ESCAPE '\\' \
             ORDER BY l.updated_at DESC LIMIT 20",
            Self::LIBRARY_SELECT
        );
        let escaped = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{escaped}%");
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
        let Some(json) = self.get_value("settings").await? else { return Ok(Settings::default()) };
        let (settings, lossy) = lenient_settings(&json);
        if lossy {
            tracing::warn!("some saved settings couldn't be read; the original was kept as settings_backup");
            if self.get_value("settings_backup").await?.is_none() {
                self.set_value("settings_backup", &json).await?;
            }
        }
        Ok(settings)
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

    const DOWNLOAD_SELECT: &'static str = "SELECT id, media_id, title, unit, path, state, bytes_done, bytes_total, error,
         format, kind, series, volume, items, options, items_done, current, source_id, chapter_id FROM downloads";

    fn job_row(r: &SqliteRow) -> anyhow::Result<DownloadJob> {
        let unit: f64 = r.try_get(3)?;
        let title: String = r.try_get(2)?;
        let kind = Grouping::parse(&r.try_get::<String, _>(10)?);
        let volume: Option<String> = r.try_get(12)?;
        let source_id: Option<String> = r.try_get(17)?;
        let items: Vec<JobItem> = match r.try_get::<Option<String>, _>(13)? {
            Some(json) => serde_json::from_str(&json)?,
            None => vec![JobItem {
                chapter_id: r.try_get::<Option<String>, _>(18)?.unwrap_or_default(),
                number: unit,
                title: title.split_once(": ").map(|(_, t)| t.to_string()),
                group: None,
                volume: None,
                language: None,
            }],
        };
        let options: DownloadSettings = match r.try_get::<Option<String>, _>(14)? {
            Some(json) => serde_json::from_str(&json)?,
            None => DownloadSettings::default(),
        };
        let chapters: Vec<f64> = items.iter().map(|i| i.number).collect();
        let label = match kind {
            Grouping::Chapter => format!("Ch {}", num_str(unit)),
            Grouping::Bundle => format!("Ch {}", range_label(&chapters)),
            Grouping::Volume => format!("Vol. {}", volume.as_deref().unwrap_or("?")),
        };
        let download = MangaDownload {
            id: r.try_get(0)?,
            media_id: r.try_get(1)?,
            title,
            chapter: unit,
            path: r.try_get(4)?,
            state: r.try_get(5)?,
            pages_done: r.try_get::<Option<i64>, _>(6)?.unwrap_or(0),
            pages_total: r.try_get(7)?,
            error: r.try_get(8)?,
            format: OutputFormat::parse(&r.try_get::<String, _>(9)?),
            kind,
            items: items.len() as i64,
            items_done: r.try_get(15)?,
            current: r.try_get(16)?,
            chapters,
            source_id: source_id.clone(),
            series: r.try_get(11)?,
            label,
        };
        Ok(DownloadJob { download, source_id: source_id.unwrap_or_default(), volume, items, options })
    }

    fn download_row(r: &SqliteRow) -> anyhow::Result<MangaDownload> {
        Ok(Self::job_row(r)?.download)
    }

    pub async fn queue_job(&self, job: &NewJob<'_>) -> anyhow::Result<()> {
        let first = job.items.first().context("a download needs at least one chapter")?;
        sqlx::query(
            "INSERT INTO downloads (id, media_id, title, unit, source_id, chapter_id, path, state, created_at,
               kind, format, series, volume, items, options)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'queued', ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(job.id)
        .bind(job.media_id)
        .bind(job.title)
        .bind(first.number)
        .bind(job.source_id)
        .bind(&first.chapter_id)
        .bind(job.path)
        .bind(now())
        .bind(job.kind.as_str())
        .bind(job.options.format.as_str())
        .bind(job.series)
        .bind(job.volume)
        .bind(serde_json::to_string(job.items)?)
        .bind(serde_json::to_string(job.options)?)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn downloads(&self) -> anyhow::Result<Vec<MangaDownload>> {
        let sql = format!("{} ORDER BY created_at DESC, rowid DESC", Self::DOWNLOAD_SELECT);
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        rows.iter().map(Self::download_row).collect()
    }

    pub async fn download(&self, id: &str) -> anyhow::Result<Option<MangaDownload>> {
        Ok(self.job(id).await?.map(|j| j.download))
    }

    pub async fn job(&self, id: &str) -> anyhow::Result<Option<DownloadJob>> {
        let sql = format!("{} WHERE id = ?", Self::DOWNLOAD_SELECT);
        let row = sqlx::query(&sql).bind(id).fetch_optional(&self.pool).await?;
        row.as_ref().map(Self::job_row).transpose()
    }

    pub async fn downloaded_numbers(&self, media_id: i64) -> anyhow::Result<Vec<f64>> {
        let sql = format!("{} WHERE media_id = ? AND state = 'done'", Self::DOWNLOAD_SELECT);
        let rows = sqlx::query(&sql).bind(media_id).fetch_all(&self.pool).await?;
        let mut out = vec![];
        for r in &rows {
            out.extend(Self::job_row(r)?.download.chapters);
        }
        out.sort_by(f64::total_cmp);
        out.dedup();
        Ok(out)
    }

    pub async fn downloaded_item(&self, media_id: i64, chapter: f64) -> anyhow::Result<Option<(DownloadJob, usize)>> {
        let sql = format!("{} WHERE media_id = ? AND state = 'done' ORDER BY created_at DESC, rowid DESC", Self::DOWNLOAD_SELECT);
        let rows = sqlx::query(&sql).bind(media_id).fetch_all(&self.pool).await?;
        let mut found = None;
        for r in &rows {
            let job = Self::job_row(r)?;
            if let Some(i) = job.items.iter().position(|it| it.number == chapter) {
                let single = job.items.len() == 1;
                if single || found.is_none() {
                    found = Some((job, i));
                }
                if single {
                    break;
                }
            }
        }
        Ok(found)
    }

    pub async fn next_queued(&self) -> anyhow::Result<Option<DownloadJob>> {
        let row: Option<(String,)> = sqlx::query_as(
            "UPDATE downloads SET state = 'active', error = NULL
             WHERE id = (SELECT id FROM downloads WHERE state = 'queued' ORDER BY created_at, rowid LIMIT 1)
             RETURNING id",
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some((id,)) = row else { return Ok(None) };
        self.job(&id).await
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

    pub async fn set_job_progress(
        &self,
        id: &str,
        items_done: i64,
        current: Option<f64>,
        pages_done: i64,
        pages_total: Option<i64>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE downloads SET items_done = ?, current = ?, bytes_done = ?, bytes_total = ? WHERE id = ? AND state = 'active'",
        )
        .bind(items_done)
        .bind(current)
        .bind(pages_done)
        .bind(pages_total)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn finish_job(&self, id: &str, state: &str, error: Option<&str>) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE downloads SET state = ?, error = ?, current = NULL,
               items_done = CASE WHEN ? = 'done' THEN COALESCE(json_array_length(items), 1) ELSE items_done END,
               bytes_done = CASE WHEN ? = 'done' THEN COALESCE(bytes_total, bytes_done) ELSE bytes_done END
             WHERE id = ? AND state = 'active'",
        )
        .bind(state)
        .bind(error)
        .bind(state)
        .bind(state)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn requeue_download(&self, id: &str) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE downloads SET state = 'queued', error = NULL, bytes_done = 0, bytes_total = NULL, items_done = 0, current = NULL
             WHERE id = ? AND state != 'active'",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn pause_download(&self, id: &str) -> anyhow::Result<bool> {
        let res = sqlx::query("UPDATE downloads SET state = 'paused', current = NULL WHERE id = ? AND state IN ('queued', 'active')")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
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
            "bookmarks": self.bookmarks().await?,
        }))
    }

    pub async fn import_json(&self, v: &serde_json::Value) -> anyhow::Result<usize> {
        if let Some(s) = v.get("settings") {
            let s: Settings = serde_json::from_value(s.clone())
                .context("This backup's settings couldn't be read. The file may be damaged or made by a newer version of yomimi")?;
            self.save_settings(&s).await?;
        }
        let mut n = 0;
        if let Some(list) = v.get("bookmarks") {
            let list: Vec<yomimi_core::Bookmark> = serde_json::from_value(list.clone())
                .context("This backup's bookmarks couldn't be read. The file may be damaged or made by a newer version of yomimi")?;
            for b in &list {
                self.import_bookmark(b).await?;
            }
        }
        if let Some(lib) = v.get("library") {
            let entries: Vec<LibraryEntry> = serde_json::from_value(lib.clone())
                .context("This backup's library couldn't be read. The file may be damaged or made by a newer version of yomimi")?;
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
