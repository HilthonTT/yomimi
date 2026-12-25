use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use yomimi_core::AuthState;

use crate::error::{Result, err};
use crate::{AppState, sync, token};

const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);

#[tauri::command]
pub async fn auth_state(state: State<'_, AppState>) -> Result<AuthState> {
    if state.viewer.read().await.is_none()
        && state.token().await.is_some()
        && state.check_online().await.is_ok()
    {
        let _ = sync::refresh_viewer(&state).await;
    }
    Ok(AuthState {
        viewer: state.viewer.read().await.clone(),
        client_id_set: !state.settings().await.anilist_client_id.trim().is_empty(),
        pending_sync: state.store.unsynced_count().await?
            + state.store.pending_delete_count().await?,
        sync: state.sync.status(sync::Service::AniList),
    })
}

/// Opens AniList's authorize page; the token comes back via `yomimi://auth#access_token=…`.
#[tauri::command]
pub async fn anilist_login(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    state.check_online().await?;
    let id = state.settings().await.anilist_client_id;
    if id.trim().is_empty() {
        return err("Set your AniList client ID in Settings first.");
    }
    *state.login_started.lock().unwrap() = Some(Instant::now());
    app.opener()
        .open_url(yomimi_anilist::authorize_url(id.trim()), None::<&str>)?;
    Ok(())
}

#[tauri::command]
pub async fn anilist_pin_url(state: State<'_, AppState>) -> Result<String> {
    state.check_online().await?;
    if state.settings().await.anilist_client_id.trim().is_empty() {
        return err("Set your AniList client ID in Settings first.");
    }
    *state.login_started.lock().unwrap() = Some(Instant::now());
    Ok(yomimi_anilist::authorize_url(
        state.settings().await.anilist_client_id.trim(),
    ))
}

fn login_expected(started: Option<Instant>) -> bool {
    started.is_some_and(|t| t.elapsed() < LOGIN_WINDOW)
}

pub async fn handle_redirect(app: &AppHandle, url: &str) -> anyhow::Result<()> {
    let Some(t) = yomimi_anilist::token_from_redirect(url) else {
        anyhow::bail!(
            "AniList didn't send a login back. If you pressed Deny, click \"Log in with AniList\" again and choose Authorize."
        );
    };
    let started = *app.state::<AppState>().login_started.lock().unwrap();
    if !login_expected(started) {
        anyhow::bail!(
            "This AniList login link is too old or wasn't started from yomimi. Click \"Log in with AniList\" in Settings and try again."
        );
    }
    set_token(app, &t).await?;
    *app.state::<AppState>().login_started.lock().unwrap() = None;
    Ok(())
}

async fn set_token(app: &AppHandle, t: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    state.check_online().await?;
    let viewer = state.anilist.viewer(t).await?;
    state.store.compare_again().await?;
    token::save(&state.paths.data, t).await?;
    *state.token.write().await = Some(t.to_string());
    *state.viewer.write().await = Some(viewer.clone());
    let _ = app.emit("auth-changed", ());
    let _ = app.emit("toast", format!("Logged in as {}", viewer.name));
    if let Err(e) = sync::round(&state).await {
        tracing::warn!("first AniList sync failed: {e:#}");
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// PIN flow: the user pastes the token AniList showed them.
#[tauri::command(rename_all = "snake_case")]
pub async fn anilist_set_token(app: AppHandle, token: String) -> Result<()> {
    let t = token.trim();
    let t = yomimi_anilist::token_from_redirect(t).unwrap_or_else(|| t.to_string());
    // AniList access tokens are JWTs; anything else is usually the client secret pasted by mistake.
    if t.split('.').count() != 3 {
        return err(
            "That isn't an AniList access token. yomimi doesn't use the client secret: click \"Log in with AniList\", \
             approve, then paste the whole yomimi://auth#access_token=… address (or just the long token) here.",
        );
    }
    set_token(&app, &t).await?;
    Ok(())
}

#[tauri::command]
pub async fn anilist_logout(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    state.store.forget_unknown_deletes().await?;
    state.sync.forget(sync::Service::AniList);
    token::clear(&state.paths.data).await;
    *state.token.write().await = None;
    *state.viewer.write().await = None;
    let _ = app.emit("auth-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn sync_now(app: AppHandle, state: State<'_, AppState>) -> Result<AuthState> {
    if state.token().await.is_none() {
        return err("Log in to AniList first.");
    }
    sync::round(&state).await?;
    let _ = app.emit("library-changed", ());
    auth_state(state).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_redirects_after_a_login_started() {
        assert!(!login_expected(None));
        assert!(login_expected(Some(Instant::now())));
        if let Some(old) = Instant::now().checked_sub(LOGIN_WINDOW + Duration::from_secs(1)) {
            assert!(!login_expected(Some(old)));
        }
    }
}
