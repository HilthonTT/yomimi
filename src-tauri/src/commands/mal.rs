use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use yomimi_core::MalState;

use crate::AppState;
use crate::error::{Result, err};
use crate::mal::{self, PendingLogin};
use crate::sync::Service;

#[tauri::command]
pub async fn mal_state(state: State<'_, AppState>) -> Result<MalState> {
    let logged_in = mal::tokens(&state).await.is_some();
    if logged_in && state.mal_user.read().await.is_none() {
        let _ = mal::refresh_user(&state).await;
    }
    let user = state.mal_user.read().await.clone();
    Ok(MalState {
        name: user
            .as_ref()
            .map(|u| u.name.clone())
            .or_else(|| logged_in.then(String::new)),
        picture: user.and_then(|u| u.picture),
        client_id_set: !state.settings().await.mal_client_id.trim().is_empty(),
        pending: if logged_in {
            state.store.mal_pending_count().await?
        } else {
            0
        },
        sync: state.sync.status(Service::MyAnimeList),
    })
}

async fn start(state: &AppState) -> Result<String> {
    state.check_online().await?;
    let id = state.settings().await.mal_client_id;
    if id.trim().is_empty() {
        return err("Set your MyAnimeList client ID in Settings first.");
    }
    let pending = PendingLogin::new();
    let url = yomimi_mal::authorize_url(id.trim(), &pending.verifier, &pending.state);
    *state.mal_login.lock().unwrap() = Some(pending);
    Ok(url)
}

#[tauri::command]
pub async fn mal_login(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    let url = start(&state).await?;
    app.opener().open_url(url, None::<&str>)?;
    Ok(())
}

#[tauri::command]
pub async fn mal_login_url(state: State<'_, AppState>) -> Result<String> {
    start(&state).await
}

pub async fn handle_redirect(app: &AppHandle, url: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let user = mal::finish_login(&state, url).await?;
    let _ = app.emit("auth-changed", ());
    let _ = app.emit(
        "toast",
        format!("Connected to MyAnimeList as {}", user.name),
    );
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn mal_finish_login(app: AppHandle, input: String) -> Result<()> {
    handle_redirect(&app, &input).await?;
    Ok(())
}

#[tauri::command]
pub async fn mal_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    mal::clear(&state).await;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn mal_sync_now(state: State<'_, AppState>) -> Result<MalState> {
    if mal::tokens(&state).await.is_none() {
        return err("Log in to MyAnimeList first.");
    }
    mal::push(&state).await?;
    mal_state(state).await
}

#[tauri::command]
pub async fn mal_copy_library(state: State<'_, AppState>) -> Result<MalState> {
    if mal::tokens(&state).await.is_none() {
        return err("Log in to MyAnimeList first.");
    }
    state.store.mal_reset().await?;
    mal::push(&state).await?;
    mal_state(state).await
}

#[tauri::command]
pub async fn mal_import(app: AppHandle, state: State<'_, AppState>) -> Result<usize> {
    let n = mal::import(&state).await?;
    let _ = app.emit("library-changed", ());
    Ok(n)
}
