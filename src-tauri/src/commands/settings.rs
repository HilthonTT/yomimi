use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;
use yomimi_core::{AppInfo, Settings};

use crate::AppState;
use crate::error::Result;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    Ok(state.settings().await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings> {
    state.store.save_settings(&settings).await?;
    state.hub.torrents.set_limits(settings.upload_limit_kbps, settings.download_limit_kbps);
    state.hub.pages.set_limit(settings.page_cache_mb * 1024 * 1024);
    state.hub.set_encoder(settings.hw_encoder.clone().filter(|e| !e.is_empty())).await;
    *state.settings.write().await = settings.clone();
    crate::remote::apply(&app).await;
    Ok(settings)
}

#[tauri::command]
pub async fn choose_background(app: AppHandle, state: State<'_, AppState>) -> Result<Option<Settings>> {
    let Some(path) = super::pick_file(&app, "Image", &["png", "jpg", "jpeg", "webp", "gif", "avif"]).await else {
        return Ok(None);
    };
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("img").to_ascii_lowercase();
    let name = format!("background-{}.{ext}", unix_now());
    tokio::fs::copy(&path, state.paths.data.join(&name)).await?;
    Ok(Some(set_background(&state, Some(name)).await?))
}

#[tauri::command]
pub async fn clear_background(state: State<'_, AppState>) -> Result<Settings> {
    set_background(&state, None).await
}

async fn set_background(state: &AppState, name: Option<String>) -> Result<Settings> {
    let mut settings = state.settings().await;
    if let Some(old) = settings.appearance.background.take() {
        let _ = tokio::fs::remove_file(state.paths.data.join(old)).await;
    }
    *state.hub.background.write().unwrap() = name.as_ref().map(|n| state.paths.data.join(n));
    settings.appearance.background = name;
    state.store.save_settings(&settings).await?;
    *state.settings.write().await = settings.clone();
    Ok(settings)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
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

#[tauri::command]
pub async fn import_data(app: AppHandle, state: State<'_, AppState>) -> Result<Option<usize>> {
    let Some(path) = super::pick_file(&app, "JSON", &["json"]).await else { return Ok(None) };
    let v: serde_json::Value = serde_json::from_slice(&tokio::fs::read(path).await?)?;
    let n = state.store.import_json(&v).await?;
    let s = state.store.settings().await?;
    *state.settings.write().await = s;
    let _ = app.emit("library-changed", ());
    Ok(Some(n))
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
pub async fn check_update(app: AppHandle) -> Result<Option<String>> {
    Ok(app.updater()?.check().await?.map(|u| u.version))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<bool> {
    let Some(update) = app.updater()?.check().await? else { return Ok(false) };
    update.download_and_install(|_, _| {}, || {}).await?;
    app.restart();
}

#[tauri::command]
pub async fn app_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.paths.data.to_string_lossy().into_owned(),
        downloads_dir: state.paths.downloads.to_string_lossy().into_owned(),
        ffmpeg: state.hub.tools.ffmpeg.to_string_lossy().into_owned(),
        encoder: state.settings().await.hw_encoder,
    })
}

#[tauri::command]
pub async fn choose_folder(app: AppHandle) -> Result<Option<String>> {
    Ok(super::pick_folder(&app).await.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn page_cache_size(state: State<'_, AppState>) -> Result<u64> {
    Ok(tokio::task::block_in_place(|| state.hub.pages.size()))
}
