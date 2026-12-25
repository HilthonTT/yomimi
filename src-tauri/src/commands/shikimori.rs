use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use yomimi_core::ShikimoriState;

use crate::error::{Result, err};
use crate::sync::Service;
use crate::{AppState, shikimori};

#[tauri::command]
pub async fn shikimori_state(state: State<'_, AppState>) -> Result<ShikimoriState> {
    let session = shikimori::session(&state).await;
    Ok(ShikimoriState {
        pending: if session.is_some() {
            state.store.shikimori_pending_count().await?
        } else {
            0
        },
        name: session.as_ref().map(|s| s.user.name.clone()),
        avatar: session.and_then(|s| s.user.avatar),
        secret_set: shikimori::has_client_secret(&state).await,
        sync: state.sync.status(Service::Shikimori),
    })
}

/// Saves the secret of the person's Shikimori app. An empty one removes it.
#[tauri::command]
pub async fn shikimori_set_secret(
    state: State<'_, AppState>,
    secret: String,
) -> Result<ShikimoriState> {
    shikimori::set_client_secret(&state, &secret).await?;
    shikimori_state(state).await
}

#[tauri::command]
pub async fn shikimori_login(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    let url = shikimori::start_login(&state).await?;
    app.opener().open_url(url, None::<&str>)?;
    Ok(())
}

pub async fn handle_redirect(app: &AppHandle, url: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let user = shikimori::finish_login(&state, url).await?;
    let _ = app.emit("auth-changed", ());
    let _ = app.emit("toast", format!("Connected to Shikimori as {}", user.name));
    Ok(())
}

/// Finishes a login from the pasted address, when the browser didn't hand it back.
#[tauri::command]
pub async fn shikimori_finish_login(app: AppHandle, input: String) -> Result<()> {
    handle_redirect(&app, &input).await?;
    Ok(())
}

#[tauri::command]
pub async fn shikimori_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    shikimori::clear(&state).await;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn shikimori_sync_now(state: State<'_, AppState>) -> Result<ShikimoriState> {
    if shikimori::session(&state).await.is_none() {
        return err("Log in to Shikimori first.");
    }
    shikimori::push_everything(&state).await?;
    shikimori_state(state).await
}

#[tauri::command]
pub async fn shikimori_copy_library(state: State<'_, AppState>) -> Result<ShikimoriState> {
    if shikimori::session(&state).await.is_none() {
        return err("Log in to Shikimori first.");
    }
    state.store.shikimori_reset().await?;
    shikimori::push_everything(&state).await?;
    shikimori_state(state).await
}
