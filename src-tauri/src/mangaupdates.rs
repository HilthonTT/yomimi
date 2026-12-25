//! MangaUpdates login and sync. Changes to manga go out one way, like Kitsu.

use anyhow::bail;
use serde::{Deserialize, Serialize};
use yomimi_core::LibraryEntry;
use yomimi_mangaupdates::{Change, MuUser, Wanted, parse_link};
use yomimi_store::ListService;

use crate::sync::Service;
use crate::{AppState, token};

const SECRET: &str = "mangaupdates-token";
/// Titles handled together. Each batch is remembered as sent before the next starts.
const BATCH: usize = 25;
/// The most to send in one background sync. Finding titles is slow, and the other services wait.
const BACKGROUND: usize = 50;

#[derive(Serialize, Deserialize)]
pub struct Session {
    token: String,
    pub user: MuUser,
}

pub async fn session(state: &AppState) -> Option<Session> {
    let raw = token::load_secret(&state.paths.data, SECRET).await?;
    serde_json::from_str(&raw).ok()
}

pub async fn login(state: &AppState, username: &str, password: &str) -> anyhow::Result<()> {
    state.check_online().await?;
    let token = state.mangaupdates.login(username, password).await?;
    let user = state.mangaupdates.me(&token).await?;
    state
        .store
        .account_connected(ListService::MangaUpdates, &user.name)
        .await?;
    token::save_secret(
        &state.paths.data,
        SECRET,
        &serde_json::to_string(&Session { token, user })?,
    )
    .await
}

pub async fn logout(state: &AppState) {
    if let Some(s) = session(state).await
        && state.check_online().await.is_ok()
        && let Err(e) = state.mangaupdates.logout(&s.token).await
    {
        tracing::debug!("MangaUpdates logout failed: {e:#}");
    }
    state.sync.forget(Service::MangaUpdates);
    token::clear_secret(&state.paths.data, SECRET).await;
}

/// Matches a manga by hand, from the address of its page.
pub async fn link(state: &AppState, media_id: i64, url: &str) -> anyhow::Result<()> {
    let Some(series) = parse_link(url) else {
        bail!(
            "Paste the address of a series on MangaUpdates, like https://www.mangaupdates.com/series/…."
        );
    };
    state.check_online().await?;
    if state.mangaupdates.series_title(series).await?.is_none() {
        bail!("MangaUpdates has no series at that address.");
    }
    state
        .store
        .set_mangaupdates_id(media_id, Some(series))
        .await?;
    state.store.mangaupdates_resend(media_id).await
}

/// Sends manga changes in the background, a limited number at a time.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state, BACKGROUND).await;
    state.sync.record(Service::MangaUpdates, sent)
}

pub async fn push_everything(state: &AppState) -> anyhow::Result<usize> {
    let sent = send(state, usize::MAX).await;
    state.sync.record(Service::MangaUpdates, sent)
}

async fn wanted(state: &AppState, e: &LibraryEntry) -> anyhow::Result<Wanted> {
    let m = &e.media;
    let mut names: Vec<String> = [&m.title.romaji, &m.title.english, &m.title.native]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    if let Some(d) = state.store.cached_details(m.id).await? {
        names.extend(d.synonyms);
    }
    Ok(Wanted {
        names,
        novel: m.format.as_deref() == Some("NOVEL"),
        year: m.year,
    })
}

async fn send(state: &AppState, limit: usize) -> anyhow::Result<Option<usize>> {
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let _guard = state.mangaupdates_lock.lock().await;
    let Some(s) = session(state).await else {
        return Ok(None);
    };
    let mut pending = state.store.mangaupdates_pending().await?;
    pending.truncate(limit);
    let mut n = 0;
    let mut first_error = None;
    for batch in pending.chunks(BATCH) {
        let ids: Vec<i64> = batch.iter().map(|e| e.media.id).collect();
        let mut known = state.store.mangaupdates_ids(&ids).await?;
        let scores = state.store.mangaupdates_sent_scores(&ids).await?;
        let mut found = vec![];
        for e in batch {
            let series = match known.remove(&e.media.id) {
                Some(id) => id,
                None => {
                    let id = state.mangaupdates.find(&wanted(state, e).await?).await?;
                    state.store.set_mangaupdates_id(e.media.id, id).await?;
                    id
                }
            };
            match series {
                Some(series) => found.push((
                    e,
                    Change {
                        series,
                        status: e.status,
                        chapter: e.progress.max(0.0).floor() as i64,
                        score: e.score,
                        sent_score: scores.get(&e.media.id).copied().flatten(),
                    },
                )),
                // Listed in Settings, to be matched by hand.
                None => state.store.mangaupdates_mark_pushed(e).await?,
            }
        }
        if found.is_empty() {
            continue;
        }
        let (entries, changes): (Vec<&LibraryEntry>, Vec<Change>) = found.into_iter().unzip();
        for (e, result) in entries
            .into_iter()
            .zip(state.mangaupdates.push(&s.token, &changes).await?)
        {
            match result {
                Ok(()) => {
                    state.store.mangaupdates_mark_pushed(e).await?;
                    n += 1;
                }
                Err(err) => {
                    tracing::warn!("MangaUpdates push of {} failed: {err:#}", e.media.id);
                    first_error.get_or_insert(err);
                }
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(Some(n)),
    }
}
