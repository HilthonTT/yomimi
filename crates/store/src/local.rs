use std::collections::HashSet;

use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, Row};
use yomimi_core::{LocalFile, MediaKind};

use crate::Store;

pub struct ScannedRow {
    pub path: String,
    pub series_key: String,
    pub title: String,
    pub season: Option<u32>,
    pub unit: Option<f64>,
    pub volume: Option<f64>,
    pub size: i64,
    pub mtime: i64,
}

fn local_file(r: &SqliteRow) -> LocalFile {
    LocalFile {
        path: r.get("path"),
        kind: MediaKind::parse(r.get::<&str, _>("kind")).unwrap_or(MediaKind::Anime),
        series_key: r.get("series_key"),
        title: r.get("title"),
        media_id: r.get("media_id"),
        unit: r.get("unit"),
        volume: r.get("volume"),
        size: r.get("size"),
    }
}

const COLUMNS: &str = "path, kind, series_key, title, media_id, unit, volume, size";

impl Store {
    pub async fn replace_local_files(
        &self,
        kind: MediaKind,
        rows: &[ScannedRow],
    ) -> anyhow::Result<usize> {
        let mut tx = self.pool.begin().await?;
        let existing: Vec<String> =
            sqlx::query_scalar("SELECT path FROM local_files WHERE kind = ?")
                .bind(kind.as_str())
                .fetch_all(&mut *tx)
                .await?;
        let keep: HashSet<&str> = rows.iter().map(|r| r.path.as_str()).collect();
        let mut removed = 0;
        for path in existing.iter().filter(|p| !keep.contains(p.as_str())) {
            sqlx::query("DELETE FROM local_files WHERE path = ?")
                .bind(path)
                .execute(&mut *tx)
                .await?;
            removed += 1;
        }
        for r in rows {
            sqlx::query(
                "INSERT INTO local_files (path, kind, series_key, title, season, media_id, unit, volume, size, mtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, (SELECT media_id FROM local_matches WHERE kind = ?2 AND series_key = ?3), ?6, ?7, ?8, ?9)
                 ON CONFLICT(path) DO UPDATE SET kind = excluded.kind, series_key = excluded.series_key, title = excluded.title,
                   season = excluded.season, unit = excluded.unit, volume = excluded.volume, size = excluded.size,
                   mtime = excluded.mtime, media_id = excluded.media_id",
            )
            .bind(&r.path)
            .bind(kind.as_str())
            .bind(&r.series_key)
            .bind(&r.title)
            .bind(r.season.map(i64::from))
            .bind(r.unit)
            .bind(r.volume)
            .bind(r.size)
            .bind(r.mtime)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(removed)
    }

    pub async fn unmatched_series(
        &self,
        kind: MediaKind,
    ) -> anyhow::Result<Vec<(String, String, Option<u32>)>> {
        let rows = sqlx::query(
            "SELECT series_key, MIN(title) AS title, MAX(season) AS season FROM local_files
             WHERE kind = ? AND media_id IS NULL
               AND series_key NOT IN (SELECT series_key FROM local_matches WHERE kind = ? AND manual = 1)
             GROUP BY series_key",
        )
        .bind(kind.as_str())
        .bind(kind.as_str())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                (
                    r.get("series_key"),
                    r.get("title"),
                    r.get::<Option<i64>, _>("season").map(|s| s as u32),
                )
            })
            .collect())
    }

    pub async fn set_local_match(
        &self,
        kind: MediaKind,
        series_key: &str,
        media_id: Option<i64>,
        manual: bool,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO local_matches (kind, series_key, media_id, manual) VALUES (?, ?, ?, ?)
             ON CONFLICT(kind, series_key) DO UPDATE SET media_id = excluded.media_id, manual = excluded.manual",
        )
        .bind(kind.as_str())
        .bind(series_key)
        .bind(media_id)
        .bind(manual)
        .execute(&self.pool)
        .await?;
        sqlx::query("UPDATE local_files SET media_id = ? WHERE kind = ? AND series_key = ?")
            .bind(media_id)
            .bind(kind.as_str())
            .bind(series_key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn local_files(&self, kind: Option<MediaKind>) -> anyhow::Result<Vec<LocalFile>> {
        let rows = sqlx::query(AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM local_files WHERE ?1 IS NULL OR kind = ?1 ORDER BY series_key, volume, unit, path"
        )))
        .bind(kind.map(|k| k.as_str()))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(local_file).collect())
    }

    pub async fn local_files_for(&self, media_id: i64) -> anyhow::Result<Vec<LocalFile>> {
        let rows = sqlx::query(AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM local_files WHERE media_id = ? ORDER BY volume, unit, path"
        )))
        .bind(media_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(local_file).collect())
    }

    pub async fn is_local_file(&self, path: &str) -> anyhow::Result<bool> {
        let row: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM local_files WHERE path = ?")
            .bind(path)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.is_some())
    }

    pub async fn local_series_files(
        &self,
        kind: MediaKind,
        series_key: &str,
    ) -> anyhow::Result<Vec<LocalFile>> {
        let rows = sqlx::query(AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM local_files WHERE kind = ? AND series_key = ? ORDER BY volume, unit, path"
        )))
        .bind(kind.as_str())
        .bind(series_key)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(local_file).collect())
    }

    pub async fn local_episode(
        &self,
        media_id: i64,
        unit: f64,
    ) -> anyhow::Result<Option<LocalFile>> {
        let row = sqlx::query(AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM local_files WHERE media_id = ? AND unit = ? ORDER BY size DESC LIMIT 1"
        )))
        .bind(media_id)
        .bind(unit)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(local_file))
    }

    pub async fn local_file(&self, path: &str) -> anyhow::Result<Option<LocalFile>> {
        let row = sqlx::query(AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM local_files WHERE path = ?"
        )))
        .bind(path)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(local_file))
    }
}
