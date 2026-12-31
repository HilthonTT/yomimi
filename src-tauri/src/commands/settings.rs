use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;
use yomimi_core::{
    AppInfo, BackupStatus, Dns, DnsTest, LockStatus, SeriesUsage, Settings, StorageUsage,
    UpdateInfo, UpdateProgress,
};

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    let settings = state.settings().await;
    Ok(if crate::remote::is_remote_call() {
        without_secrets(settings)
    } else {
        settings
    })
}

/// `base` is what the window had before the change. Only the differences are saved, so an older
/// copy doesn't undo changes made elsewhere.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
    base: Option<Settings>,
) -> Result<Settings> {
    let remote = crate::remote::is_remote_call();
    {
        let mut current = state.settings.write().await;
        if let Some(base) = base {
            settings = yomimi_core::merge_settings(&base, &settings, &current)?;
        }
        if remote {
            keep_host_settings(&mut settings, current.clone());
        }
        state.store.save_settings(&settings).await?;
        *current = settings.clone();
    }
    let _ = app.emit("settings-changed", ());
    state
        .hub
        .torrents
        .set_limits(settings.upload_limit_kbps, settings.download_limit_kbps);
    state
        .hub
        .pages
        .set_limit(settings.page_cache_mb * 1024 * 1024);
    state
        .hub
        .set_encoder(settings.hw_encoder.clone().filter(|e| !e.is_empty()))
        .await;
    state.builtins.configure(&settings);
    if settings.incognito {
        state.presence.clear();
    }
    state.downloads_wake.notify_one();
    crate::remote::apply(&app).await;
    Ok(if remote {
        without_secrets(settings)
    } else {
        settings
    })
}

/// Settings that decide which programs, folders, servers and accounts this computer uses can
/// only be changed on it, not from a browser signed in to remote access.
fn keep_host_settings(new: &mut Settings, current: Settings) {
    new.external_player = current.external_player;
    new.download_dir = current.download_dir;
    new.local = current.local;
    new.appearance.background = current.appearance.background;
    new.torrent_client = current.torrent_client;
    new.torrent_search.sites = current.torrent_search.sites;
    new.extension_repo = current.extension_repo;
    new.remote = current.remote;
    new.dns = current.dns;
    new.auto_backup = current.auto_backup;
    new.lock_after_minutes = current.lock_after_minutes;
    new.discord = current.discord;
    new.kindle = current.kindle;
    new.anilist_client_id = current.anilist_client_id;
    new.mal_client_id = current.mal_client_id;
    new.simkl_client_id = current.simkl_client_id;
    new.shikimori_client_id = current.shikimori_client_id;
}

fn without_secrets(mut settings: Settings) -> Settings {
    settings.torrent_client.password.clear();
    settings
}

#[tauri::command]
pub async fn post_download_command(state: State<'_, AppState>) -> Result<String> {
    Ok(state
        .store
        .get_value(crate::worker::POST_COMMAND_KEY)
        .await?
        .unwrap_or_default())
}

