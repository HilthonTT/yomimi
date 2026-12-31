use std::collections::HashMap;
use std::time::{Duration, Instant};

use anyhow::Context;
use yomimi_core::{LibraryEntry, MediaKind};
use yomimi_mal::Tokens;
use yomimi_store::ListService;

use crate::sync::Service;
use crate::{AppState, token};

const SECRET: &str = "mal-token";
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);

pub struct PendingLogin {
    pub verifier: String,
    pub state: String,
    pub started: Instant,
}

impl PendingLogin {
    pub fn new() -> Self {
        let verifier = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        Self {
            verifier,
            state: uuid::Uuid::new_v4().simple().to_string(),
            started: Instant::now(),
        }
    }

    pub fn fresh(&self) -> bool {
        self.started.elapsed() < LOGIN_WINDOW
    }
}

pub async fn tokens(state: &AppState) -> Option<Tokens> {
    let raw = token::load_secret(&state.paths.data, SECRET).await?;
    serde_json::from_str(&raw).ok()
}

pub async fn save(state: &AppState, t: &Tokens) -> anyhow::Result<()> {
    token::save_secret(&state.paths.data, SECRET, &serde_json::to_string(t)?).await
}

pub async fn clear(state: &AppState) {
    // Waits for a sync that may be saving a renewed login.
    let _guard = state.mal_lock.lock().await;
    state.sync.forget(Service::MyAnimeList);
    token::clear_secret(&state.paths.data, SECRET).await;
    *state.mal_user.write().await = None;
}

pub async fn access(state: &AppState) -> anyhow::Result<Option<String>> {
    let Some(t) = tokens(state).await else {
        return Ok(None);
    };
    if !t.expiring(yomimi_mal::now()) || t.refresh.is_empty() {
        return Ok(Some(t.access));
    }
    let id = state.settings().await.mal_client_id;
    let fresh = state
        .mal
        .refresh(id.trim(), &t.refresh)
        .await
        .context("Couldn't renew your MyAnimeList login")?;
    save(state, &fresh).await?;
    Ok(Some(fresh.access))
}

pub async fn refresh_user(state: &AppState) -> anyhow::Result<()> {
    state.check_online().await?;
    let _guard = state.mal_lock.lock().await;
    let Some(a) = access(state).await? else {
        return Ok(());
    };
    let user = state.mal.me(&a).await?;
    *state.mal_user.write().await = Some(user);
    Ok(())
}

pub async fn finish_login(state: &AppState, input: &str) -> anyhow::Result<yomimi_mal::MalUser> {
    state.check_online().await?;
    let (code, returned_state) = yomimi_mal::code_from_redirect(input).context(
        "That isn't a MyAnimeList login code. Paste the whole yomimi://mal?code=… address MyAnimeList sent you to.",
    )?;
    let pending = {
        let mut slot = state.mal_login.lock().unwrap();
        if let (Some(p), Some(s)) = (slot.as_ref(), returned_state.as_deref())
            && p.fresh()
            && s != p.state
        {
            anyhow::bail!(
                "This login link belongs to a different login attempt. Use the newest link MyAnimeList sent you, or start again with \"Log in with MyAnimeList\"."
            );
        }
        slot.take()
    };
    let Some(pending) = pending.filter(PendingLogin::fresh) else {
        anyhow::bail!("This login link has expired. Start again with \"Log in with MyAnimeList\".");
    };
    let id = state.settings().await.mal_client_id;
    let tokens = state
        .mal
        .exchange(id.trim(), &code, &pending.verifier)
        .await?;
    let user = state.mal.me(&tokens.access).await?;
    state
        .store
        .account_connected(ListService::MyAnimeList, &user.name)
        .await?;
    save(state, &tokens).await?;
    *state.mal_user.write().await = Some(user.clone());
    Ok(user)
}

pub(crate) async fn mal_ids(
    state: &AppState,
    ids: &[i64],
) -> anyhow::Result<HashMap<i64, Option<i64>>> {
    let mut known = state.store.mal_ids(ids).await?;
    // AniList often learns a new title's MyAnimeList id later, so a missing one is looked up again.
    let missing: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| known.get(id).copied().flatten().is_none())
        .collect();
    if !missing.is_empty() {
        let found: HashMap<i64, Option<i64>> = match state.anilist.mal_ids(&missing).await {
            Ok(found) => found.into_iter().collect(),
            Err(e) if missing.iter().any(|id| !known.contains_key(id)) => return Err(e),
            Err(e) => {
                tracing::warn!("couldn't look up MyAnimeList ids again: {e:#}");
                return Ok(known);
            }
        };
        let pairs: Vec<(i64, Option<i64>)> = missing
            .iter()
            .map(|id| (*id, found.get(id).copied().flatten()))
            .collect();
        state.store.set_mal_ids(&pairs).await?;
        known.extend(pairs);
    }
    Ok(known)
}

pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state).await;
    state.sync.record(Service::MyAnimeList, sent)
}

async fn send(state: &AppState) -> anyhow::Result<Option<usize>> {
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let _guard = state.mal_lock.lock().await;
    let Some(access) = access(state).await? else {
        return Ok(None);
    };
    let pending = state.store.mal_pending().await?;
    if pending.is_empty() {
        return Ok(Some(0));
    }
    let ids: Vec<i64> = pending.iter().map(|e| e.media.id).collect();
    let map = mal_ids(state, &ids).await?;
    let scores = state.store.mal_sent_scores(&ids).await?;
    let mut n = 0;
    let mut first_error = None;
    for e in pending {
        let Some(mal_id) = map.get(&e.media.id).copied().flatten() else {
            state.store.mal_mark_pushed(&e).await?;
            continue;
        };
        let score = yomimi_mal::score_to_send(e.score, scores.get(&e.media.id).copied().flatten());
        match state
            .mal
            .update(&access, e.media.kind, mal_id, e.status, e.progress, score)
            .await
        {
            Ok(()) => {
                state.store.mal_mark_pushed(&e).await?;
                n += 1;
            }
            Err(err) => {
                tracing::warn!("MyAnimeList push of {} failed: {err:#}", e.media.id);
                first_error.get_or_insert(err);
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(Some(n)),
    }
}

pub async fn import(state: &AppState) -> anyhow::Result<usize> {
    state.check_online().await?;
    let _guard = state.mal_lock.lock().await;
    let access = access(state)
        .await?
        .context("Log in to MyAnimeList first.")?;
    let mut n = 0;
    for kind in [MediaKind::Anime, MediaKind::Manga] {
        let list = state.mal.list(&access, kind).await?;
        let ids: Vec<i64> = list.iter().map(|e| e.mal_id).collect();
        let found: HashMap<i64, yomimi_core::MediaSummary> = state
            .anilist
            .by_mal_ids(kind, &ids)
            .await?
            .into_iter()
            .collect();
        let pairs: Vec<(i64, Option<i64>)> =
            found.iter().map(|(mal, m)| (m.id, Some(*mal))).collect();
        state.store.set_mal_ids(&pairs).await?;
        let entries: Vec<LibraryEntry> = list
            .into_iter()
            .filter_map(|e| {
                let media = found.get(&e.mal_id)?.clone();
                Some(LibraryEntry {
                    media,
                    status: e.status,
                    progress: e.progress,
                    position: None,
                    position_unit: None,
                    score: e.score,
                    synced: false,
                    updated_at: if e.updated_at > 0 {
                        e.updated_at
                    } else {
                        yomimi_mal::now()
                    },
                })
            })
            .collect();
        n += state.store.import_missing(&entries).await?;
    }
    Ok(n)
}
