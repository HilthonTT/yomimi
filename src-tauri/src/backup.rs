//! Automatic backups: the same file as Export, written on a schedule.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::{BackupStatus, Settings};
use yomimi_store::Store;

use crate::AppState;

const LAST_KEY: &str = "auto_backup_at";
const PREFIX: &str = "yomimi-auto-";

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `yomimi-auto-2026-12-24-153000.json`, in UTC, so sorting by name sorts by age.
fn file_name(unix: i64) -> String {
    let (days, secs) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{PREFIX}{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}.json",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Only names `file_name` makes, so nothing else in a folder the person picked is ever deleted.
fn is_ours(name: &str) -> bool {
    let Some(stamp) = name
        .strip_prefix(PREFIX)
        .and_then(|n| n.strip_suffix(".json"))
    else {
        return false;
    };
    stamp.len() == 17
        && stamp.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 4 | 7 | 10) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

pub fn folder(state: &AppState, settings: &Settings) -> PathBuf {
    match settings
        .auto_backup
        .folder
        .as_deref()
        .filter(|f| !f.is_empty())
    {
        Some(f) => PathBuf::from(f),
        None => state.paths.data.join("backups"),
    }
}

fn due(last: Option<i64>, now: i64, every_hours: u32) -> bool {
    // A time in the future means the clock was changed; don't wait for it.
    last.is_none_or(|t| t > now || now - t >= i64::from(every_hours.max(1)) * 3600)
}

/// Writes one backup and deletes the oldest beyond `keep`. None when there's nothing to save yet:
/// after losing the database, empty backups would otherwise push out the good ones.
async fn write(store: &Store, dir: &Path, keep: u32, at: i64) -> anyhow::Result<Option<PathBuf>> {
    let data = store.export_json().await?;
    if ["library", "history", "bookmarks", "notes"]
        .iter()
        .all(|k| data[k].as_array().is_none_or(|a| a.is_empty()))
    {
        return Ok(None);
    }
    let bytes = serde_json::to_vec_pretty(&data)?;
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let failed = || format!("Couldn't save a backup in {}", dir.display());
        std::fs::create_dir_all(&dir).with_context(failed)?;
        let path = dir.join(file_name(at));
        // Written under another name first, so a crash or a full disk never leaves half a backup.
        let partial = path.with_extension("json.part");
        let saved = std::fs::File::create(&partial)
            .and_then(|mut f| {
                std::io::Write::write_all(&mut f, &bytes)?;
                f.sync_all()
            })
            .and_then(|()| std::fs::rename(&partial, &path));
        if saved.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        saved.with_context(failed)?;

        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .with_context(failed)?
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| is_ours(n))
            .collect();
        names.sort_unstable_by(|a, b| b.cmp(a));
        for old in names.iter().skip(keep.max(1) as usize) {
            if let Err(e) = std::fs::remove_file(dir.join(old)) {
                tracing::warn!("couldn't delete the old backup {old}: {e}");
            }
        }
        Ok(Some(path))
    })
    .await?
}

/// Backs up now, whatever the schedule says.
pub async fn run(state: &AppState) -> anyhow::Result<Option<PathBuf>> {
    let mut error = state.backup_error.lock().await;
    let settings = state.settings().await;
    let at = now();
    let result = write(
        &state.store,
        &folder(state, &settings),
        settings.auto_backup.keep,
        at,
    )
    .await;
    *error = result.as_ref().err().map(crate::error::describe);
    if matches!(result, Ok(Some(_))) {
        state.store.set_value(LAST_KEY, &at.to_string()).await?;
    }
    result
}

async fn last(state: &AppState) -> anyhow::Result<Option<i64>> {
    Ok(state
        .store
        .get_value(LAST_KEY)
        .await?
        .and_then(|v| v.parse().ok()))
}

pub async fn status(state: &AppState) -> anyhow::Result<BackupStatus> {
    let folder = folder(state, &state.settings().await)
        .to_string_lossy()
        .into_owned();
    Ok(BackupStatus {
        folder,
        last: last(state).await?,
        error: state.backup_error.lock().await.clone(),
    })
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut warned = false;
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            let state = app.state::<AppState>();
            let auto = state.settings().await.auto_backup;
            if auto.enabled
                && due(
                    last(&state).await.unwrap_or_default(),
                    now(),
                    auto.every_hours,
                )
            {
                match run(&state).await {
                    Ok(_) => warned = false,
                    Err(e) => {
                        tracing::warn!("automatic backup failed: {e:#}");
                        // It tries again every ten minutes; saying so once is enough.
                        if !std::mem::replace(&mut warned, true) {
                            let _ = app.emit(
                                "toast",
                                format!("Automatic backup failed. {}", crate::error::describe(&e)),
                            );
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_dates_and_recognised() {
        assert_eq!(file_name(0), "yomimi-auto-1970-01-01-000000.json");
        assert_eq!(
            file_name(1_709_210_096),
            "yomimi-auto-2024-02-29-123456.json"
        );
        assert!(is_ours(&file_name(1_709_210_096)));
        for other in [
            "yomimi-backup.json",
            "yomimi-auto-.json",
            "yomimi-auto-my-own-notes-here.json",
            "yomimi-auto-2024-02-29-123456.json.part",
        ] {
            assert!(!is_ours(other), "{other}");
        }
    }

    #[test]
    fn waits_for_the_interval() {
        assert!(due(None, 1000, 24));
        assert!(!due(Some(0), 24 * 3600 - 1, 24));
        assert!(due(Some(0), 24 * 3600, 24));
        assert!(
            due(Some(5000), 1000, 24),
            "a clock set back must not stop backups"
        );
    }

    #[tokio::test]
    async fn keeps_the_newest_and_leaves_other_files_alone() {
        let dir = std::env::temp_dir().join(format!("yomimi-backup-{}", uuid::Uuid::new_v4()));
        let store = Store::in_memory().await.unwrap();
        assert!(
            write(&store, &dir, 2, 0).await.unwrap().is_none(),
            "an empty library isn't backed up"
        );
        assert!(!dir.exists());

        let entry = yomimi_core::SourceEntry {
            id: "/m".into(),
            title: "M".into(),
            cover: None,
        };
        store.add_bookmark("ext", &entry, None).await.unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("yomimi-backup.json"), "mine").unwrap();
        for day in 0..4 {
            write(&store, &dir, 2, day * 86_400).await.unwrap().unwrap();
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "yomimi-auto-1970-01-03-000000.json",
                "yomimi-auto-1970-01-04-000000.json",
                "yomimi-backup.json"
            ]
        );

        let saved = serde_json::from_slice(&std::fs::read(dir.join(&names[1])).unwrap()).unwrap();
        let restored = Store::in_memory().await.unwrap();
        restored.import_json(&saved).await.unwrap();
        assert_eq!(restored.bookmarks().await.unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