#[tauri::command]
pub async fn set_post_download_command(state: State<'_, AppState>, command: String) -> Result<()> {
    state
        .store
        .set_value(crate::worker::POST_COMMAND_KEY, command.trim())
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn choose_background(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<Settings>> {
    let Some(path) = super::pick_file(
        &app,
        "Image",
        &["png", "jpg", "jpeg", "webp", "gif", "avif"],
    )
    .await
    else {
        return Ok(None);
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("img")
        .to_ascii_lowercase();
    let name = format!("background-{}.{ext}", unix_now());
    tokio::fs::copy(&path, state.paths.data.join(&name)).await?;
    Ok(Some(set_background(&app, &state, Some(name)).await?))
}

#[tauri::command]
pub async fn clear_background(app: AppHandle, state: State<'_, AppState>) -> Result<Settings> {
    set_background(&app, &state, None).await
}

async fn set_background(
    app: &AppHandle,
    state: &AppState,
    name: Option<String>,
) -> Result<Settings> {
    let mut current = state.settings.write().await;
    let mut settings = current.clone();
    if let Some(old) = settings
        .appearance
        .background
        .take()
        .and_then(|n| background_path(&state.paths.data, &n))
    {
        let _ = tokio::fs::remove_file(old).await;
    }
    *state.hub.background.write().unwrap() = name
        .as_deref()
        .and_then(|n| background_path(&state.paths.data, n));
    settings.appearance.background = name;
    state.store.save_settings(&settings).await?;
    *current = settings.clone();
    let _ = app.emit("settings-changed", ());
    Ok(settings)
}

pub(crate) fn background_path(data: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let mut parts = std::path::Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(std::path::Component::Normal(_)), None) => Some(data.join(name)),
        _ => None,
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[tauri::command]
pub async fn export_data(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>> {
    let Some(path) = super::save_file(&app, "yomimi-backup.json", "JSON", &["json"]).await else {
        return Ok(None);
    };
    let v = state.store.export_json().await?;
    tokio::fs::write(&path, serde_json::to_vec_pretty(&v)?).await?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Saves the airing schedule, made by the interface, where the person chooses.
#[tauri::command]
pub async fn save_calendar(app: AppHandle, content: String) -> Result<Option<String>> {
    let Some(path) = super::save_file(&app, "yomimi-schedule.ics", "iCalendar", &["ics"]).await
    else {
        return Ok(None);
    };
    tokio::fs::write(&path, content).await?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn import_data(app: AppHandle, state: State<'_, AppState>) -> Result<Option<usize>> {
    let Some(path) = super::pick_file(&app, "JSON", &["json"]).await else {
        return Ok(None);
    };
    let bytes = anyhow::Context::with_context(tokio::fs::read(&path).await, || {
        format!("Couldn't read {}", path.display())
    })?;
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return err("That file isn't a yomimi backup. Choose the .json file made by Export data.");
    };
    let n = state.store.import_json(&v).await?;
    let s = state.store.settings().await?;
    state
        .hub
        .torrents
        .set_limits(s.upload_limit_kbps, s.download_limit_kbps);
    state.hub.pages.set_limit(s.page_cache_mb * 1024 * 1024);
    state
        .hub
        .set_encoder(s.hw_encoder.clone().filter(|e| !e.is_empty()))
        .await;
    state.builtins.configure(&s);
    *state.settings.write().await = s;
    let _ = app.emit("settings-changed", ());
    crate::remote::apply(&app).await;
    let _ = app.emit("library-changed", ());
    Ok(Some(n))
}

#[tauri::command]
pub async fn backup_status(state: State<'_, AppState>) -> Result<BackupStatus> {
    Ok(crate::backup::status(&state).await?)
}

/// Returns the file it wrote, or None when there's nothing to back up yet.
#[tauri::command]
pub async fn backup_now(state: State<'_, AppState>) -> Result<Option<String>> {
    Ok(crate::backup::run(&state)
        .await?
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn open_backups_folder(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    let dir = crate::backup::folder(&state, &state.settings().await);
    tokio::fs::create_dir_all(&dir).await?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)?;
    Ok(())
}

#[tauri::command]
pub async fn lock_status(state: State<'_, AppState>) -> Result<LockStatus> {
    Ok(state.lock.status())
}

#[tauri::command]
pub async fn lock_now(app: AppHandle) -> Result<()> {
    crate::lock::lock(&app);
    Ok(())
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, password: String) -> Result<()> {
    Ok(state.lock.unlock(&password).await?)
}

/// Sets or changes the lock password, or turns the lock off with None.
#[tauri::command]
pub async fn set_lock_password(
    state: State<'_, AppState>,
    current: String,
    password: Option<String>,
) -> Result<LockStatus> {
    state
        .lock
        .set_password(&current, password.as_deref())
        .await?;
    Ok(state.lock.status())
}

#[tauri::command]
pub async fn clear_page_cache(state: State<'_, AppState>) -> Result<()> {
    Ok(state.hub.pages.clear()?)
}

#[tauri::command]
pub async fn detect_encoder(state: State<'_, AppState>) -> Result<Option<String>> {
    Ok(yomimi_media::transcode::detect_encoder(&state.hub.tools.ffmpeg).await)
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<UpdateInfo>> {
    state.check_online().await?;
    Ok(app
        .updater()?
        .check()
        .await
        .map_err(update_error)?
        .as_ref()
        .map(crate::updates::info))
}

fn update_error(e: tauri_plugin_updater::Error) -> crate::error::Error {
    use tauri_plugin_updater::Error as U;
    match e {
        U::ReleaseNotFound | U::Serialization(_) => crate::error::Error(
            "The latest release doesn't offer in-app updates yet. Download the new version from the website instead.".into(),
        ),
        U::TargetNotFound(_) | U::TargetsNotFound(_) => crate::error::Error(
            "The latest release has no in-app update for this system. Download it from the website instead.".into(),
        ),
        e => e.into(),
    }
}

#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, AppState>) -> Result<bool> {
    state.check_online().await?;
    let Some(update) = app.updater()?.check().await.map_err(update_error)? else {
        return Ok(false);
    };
    let mut downloaded = 0u64;
    let mut sent: Option<std::time::Instant> = None;
    let progress_app = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                // A few updates a second are enough for a progress bar.
                if sent.is_none_or(|t| t.elapsed().as_millis() >= 150) || total == Some(downloaded)
                {
                    sent = Some(std::time::Instant::now());
                    let _ =
                        progress_app.emit("update-progress", UpdateProgress { downloaded, total });
                }
            },
            || {},
        )
        .await
        .map_err(update_error)?;
    crate::updates::keep_notes(&app, &crate::updates::info(&update)).await;

    // On Windows, `install` starts the installer with ShellExecuteW, which needs a
    // single-threaded COM apartment. Async commands run on tokio workers that have none,
    // and the launch then fails with "the system is out of memory or resources".
    // The main thread is STA (WebView2 requires it), so the installer is started there.
    #[cfg(windows)]
    let installed = {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(update.install(bytes));
        })?;
        rx.await
            .map_err(|_| crate::error::Error("The update was interrupted. Try again.".into()))?
    };
    #[cfg(not(windows))]
    let installed = tauri::async_runtime::spawn_blocking(move || update.install(bytes)).await?;

    installed.map_err(install_error)?;
    app.restart();
}

fn install_error(e: tauri_plugin_updater::Error) -> crate::error::Error {
    tracing::error!("installing the update failed: {e:?}");
    match e {
        tauri_plugin_updater::Error::Io(io) => crate::error::Error(format!(
            "yomimi couldn't start the installer ({io}). Download the installer from the website and run it: it updates yomimi in place, so you don't need to uninstall first."
        )),
        e => update_error(e),
    }
}

/// The notes of the version just installed, once after an update.
#[tauri::command]
pub async fn whats_new(app: AppHandle) -> Result<Option<UpdateInfo>> {
    Ok(crate::updates::whats_new(&app).await)
}

#[tauri::command]
pub async fn dismiss_whats_new(app: AppHandle) -> Result<()> {
    crate::updates::seen(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn app_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.paths.data.to_string_lossy().into_owned(),
        downloads_dir: state.paths.downloads.to_string_lossy().into_owned(),
        logs_dir: state.paths.logs.to_string_lossy().into_owned(),
        ffmpeg: state.hub.tools.ffmpeg.to_string_lossy().into_owned(),
        encoder: state.settings().await.hw_encoder,
    })
}

#[tauri::command]
pub async fn open_logs_folder(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    app.opener()
        .open_path(state.paths.logs.to_string_lossy(), None::<&str>)?;
    Ok(())
}

#[tauri::command]
pub async fn choose_folder(app: AppHandle) -> Result<Option<String>> {
    Ok(super::pick_folder(&app)
        .await
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn page_cache_size(state: State<'_, AppState>) -> Result<u64> {
    Ok(tokio::task::block_in_place(|| state.hub.pages.size()))
}

fn dir_size(path: &std::path::Path) -> (u64, usize) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    let mut total = (0, 0);
    for e in entries.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            let (b, n) = dir_size(&e.path());
            total.0 += b;
            total.1 += n;
        } else {
            total.0 += meta.len();
            total.1 += 1;
        }
    }
    total
}

