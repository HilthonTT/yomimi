use tauri::{AppHandle, Emitter, State};
use yomimi_core::SimklState;

use crate::AppState;
use crate::error::{Result, err};
use crate::simkl;
use crate::sync::Service;

#[tauri::command]
pub async fn simkl_state(state: State<'_, AppState>) -> Result<SimklState> {
    let session = simkl::session(&state).await;
    Ok(SimklState {
        pending: if session.is_some() {
            state.store.simkl_pending_count().await?
        } else {
            0
        },
        name: session.as_ref().map(|s| s.user.name.clone()),
        avatar: session.and_then(|s| s.user.avatar),
        client_id_set: !state.settings().await.simkl_client_id.trim().is_empty(),
        sync: state.sync.status(Service::Simkl),
        login: simkl::pending_login(&state),
    })
}

/// Starts a device login. The person enters the returned code on Simkl's site.
#[tauri::command]
pub async fn simkl_login(app: AppHandle, state: State<'_, AppState>) -> Result<SimklState> {
    simkl::start_login(&app).await?;
    simkl_state(state).await
}

#[tauri::command]
pub async fn simkl_cancel_login(state: State<'_, AppState>) -> Result<SimklState> {
    simkl::cancel_login(&state);
    simkl_state(state).await
}

#[tauri::command]
pub async fn simkl_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    simkl::clear(&state).await;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn simkl_sync_now(state: State<'_, AppState>) -> Result<SimklState> {
    if simkl::session(&state).await.is_none() {
        return err("Log in to Simkl first.");
    }
    simkl::push(&state).await?;
    simkl_state(state).await
}

#[tauri::command]
pub async fn simkl_copy_library(state: State<'_, AppState>) -> Result<SimklState> {
    if simkl::session(&state).await.is_none() {
        return err("Log in to Simkl first.");
    }
    state.store.simkl_reset().await?;
    simkl::push(&state).await?;
    simkl_state(state).await
}
