use tauri::{AppHandle, Emitter, State};
use yomimi_core::KitsuState;

use crate::AppState;
use crate::error::{Result, err};
use crate::kitsu;
use crate::sync::Service;

#[tauri::command]
pub async fn kitsu_state(state: State<'_, AppState>) -> Result<KitsuState> {
    let Some(s) = kitsu::session(&state).await else {
        return Ok(KitsuState::default());
    };
    Ok(KitsuState {
        name: Some(s.user.name),
        avatar: s.user.avatar,
        pending: state.store.kitsu_pending_count().await?,
        sync: state.sync.status(Service::Kitsu),
    })
}

#[tauri::command]
pub async fn kitsu_login(
    app: AppHandle,
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<KitsuState> {
    if email.trim().is_empty() || password.is_empty() {
        return err("Enter your Kitsu email and password.");
    }
    kitsu::login(&state, &email, &password).await?;
    let _ = app.emit("auth-changed", ());
    kitsu_state(state).await
}

#[tauri::command]
pub async fn kitsu_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    kitsu::clear(&state).await;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn kitsu_sync_now(state: State<'_, AppState>) -> Result<KitsuState> {
    if kitsu::session(&state).await.is_none() {
        return err("Log in to Kitsu first.");
    }
    kitsu::push(&state).await?;
    kitsu_state(state).await
}

#[tauri::command]
pub async fn kitsu_copy_library(state: State<'_, AppState>) -> Result<KitsuState> {
    if kitsu::session(&state).await.is_none() {
        return err("Log in to Kitsu first.");
    }
    state.store.kitsu_reset().await?;
    kitsu::push(&state).await?;
    kitsu_state(state).await
}