#[tauri::command]
pub async fn storage_usage(state: State<'_, AppState>) -> Result<StorageUsage> {
    let manga_dir = state.paths.manga_dir();
    let downloads = state.paths.downloads.clone();
    let db = state.paths.data.join("yomimi.db");
    let page_cache = tokio::task::block_in_place(|| state.hub.pages.size());
    let (manga, other_downloads, database) = tokio::task::spawn_blocking(move || {
        let mut manga: Vec<SeriesUsage> = std::fs::read_dir(&manga_dir)
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| {
                        let (bytes, files) = dir_size(&e.path());
                        SeriesUsage {
                            name: e.file_name().to_string_lossy().into_owned(),
                            bytes,
                            files,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        manga.sort_by_key(|m| std::cmp::Reverse(m.bytes));
        let manga_total: u64 = manga.iter().map(|m| m.bytes).sum();
        let other = dir_size(&downloads).0.saturating_sub(manga_total);
        let database = ["", "-wal", "-shm"]
            .iter()
            .filter_map(|suffix| std::fs::metadata(format!("{}{suffix}", db.display())).ok())
            .map(|m| m.len())
            .sum();
        (manga, other, database)
    })
    .await?;
    Ok(StorageUsage {
        page_cache,
        manga,
        other_downloads,
        database,
    })
}

fn series_dir(manga_dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let mut parts = std::path::Path::new(name).components();
    let valid = !name.contains(['/', '\\', ':'])
        && matches!(parts.next(), Some(std::path::Component::Normal(_)))
        && parts.next().is_none();
    valid.then(|| manga_dir.join(name))
}

#[tauri::command]
pub async fn delete_manga_series(state: State<'_, AppState>, name: String) -> Result<usize> {
    let Some(dir) = series_dir(&state.paths.manga_dir(), &name) else {
        return err(
            "yomimi can't delete that folder from here. Delete it from your file manager instead.",
        );
    };
    let downloads = state.store.downloads().await?;
    if downloads
        .iter()
        .any(|d| d.state == "active" && std::path::Path::new(&d.path).starts_with(&dir))
    {
        return err(
            "A chapter of this series is downloading right now; try again when it finishes.",
        );
    }
    let mut removed = 0;
    for d in downloads
        .iter()
        .filter(|d| std::path::Path::new(&d.path).starts_with(&dir))
    {
        state.store.delete_download(&d.id).await?;
        crate::spool::Spool::new(&state.paths.downloads, &d.id).clear();
        removed += 1;
    }
    if dir.is_dir() {
        tokio::fs::remove_dir_all(&dir).await?;
    }
    Ok(removed)
}

#[tauri::command]
pub async fn prune_downloads(state: State<'_, AppState>) -> Result<usize> {
    let mut removed = 0;
    for d in state.store.downloads().await? {
        if d.state == "done" && !std::path::Path::new(&d.path).exists() {
            state.store.delete_download(&d.id).await?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_dns(
    state: State<'_, AppState>,
    dns: Dns,
    host: Option<String>,
) -> Result<DnsTest> {
    state.check_online().await?;
    let host = host
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| "graphql.anilist.co".into());
    let start = std::time::Instant::now();
    let (addresses, via_doh) = match crate::dns::endpoint(&dns) {
        Some(url) => {
            let ips = crate::dns::DohResolver::new(url)?
                .lookup(host.trim())
                .await?;
            (ips.into_iter().map(|ip| ip.to_string()).collect(), true)
        }
        None => {
            if dns.provider == "custom" {
                return err("The custom address must start with https://");
            }
            let addrs = tokio::net::lookup_host((host.trim(), 0)).await?;
            (addrs.map(|a| a.ip().to_string()).collect(), false)
        }
    };
    Ok(DnsTest {
        addresses,
        millis: start.elapsed().as_millis() as u64,
        via_doh,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use yomimi_core::Settings;

    use super::{keep_host_settings, series_dir, without_secrets};

    #[test]
    fn remote_changes_leave_host_settings_alone() {
        let mut current = Settings::default();
        current.torrent_client.url = "http://nas:8080".into();
        current.torrent_client.password = "hunter22".into();
        current.external_player.mpv_path = "/usr/bin/mpv".into();
        assert!(
            without_secrets(current.clone())
                .torrent_client
                .password
                .is_empty()
        );

        // What a browser sends back: no password, and things it shouldn't decide.
        let mut sent = Settings {
            language: "fr".into(),
            extension_repo: "http://evil".into(),
            ..Default::default()
        };
        sent.external_player.mpv_path = "/tmp/x".into();
        sent.remote.enabled = true;
        keep_host_settings(&mut sent, current.clone());
        assert_eq!(
            sent,
            Settings {
                language: "fr".into(),
                ..current
            }
        );
    }

    #[test]
    fn series_dir_stays_inside_the_manga_folder() {
        let base = Path::new("/data/downloads/manga");
        assert_eq!(series_dir(base, "One Piece"), Some(base.join("One Piece")));
        for bad in ["", ".", "..", "a/b", "a\\b", "C:", "C:x", "/etc"] {
            assert_eq!(series_dir(base, bad), None, "{bad:?}");
        }
    }
}
