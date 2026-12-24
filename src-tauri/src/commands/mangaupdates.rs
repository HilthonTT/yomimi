use tauri::{AppHandle, Emitter, State};
use yomimi_core::MangaUpdatesState;

use crate::error::{Result, err};
use crate::sync::Service;
use crate::{AppState, mangaupdates};

#[tauri::command]
pub async fn mangaupdates_state(state: State<'_, AppState>) -> Result<MangaUpdatesState> {
    let Some(s) = mangaupdates::session(&state).await else {
        return Ok(MangaUpdatesState::default());
    };
    Ok(MangaUpdatesState {
        name: Some(s.user.name),
        avatar: s.user.avatar,
        pending: state.store.mangaupdates_pending_count().await?,
        sync: state.sync.status(Service::MangaUpdates),
        missing: state
            .store
            .mangaupdates_missing()
            .await?
            .into_iter()
            .map(|m| (m.id, m.title.display()))
            .collect(),
    })
}

#[tauri::command]
pub async fn mangaupdates_login(
    app: AppHandle,
    state: State<'_, AppState>,
    username: String,
    password: String,
) -> Result<MangaUpdatesState> {
    if username.trim().is_empty() || password.is_empty() {
        return err("Enter your MangaUpdates username and password.");
    }
    mangaupdates::login(&state, &username, &password).await?;
    let _ = app.emit("auth-changed", ());
    mangaupdates_state(state).await
}

#[tauri::command]
pub async fn mangaupdates_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    mangaupdates::logout(&state).await;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn mangaupdates_sync_now(state: State<'_, AppState>) -> Result<MangaUpdatesState> {
    if mangaupdates::session(&state).await.is_none() {
        return err("Log in to MangaUpdates first.");
    }
    mangaupdates::push_everything(&state).await?;
    mangaupdates_state(state).await
}

#[tauri::command]
pub async fn mangaupdates_copy_library(state: State<'_, AppState>) -> Result<MangaUpdatesState> {
    if mangaupdates::session(&state).await.is_none() {
        return err("Log in to MangaUpdates first.");
    }
    state.store.mangaupdates_reset().await?;
    mangaupdates::push_everything(&state).await?;
    mangaupdates_state(state).await
}

/// Matches a manga that wasn't found to a series on MangaUpdates, and sends it.
#[tauri::command(rename_all = "snake_case")]
pub async fn mangaupdates_link(
    state: State<'_, AppState>,
    media_id: i64,
    url: String,
) -> Result<MangaUpdatesState> {
    if mangaupdates::session(&state).await.is_none() {
        return err("Log in to MangaUpdates first.");
    }
    mangaupdates::link(&state, media_id, &url).await?;
    mangaupdates::push(&state).await?;
    mangaupdates_state(state).await
}
