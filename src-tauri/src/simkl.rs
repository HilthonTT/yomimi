//! Simkl login and sync. Changes to anime go out one way, like MyAnimeList and Kitsu.

use std::time::{Duration, Instant};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::SimklLogin;
use yomimi_simkl::{Change, Poll, SimklUser, Tokens};
use yomimi_store::ListService;

use crate::sync::Service;
use crate::{AppState, token};

const SECRET: &str = "simkl-token";

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub tokens: Tokens,
    pub user: SimklUser,
}

/// A device login waiting for approval. Replacing or clearing it stops its polling task.
pub struct PendingLogin {
    pub id: u64,
    pub shown: SimklLogin,
}

pub async fn session(state: &AppState) -> Option<Session> {
    let raw = token::load_secret(&state.paths.data, SECRET).await?;
    serde_json::from_str(&raw).ok()
}

async fn save(state: &AppState, s: &Session) -> anyhow::Result<()> {
    token::save_secret(&state.paths.data, SECRET, &serde_json::to_string(s)?).await
}

pub async fn clear(state: &AppState) {
    // Waits for a sync that may be saving a renewed login.
    let _guard = state.simkl_lock.lock().await;
    state.sync.forget(Service::Simkl);
    token::clear_secret(&state.paths.data, SECRET).await;
}

pub async fn client_id(state: &AppState) -> anyhow::Result<String> {
    let id = state.settings().await.simkl_client_id.trim().to_string();
    anyhow::ensure!(
        !id.is_empty(),
        "Set your Simkl client ID in Settings → Account first."
    );
    Ok(id)
}

async fn fresh(state: &AppState, client: &str) -> anyhow::Result<Option<Session>> {
    let Some(mut s) = session(state).await else {
        return Ok(None);
    };
    if s.tokens.expiring(yomimi_simkl::now()) {
        s.tokens = state
            .simkl
            .refresh(client, &s.tokens.refresh)
            .await
            .context("Couldn't renew your Simkl login")?;
        save(state, &s).await?;
    }
    Ok(Some(s))
}

pub fn pending_login(state: &AppState) -> Option<SimklLogin> {
    state
        .simkl_login
        .lock()
        .unwrap()
        .as_ref()
        .map(|p| p.shown.clone())
}

pub fn cancel_login(state: &AppState) {
    state.simkl_login.lock().unwrap().take();
}

fn still_waiting(state: &AppState, id: u64) -> bool {
    state
        .simkl_login
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|p| p.id == id)
}

/// Asks Simkl for a code and waits in the background for the person to approve it.
pub async fn start_login(app: &AppHandle) -> anyhow::Result<SimklLogin> {
    let state = app.state::<AppState>();
    state.check_online().await?;
    let client = client_id(&state).await?;
    let code = state.simkl.device_code(&client).await?;
    let shown = SimklLogin {
        user_code: code.user_code.clone(),
        url: code
            .verification_uri_complete
            .clone()
            .unwrap_or_else(|| code.verification_uri.clone()),
    };
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *state.simkl_login.lock().unwrap() = Some(PendingLogin {
        id,
        shown: shown.clone(),
    });

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let deadline = Instant::now() + Duration::from_secs(code.expires_in.max(60));
        let mut interval = Duration::from_secs(code.interval.max(5));
        let result = loop {
            tokio::time::sleep(interval).await;
            if !still_waiting(&state, id) {
                return;
            }
            if Instant::now() >= deadline {
                break Err(anyhow::anyhow!(
                    "The Simkl code expired before it was approved. Start the login again."
                ));
            }
            if state.check_online().await.is_err() {
                continue;
            }
            match state.simkl.poll(&client, &code.device_code).await {
                Ok(Poll::Pending) => {}
                Ok(Poll::SlowDown) => interval += Duration::from_secs(5),
                Ok(Poll::Done(tokens)) => break finish_login(&state, &client, tokens).await,
                Err(e) => break Err(e),
            }
        };
        if !still_waiting(&state, id) {
            return;
        }
        cancel_login(&state);
        match result {
            Ok(user) => {
                let _ = app.emit("toast", format!("Connected to Simkl as {}", user.name));
            }
            Err(e) => {
                tracing::warn!("Simkl login failed: {e:#}");
                let _ = app.emit(
                    "toast",
                    format!("Simkl login failed: {}", crate::error::describe(&e)),
                );
            }
        }
        let _ = app.emit("auth-changed", ());
    });
    Ok(shown)
}

async fn finish_login(state: &AppState, client: &str, tokens: Tokens) -> anyhow::Result<SimklUser> {
    let user = state.simkl.me(client, &tokens.access).await?;
    state
        .store
        .account_connected(ListService::Simkl, &user.name)
        .await?;
    save(
        state,
        &Session {
            tokens,
            user: user.clone(),
        },
    )
    .await?;
    Ok(user)
}

/// Sends anime list changes. Returns how many titles were sent.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state).await;
    state.sync.record(Service::Simkl, sent)
}

async fn send(state: &AppState) -> anyhow::Result<Option<usize>> {
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let _guard = state.simkl_lock.lock().await;
    if session(state).await.is_none() {
        return Ok(None);
    }
    let client = client_id(state).await?;
    let Some(s) = fresh(state, &client).await? else {
        return Ok(None);
    };
    let pending = state.store.simkl_pending().await?;
    if pending.is_empty() {
        return Ok(Some(0));
    }
    let ids: Vec<i64> = pending.iter().map(|e| e.media.id).collect();
    let sent = state.store.simkl_sent(&ids).await?;
    let mal = crate::mal::mal_ids(state, &ids).await.unwrap_or_default();
    let changes: Vec<Change> = pending
        .iter()
        .map(|e| {
            let sent = sent.get(&e.media.id).copied().unwrap_or_default();
            Change {
                anilist_id: e.media.id,
                mal_id: mal.get(&e.media.id).copied().flatten(),
                status: e.status,
                progress: e.progress.max(0.0).floor() as i64,
                score: e.score,
                sent_progress: sent.progress,
                sent_watched: sent.watched,
                sent_score: sent.score,
            }
        })
        .collect();
    let missing = state
        .simkl
        .push(&client, &s.tokens.access, &changes)
        .await?;
    if missing > 0 {
        tracing::info!(
            "Simkl didn't recognise {missing} of {} titles",
            changes.len()
        );
    }
    for e in &pending {
        state.store.simkl_mark_pushed(e).await?;
    }
    Ok(Some(pending.len()))
}
