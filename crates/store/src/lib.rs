mod account;
mod airing;
mod anilist;
mod backup;
mod bookmarks;
mod chapters;
mod follows;
mod history;
mod kitsu;
mod local;
mod mal;
mod mangaupdates;
mod moving;
mod notes;
mod playlists;
mod shikimori;
mod simkl;

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Row};
use yomimi_core::{
    DownloadSettings, DownloadedChapter, Grouping, JobItem, LibraryEntry, ListStatus,
    MangaDownload, MediaDetails, MediaKind, MediaSummary, OutputFormat, ReaderPrefs, Settings,
    SourceLink, num_str, range_label,
};

pub use account::ListService;
pub use follows::{Backup, Follow, FollowChapter};
pub use local::ScannedRow;

pub fn lenient_settings(json: &str) -> (Settings, bool) {
    if let Ok(s) = serde_json::from_str(json) {
        return (s, false);
    }
    let Ok(serde_json::Value::Object(stored)) = serde_json::from_str::<serde_json::Value>(json)
    else {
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
    (
        serde_json::from_value(serde_json::Value::Object(merged)).unwrap_or_default(),
        true,
    )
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

impl DownloadJob {
    /// Whether this holds exactly `items`. The same chapter numbers of a title count as the same
    /// on any source, but 0 stands for "no number", so those need the same chapter.
    pub fn holds(&self, media_id: Option<i64>, source_id: &str, items: &[JobItem]) -> bool {
        let other_title =
            matches!((self.download.media_id, media_id), (Some(a), Some(b)) if a != b);
        !other_title
            && self.items.len() == items.len()
            && self.items.iter().zip(items).all(|(a, b)| {
                (self.source_id == source_id && a.chapter_id == b.chapter_id)
                    || (a.number == b.number && a.number != 0.0)
            })
    }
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
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;
        Self::from_pool(pool).await
    }

    pub async fn in_memory() -> anyhow::Result<Self> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(false);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> anyhow::Result<Self> {
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .context("migrating database")?;
        Ok(Self { pool })
    }

    // ---- media cache -------------------------------------------------------

    pub async fn upsert_media(&self, m: &MediaSummary) -> anyhow::Result<()> {
        Self::upsert_media_on(&mut *self.pool.acquire().await?, m).await
    }

    async fn upsert_media_on(
        conn: &mut sqlx::SqliteConnection,
        m: &MediaSummary,
    ) -> anyhow::Result<()> {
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
        .execute(conn)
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
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT details FROM media WHERE id = ?")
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

    /// Saves a browse list, and drops lists nobody has opened for a month.
    pub async fn cache_browse(&self, key: &str, items: &[MediaSummary]) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO browse_cache (key, items, fetched_at) VALUES (?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET items = excluded.items, fetched_at = excluded.fetched_at",
        )
        .bind(key)
        .bind(serde_json::to_string(items)?)
        .bind(now())
        .execute(&self.pool)
        .await?;
        sqlx::query("DELETE FROM browse_cache WHERE fetched_at < ?")
            .bind(now() - 30 * 86_400)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// A saved browse list and when it was fetched. One that can't be read counts as missing.
    pub async fn cached_browse(
        &self,
        key: &str,
    ) -> anyhow::Result<Option<(Vec<MediaSummary>, i64)>> {
        let row: Option<(String, i64)> =
            sqlx::query_as("SELECT items, fetched_at FROM browse_cache WHERE key = ?")
                .bind(key)
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.and_then(|(json, at)| Some((serde_json::from_str(&json).ok()?, at))))
    }

    // ---- library -----------------------------------------------------------

    const LIBRARY_SELECT: &'static str = "SELECT m.summary, l.status, l.progress, l.position_s, l.score, l.synced, l.updated_at, l.position_unit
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
            position_unit: row.try_get(7)?,
        })
    }

    pub async fn library(&self, kind: Option<MediaKind>) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!(
            "{} WHERE (?1 IS NULL OR m.kind = ?1) ORDER BY l.updated_at DESC",
            Self::LIBRARY_SELECT
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(kind.map(|k| k.as_str()))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn library_stats(&self) -> anyhow::Result<yomimi_core::LibraryStats> {
        let sql = "SELECT m.summary, l.status, l.progress, l.position_s, l.score, l.synced, l.updated_at, l.position_unit, m.details
             FROM library l JOIN media m ON m.id = l.media_id";
        let rows = sqlx::query(sql).fetch_all(&self.pool).await?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in &rows {
            let details: Option<String> = row.try_get(8)?;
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
        let escaped = q
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(pattern)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    /// The score last sent to a list service, by media id.
    pub(crate) async fn sent_scores(
        &self,
        table: &'static str,
        ids: &[i64],
    ) -> anyhow::Result<HashMap<i64, Option<f64>>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql = format!("SELECT media_id, score FROM {table} WHERE media_id IN ({marks})");
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for id in chunk {
                q = q.bind(id);
            }
            for r in q.fetch_all(&self.pool).await? {
                out.insert(r.get::<i64, _>(0), r.get::<Option<f64>, _>(1));
            }
        }
        Ok(out)
    }

    pub async fn entry(&self, media_id: i64) -> anyhow::Result<Option<LibraryEntry>> {
        let sql = format!("{} WHERE l.media_id = ?", Self::LIBRARY_SELECT);
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(media_id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(Self::library_row).transpose()
    }

    /// Writes progress locally and marks the row for the next sync. `place` is an episode or
    /// chapter and how far into it the person is.
    pub async fn set_progress(
        &self,
        media: &MediaSummary,
        progress: f64,
        place: Option<(f64, f64)>,
    ) -> anyhow::Result<LibraryEntry> {
        self.upsert_media(media).await?;
        let completed = media
            .total_units()
            .is_some_and(|t| t > 0 && progress >= t as f64);
        let status = if completed { "COMPLETED" } else { "CURRENT" };
        sqlx::query(
            "INSERT INTO library (media_id, status, progress, position_s, position_unit, synced, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?6, 0, ?5)
             ON CONFLICT(media_id) DO UPDATE SET
               progress = ?3, position_s = ?4, position_unit = ?6,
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
        .bind(place.map(|p| p.1))
        .bind(now())
        .bind(place.map(|p| p.0))
        .execute(&self.pool)
        .await?;
        self.entry(media.id).await?.context("library row missing")
    }

    /// Saves how far into an episode or chapter the person is, without touching sync state.
    pub async fn set_position(
        &self,
        media_id: i64,
        unit: f64,
        position: f64,
    ) -> anyhow::Result<()> {
        sqlx::query("UPDATE library SET position_s = ?, position_unit = ?, updated_at = MAX(?, updated_at) WHERE media_id = ?")
            .bind(position)
            .bind(unit)
            .bind(now())
            .bind(media_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Going through a finished title again starts from the beginning, and completing one means
    /// every episode or chapter was watched or read.
    pub async fn set_status(
        &self,
        media: &MediaSummary,
        status: ListStatus,
        score: Option<f64>,
    ) -> anyhow::Result<LibraryEntry> {
        self.upsert_media(media).await?;
        let all = media
            .total_units()
            .filter(|n| *n > 0 && status == ListStatus::Completed);
        sqlx::query(
            "INSERT INTO library (media_id, status, progress, score, synced, updated_at)
             VALUES (?1, ?2, COALESCE(?5, 0), ?3, 0, ?4)
             ON CONFLICT(media_id) DO UPDATE SET status = ?2, score = COALESCE(?3, library.score),
               progress = CASE WHEN library.status = 'COMPLETED' AND ?2 = 'REPEATING' THEN 0
                               ELSE MAX(library.progress, COALESCE(?5, 0)) END,
               position_s = CASE WHEN ?5 > library.progress OR (library.status = 'COMPLETED' AND ?2 = 'REPEATING') THEN NULL ELSE library.position_s END,
               position_unit = CASE WHEN ?5 > library.progress OR (library.status = 'COMPLETED' AND ?2 = 'REPEATING') THEN NULL ELSE library.position_unit END,
               synced = 0, updated_at = MAX(?4, library.updated_at + 1)",
        )
        .bind(media.id)
        .bind(status.as_str())
        .bind(score)
        .bind(now())
        .bind(all.map(|n| n as f64))
        .execute(&self.pool)
        .await?;
        self.entry(media.id).await?.context("library row missing")
    }

    /// Changes to send to this AniList account. Titles that weren't compared with the account yet
    /// are left out, see `uncompared`.
    pub async fn unsynced(&self, user: i64) -> anyhow::Result<Vec<LibraryEntry>> {
        let sql = format!(
            "{} WHERE l.synced = 0 AND l.anilist_user = ?",
            Self::LIBRARY_SELECT
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(user)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::library_row).collect()
    }

    pub async fn unsynced_count(&self) -> anyhow::Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM library WHERE synced = 0")
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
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
        let Some(json) = self.get_value("settings").await? else {
            return Ok(Settings::default());
        };
        let (settings, lossy) = lenient_settings(&json);
        if lossy {
            tracing::warn!(
                "some saved settings couldn't be read; the original was kept as settings_backup"
            );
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
        let row: Option<(String,)> =
            sqlx::query_as("SELECT prefs FROM reader_prefs WHERE media_id = ?")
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

    pub async fn upsert_extension(
        &self,
        id: &str,
        kind: MediaKind,
        version: &str,
    ) -> anyhow::Result<()> {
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
        sqlx::query("DELETE FROM extensions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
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
        Ok(DownloadJob {
            download,
            source_id: source_id.unwrap_or_default(),
            volume,
            items,
            options,
        })
    }

    pub async fn queue_job(&self, job: &NewJob<'_>) -> anyhow::Result<()> {
        let first = job
            .items
            .first()
            .context("a download needs at least one chapter")?;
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
        Ok(self.jobs().await?.into_iter().map(|j| j.download).collect())
    }

    pub async fn jobs(&self) -> anyhow::Result<Vec<DownloadJob>> {
        let sql = format!(
            "{} ORDER BY created_at DESC, rowid DESC",
            Self::DOWNLOAD_SELECT
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::job_row).collect()
    }

    pub async fn download(&self, id: &str) -> anyhow::Result<Option<MangaDownload>> {
        Ok(self.job(id).await?.map(|j| j.download))
    }

    pub async fn job(&self, id: &str) -> anyhow::Result<Option<DownloadJob>> {
        let sql = format!("{} WHERE id = ?", Self::DOWNLOAD_SELECT);
        let row = sqlx::query(AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(Self::job_row).transpose()
    }

    /// Finished downloads of a title, newest first.
    pub async fn finished_jobs(&self, media_id: i64) -> anyhow::Result<Vec<DownloadJob>> {
        let sql = format!(
            "{} WHERE media_id = ? AND state = 'done' ORDER BY created_at DESC, rowid DESC",
            Self::DOWNLOAD_SELECT
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(media_id)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(Self::job_row).collect()
    }

    pub async fn downloaded_chapters(
        &self,
        media_id: i64,
    ) -> anyhow::Result<Vec<DownloadedChapter>> {
        let mut out: Vec<DownloadedChapter> = vec![];
        for job in self.finished_jobs(media_id).await? {
            for item in job.items {
                if !out
                    .iter()
                    .any(|d| d.is(item.number, &job.source_id, &item.chapter_id))
                {
                    out.push(DownloadedChapter {
                        number: item.number,
                        source_id: job.source_id.clone(),
                        chapter_id: item.chapter_id,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.number.total_cmp(&b.number));
        Ok(out)
    }

    /// The downloads that have this chapter, and its place in each. Downloads of just this chapter
    /// come first, then the newest. The file can be gone, or in a format that can't be opened.
    pub async fn downloaded_items(
        &self,
        media_id: i64,
        number: f64,
        source_id: &str,
        chapter_id: &str,
    ) -> anyhow::Result<Vec<(DownloadJob, usize)>> {
        let mut found: Vec<(DownloadJob, usize)> = vec![];
        for job in self.finished_jobs(media_id).await? {
            let exact = job
                .items
                .iter()
                .position(|it| job.source_id == source_id && it.chapter_id == chapter_id);
            // Chapters without a number all have number 0.
            let numbered = || {
                job.items
                    .iter()
                    .position(|it| number != 0.0 && it.number == number)
            };
            if let Some(i) = exact.or_else(numbered) {
                found.push((job, i));
            }
        }
        found.sort_by_key(|(job, _)| job.items.len() > 1);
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

    pub async fn finish_job(
        &self,
        id: &str,
        state: &str,
        error: Option<&str>,
    ) -> anyhow::Result<()> {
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
        sqlx::query("DELETE FROM downloads WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- torrents ----------------------------------------------------------

    pub async fn tag_torrent(
        &self,
        info_hash: &str,
        media_id: Option<i64>,
        episode: Option<f64>,
    ) -> anyhow::Result<()> {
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
        Ok(
            sqlx::query_as("SELECT info_hash, media_id, episode FROM torrents")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn untag_torrent(&self, info_hash: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM torrents WHERE info_hash = ?")
            .bind(info_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
