//! Shikimori login and sync. Changes go out one way, like MyAnimeList and Kitsu.

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use yomimi_shikimori::{App, Change, Outcome, ShikimoriUser, Tokens, authorize_url, score_to_send};

use crate::mal::PendingLogin;
use crate::sync::Service;
use crate::{AppState, token};

const SESSION: &str = "shikimori-token";
const CLIENT_SECRET: &str = "shikimori-client-secret";
/// The most to send in one background sync. Requests are spaced out, and the other services wait.
const BACKGROUND: usize = 50;

#[derive(Serialize, Deserialize)]
pub struct Session {
    tokens: Tokens,
    pub user: ShikimoriUser,
}

pub async fn session(state: &AppState) -> Option<Session> {
    let raw = token::load_secret(&state.paths.data, SESSION).await?;
    serde_json::from_str(&raw).ok()
}

async fn save(state: &AppState, s: &Session) -> anyhow::Result<()> {
    token::save_secret(&state.paths.data, SESSION, &serde_json::to_string(s)?).await
}

pub async fn clear(state: &AppState) {
    // Lets a running sync finish, so it can't save the login again.
    let _guard = state.shikimori_lock.lock().await;
    state.sync.forget(Service::Shikimori);
    token::clear_secret(&state.paths.data, SESSION).await;
}

pub async fn has_client_secret(state: &AppState) -> bool {
    token::load_secret(&state.paths.data, CLIENT_SECRET)
        .await
        .is_some()
}

pub async fn set_client_secret(state: &AppState, secret: &str) -> anyhow::Result<()> {
    match secret.trim() {
        "" => token::clear_secret(&state.paths.data, CLIENT_SECRET).await,
        s => token::save_secret(&state.paths.data, CLIENT_SECRET, s).await?,
    }
    Ok(())
}

async fn client(state: &AppState) -> anyhow::Result<App> {
    let id = state
        .settings()
        .await
        .shikimori_client_id
        .trim()
        .to_string();
    if id.is_empty() {
        bail!("Set your Shikimori client ID in Settings first.");
    }
    Ok(App {
        id,
        secret: token::load_secret(&state.paths.data, CLIENT_SECRET).await,
    })
}

/// Starts a login and returns the page where the person allows it.
pub async fn start_login(state: &AppState) -> anyhow::Result<String> {
    state.check_online().await?;
    let app = client(state).await?;
    let pending = PendingLogin::new();
    let url = authorize_url(&app.id, &pending.verifier, &pending.state);
    *state.shikimori_login.lock().unwrap() = Some(pending);
    Ok(url)
}

pub async fn finish_login(state: &AppState, input: &str) -> anyhow::Result<ShikimoriUser> {
    state.check_online().await?;
    let (code, returned) = yomimi_mal::code_from_redirect(input)
        .context("That isn't a Shikimori login code. Paste the whole yomimi://shikimori?code=… address Shikimori sent you to.")?;
    let pending = {
        let mut slot = state.shikimori_login.lock().unwrap();
        if let (Some(p), Some(r)) = (slot.as_ref(), returned.as_deref())
            && r != p.state
        {
            bail!(
                "This login link belongs to a different login attempt. Start again with \"Log in with Shikimori\"."
            );
        }
        slot.take()
    };
    let Some(pending) = pending.filter(PendingLogin::fresh) else {
        bail!("This login link has expired. Start again with \"Log in with Shikimori\".");
    };
    let app = client(state).await?;
    let tokens = state
        .shikimori
        .exchange(&app, &code, &pending.verifier)
        .await?;
    let user = state.shikimori.me(&tokens.access).await?;
    let _guard = state.shikimori_lock.lock().await;
    state
        .store
        .account_connected(yomimi_store::ListService::Shikimori, &user.id.to_string())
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

/// The login, renewed when it's about to run out. Call with the lock held: a refresh token works once.
async fn fresh(state: &AppState) -> anyhow::Result<Option<Session>> {
    let Some(mut s) = session(state).await else {
        return Ok(None);
    };
    if s.tokens.expiring() && !s.tokens.refresh.is_empty() {
        s.tokens = state
            .shikimori
            .refresh(&client(state).await?, &s.tokens.refresh)
            .await?;
        save(state, &s).await?;
    }
    Ok(Some(s))
}

/// Sends changes in the background, a limited number at a time.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state, BACKGROUND).await;
    state.sync.record(Service::Shikimori, sent)
}

pub async fn push_everything(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state, usize::MAX).await;
    state.sync.record(Service::Shikimori, sent)
}

async fn send(state: &AppState, limit: usize) -> anyhow::Result<Option<usize>> {
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let _guard = state.shikimori_lock.lock().await;
    let Some(s) = fresh(state).await? else {
        return Ok(None);
    };
    let mut pending = state.store.shikimori_pending().await?;
    pending.truncate(limit);
    let ids: Vec<i64> = pending.iter().map(|e| e.media.id).collect();
    let mal = crate::mal::mal_ids(state, &ids).await?;
    let scores = state.store.shikimori_sent_scores(&ids).await?;
    let mut n = 0;
    let mut refused = None;
    for e in pending {
        let id = e.media.id;
        // Titles without a MyAnimeList id aren't on Shikimori.
        let outcome = match mal.get(&id).copied().flatten() {
            None => Outcome::Missing,
            Some(mal_id) => {
                let change = Change {
                    kind: e.media.kind,
                    mal_id,
                    status: e.status,
                    progress: e.progress,
                    score: score_to_send(e.score, scores.get(&id).copied().flatten()),
                };
                state
                    .shikimori
                    .update(&s.tokens.access, s.user.id, &change)
                    .await?
            }
        };
        match outcome {
            Outcome::Sent => {
                state.store.shikimori_mark_pushed(&e).await?;
                n += 1;
            }
            Outcome::Missing => state.store.shikimori_mark_pushed(&e).await?,
            Outcome::Refused(why) => {
                tracing::warn!("Shikimori push of {id} failed: {why}");
                refused.get_or_insert(why);
            }
        }
    }
    match refused {
        Some(why) => Err(anyhow::anyhow!(why)),
        None => Ok(Some(n)),
    }
}
