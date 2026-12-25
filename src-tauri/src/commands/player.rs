use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use yomimi_core::{LibraryEntry, MediaServer, SubtitleTrack};

use crate::AppState;
use crate::error::Result;

#[tauri::command(rename_all = "snake_case")]
pub async fn close_session(state: State<'_, AppState>, id: String, position: f64) -> Result<()> {
    close(&state, &id, position).await;
    Ok(())
}

/// Ends a playback session that got to `position`.
pub async fn close(state: &AppState, id: &str, position: f64) {
    let session = state.hub.session(id).ok();
    state.hub.close(id);
    if let Some(s) = session
        && yomimi_core::is_watched(position, s.info.probe.duration.unwrap_or(0.0))
    {
        watched(state, &s.input).await;
    }
}

/// Deletes the files of an episode that was watched to the end, unless they're to be kept.
pub async fn watched(state: &AppState, input: &yomimi_media::Input) {
    if let yomimi_media::Input::Torrent { id, file } = *input
        && !state.settings().await.keep_torrents_after_watch
        && let Err(e) = state
            .hub
            .torrents
            .finish(id, file, state.torrent_in_use(id))
            .await
    {
        tracing::warn!("couldn't delete a watched episode: {e:#}");
    }
}

/// Saves where the user is. Past 85% the episode counts as watched.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_position(
    app: AppHandle,
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
) -> Result<Option<LibraryEntry>> {
    Ok(record_position(&app, media_id, episode, position, duration).await?)
}

pub async fn record_position(
    app: &AppHandle,
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
) -> anyhow::Result<Option<LibraryEntry>> {
    let state = app.state::<AppState>();
    if state.incognito().await {
        return state.store.entry(media_id).await;
    }
    super::history::record(
        &state,
        media_id,
        episode,
        Some(position),
        (duration > 0.0).then_some(duration),
    )
    .await;
    let entry = state.store.entry(media_id).await?;
    let progress = entry.as_ref().map(|e| e.progress).unwrap_or(0.0);
    if yomimi_core::is_watched(position, duration) {
        if episode > progress {
            let media = super::anime::summary(&state, media_id)
                .await
                .map_err(|e| anyhow::anyhow!(e.0))?;
            let e = state.store.set_progress(&media, episode, None).await?;
            let _ = app.emit("library-changed", ());
            return Ok(Some(e));
        }
        return Ok(entry);
    }
    if (progress + 1.0 - episode).abs() < f64::EPSILON {
        if entry.is_some() {
            state
                .store
                .set_position(media_id, episode, position)
                .await?;
        } else {
            let media = super::anime::summary(&state, media_id)
                .await
                .map_err(|e| anyhow::anyhow!(e.0))?;
            state
                .store
                .set_progress(&media, progress, Some((episode, position)))
                .await?;
            let _ = app.emit("library-changed", ());
        }
    }
    state.store.entry(media_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn load_subtitle_file(
    app: AppHandle,
    state: State<'_, AppState>,
    session: String,
) -> Result<Option<SubtitleTrack>> {
    let Some(path) = super::pick_file(&app, "Subtitles", &["ass", "ssa", "srt", "vtt"]).await
    else {
        return Ok(None);
    };
    let bytes = tokio::fs::read(&path).await?;
    let text = super::jimaku::decode(&bytes);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Some(state.hub.add_external_subs(&session, &name, &text)?))
}

#[tauri::command]
pub async fn set_fullscreen(window: WebviewWindow, fullscreen: bool) -> Result<()> {
    window.set_fullscreen(fullscreen)?;
    Ok(())
}

#[tauri::command]
pub async fn is_fullscreen(app: AppHandle) -> Result<bool> {
    Ok(app
        .get_webview_window("main")
        .map(|w| w.is_fullscreen().unwrap_or(false))
        .unwrap_or(false))
}

#[tauri::command]
pub async fn media_server(state: State<'_, AppState>) -> Result<MediaServer> {
    Ok(MediaServer {
        base: state.hub.base().to_string(),
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn presence_watching(
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
    paused: bool,
) -> Result<()> {
    if let Some(m) = state.store.cached_media(media_id).await? {
        state.presence.watching(
            &state.settings().await,
            &m,
            episode,
            position,
            duration,
            paused,
        );
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn presence_reading(
    state: State<'_, AppState>,
    media_id: i64,
    chapter: f64,
    page: usize,
    pages: usize,
) -> Result<()> {
    if let Some(m) = state.store.cached_media(media_id).await? {
        state
            .presence
            .reading(&state.settings().await, &m, chapter, page, pages);
    }
    Ok(())
}

#[tauri::command]
pub async fn presence_clear(state: State<'_, AppState>) -> Result<()> {
    state.presence.clear();
    Ok(())
}

#[tauri::command]
pub async fn stop_external(state: State<'_, AppState>) -> Result<()> {
    crate::external::stop(&state);
    Ok(())
}

#[tauri::command]
pub async fn choose_program(app: AppHandle) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file();
    if cfg!(windows) {
        dialog = dialog.add_filter("Program", &["exe"]);
    }
    dialog.pick_file(move |p| {
        let _ = tx.send(p.and_then(|p| p.into_path().ok()));
    });
    Ok(rx
        .await
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_screenshot(
    state: State<'_, AppState>,
    name: String,
    data: String,
) -> Result<String> {
    use base64::Engine;
    let Some(encoded) = data.strip_prefix("data:image/png;base64,") else {
        return crate::error::err("That isn't a PNG image.");
    };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
        return crate::error::err("The screenshot couldn't be read.");
    };
    let dir = state.paths.downloads.join("Screenshots");
    tokio::fs::create_dir_all(&dir).await?;
    let path = dir.join(format!("{}.png", yomimi_core::safe_name(&name)));
    tokio::fs::write(&path, bytes).await?;
    Ok(path.to_string_lossy().into_owned())
}
