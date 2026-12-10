use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use yomimi_core::{LibraryEntry, MediaServer, SubtitleTrack};

use crate::AppState;
use crate::error::Result;

#[tauri::command(rename_all = "snake_case")]
pub async fn close_session(state: State<'_, AppState>, id: String) -> Result<()> {
    let torrent = state.hub.session(&id).ok().and_then(|s| s.info.torrent_id);
    state.hub.close(&id);
    if let Some(t) = torrent
        && !state.settings().await.keep_torrents_after_watch
    {
        let _ = state.hub.torrents.remove(t, true).await;
    }
    Ok(())
}

/// Saves where the user is. Past 85% the episode counts as watched.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_position(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
) -> Result<Option<LibraryEntry>> {
    let entry = state.store.entry(media_id).await?;
    let progress = entry.as_ref().map(|e| e.progress).unwrap_or(0.0);
    if duration > 0.0 && position / duration >= 0.85 {
        if episode > progress {
            let media = super::anime::summary(&state, media_id).await?;
            let e = state.store.set_progress(&media, episode, None).await?;
            let _ = app.emit("library-changed", ());
            return Ok(Some(e));
        }
        return Ok(entry);
    }
    if (progress + 1.0 - episode).abs() < f64::EPSILON {
        if entry.is_some() {
            state.store.set_position(media_id, Some(position)).await?;
        } else {
            let media = super::anime::summary(&state, media_id).await?;
            state.store.set_progress(&media, progress, Some(position)).await?;
            let _ = app.emit("library-changed", ());
        }
    }
    Ok(state.store.entry(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn load_subtitle_file(app: AppHandle, state: State<'_, AppState>, session: String) -> Result<Option<SubtitleTrack>> {
    let Some(path) = super::pick_file(&app, "Subtitles", &["ass", "ssa", "srt", "vtt"]).await else {
        return Ok(None);
    };
    let bytes = tokio::fs::read(&path).await?;
    let text = String::from_utf8_lossy(&bytes);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Some(state.hub.add_external_subs(&session, &name, &text)?))
}

#[tauri::command]
pub async fn set_fullscreen(window: WebviewWindow, fullscreen: bool) -> Result<()> {
    window.set_fullscreen(fullscreen)?;
    Ok(())
}

#[tauri::command]
pub async fn is_fullscreen(app: AppHandle) -> Result<bool> {
    Ok(app.get_webview_window("main").map(|w| w.is_fullscreen().unwrap_or(false)).unwrap_or(false))
}

#[tauri::command]
pub async fn media_server(state: State<'_, AppState>) -> Result<MediaServer> {
    Ok(MediaServer { base: state.hub.base().to_string() })
}
