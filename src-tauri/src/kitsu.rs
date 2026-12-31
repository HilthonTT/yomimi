use anyhow::Context;
use serde::{Deserialize, Serialize};
use yomimi_kitsu::{KitsuUser, Tokens};
use yomimi_store::ListService;

use crate::sync::Service;
use crate::{AppState, token};

const SECRET: &str = "kitsu-token";

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub tokens: Tokens,
    pub user: KitsuUser,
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
    let _guard = state.kitsu_lock.lock().await;
    state.sync.forget(Service::Kitsu);
    token::clear_secret(&state.paths.data, SECRET).await;
}

async fn fresh(state: &AppState) -> anyhow::Result<Option<Session>> {
    let Some(mut s) = session(state).await else {
        return Ok(None);
    };
    if s.tokens.expiring(yomimi_kitsu::now()) && !s.tokens.refresh.is_empty() {
        s.tokens = state
            .kitsu
            .refresh(&s.tokens.refresh)
            .await
            .context("Couldn't renew your Kitsu login")?;
        save(state, &s).await?;
    }
    Ok(Some(s))
}

pub async fn login(state: &AppState, email: &str, password: &str) -> anyhow::Result<KitsuUser> {
    state.check_online().await?;
    let tokens = state.kitsu.login(email, password).await?;
    let user = state.kitsu.me(&tokens.access).await?;
    state
        .store
        .account_connected(ListService::Kitsu, &user.id)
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

pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state).await;
    state.sync.record(Service::Kitsu, sent)
}

async fn send(state: &AppState) -> anyhow::Result<Option<usize>> {
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let _guard = state.kitsu_lock.lock().await;
    let Some(s) = fresh(state).await? else {
        return Ok(None);
    };
    let pending = state.store.kitsu_pending().await?;
    if pending.is_empty() {
        return Ok(Some(0));
    }
    let ids: Vec<i64> = pending.iter().map(|e| e.media.id).collect();
    let scores = state.store.kitsu_sent_scores(&ids).await?;
    let mut known = state.store.kitsu_ids(&ids).await?;
    let mal = crate::mal::mal_ids(state, &ids).await.unwrap_or_default();
    let mut n = 0;
    let mut first_error = None;
    for e in pending {
        // Kitsu may have added the title since it was last looked up.
        let kitsu_id = match known.remove(&e.media.id).flatten() {
            Some(id) => Some(id),
            None => match state
                .kitsu
                .kitsu_id(
                    e.media.kind,
                    e.media.id,
                    mal.get(&e.media.id).copied().flatten(),
                )
                .await
            {
                Ok(id) => {
                    state.store.set_kitsu_id(e.media.id, id.as_deref()).await?;
                    id
                }
                Err(err) => {
                    first_error.get_or_insert(err);
                    continue;
                }
            },
        };
        let Some(kitsu_id) = kitsu_id else {
            state.store.kitsu_mark_pushed(&e).await?;
            continue;
        };
        match state
            .kitsu
            .update(
                &s.tokens.access,
                &s.user.id,
                &kitsu_id,
                &e,
                scores.get(&e.media.id).copied().flatten(),
            )
            .await
        {
            Ok(()) => {
                state.store.kitsu_mark_pushed(&e).await?;
                n += 1;
            }
            Err(err) => {
                tracing::warn!("Kitsu push of {} failed: {err:#}", e.media.id);
                first_error.get_or_insert(err);
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(Some(n)),
    }
}
