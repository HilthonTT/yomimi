//! Background AniList sync: push local changes every few minutes, pull on login.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::{MediaKind, Viewer};

use crate::AppState;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.token().await.is_some() {
            if let Err(e) = refresh_viewer(&state).await {
                tracing::warn!("AniList viewer refresh failed: {e:#}");
            }
            if let Err(e) = pull(&state).await {
                tracing::warn!("AniList pull failed: {e:#}");
            }
            let _ = app.emit("library-changed", ());
        }
        loop {
            let minutes = state.settings().await.sync_interval_min.max(1);
            if let Err(e) = push(&state).await {
                tracing::warn!("AniList push failed: {e:#}");
            }
            if let Err(e) = crate::mal::push(&state).await {
                tracing::warn!("MyAnimeList push failed: {e:#}");
            }
            if let Err(e) = crate::kitsu::push(&state).await {
                tracing::warn!("Kitsu push failed: {e:#}");
            }
            if let Err(e) = crate::simkl::push(&state).await {
                tracing::warn!("Simkl push failed: {e:#}");
            }
            enforce_seeding(&state).await;
            // Wake every 30 s for the seeding check, push on the configured interval.
            for _ in 0..(minutes * 2) {
                tokio::time::sleep(Duration::from_secs(30)).await;
                enforce_seeding(&state).await;
            }
        }
    });
}

/// The last chance to send changes before the app closes. The services run side by side, so a
/// slow one doesn't use up the others' time.
pub async fn push_all(state: &AppState) {
    let (anilist, mal, kitsu, simkl) =
        tokio::join!(push(state), crate::mal::push(state), crate::kitsu::push(state), crate::simkl::push(state));
    for (service, result) in [("AniList", anilist), ("MyAnimeList", mal), ("Kitsu", kitsu), ("Simkl", simkl)] {
        if let Err(e) = result {
            tracing::warn!("{service} push on exit failed: {e:#}");
        }
    }
}

async fn enforce_seeding(state: &AppState) {
    let settings = state.settings().await;
    match (settings.seeding_enabled, settings.seed_ratio_limit.filter(|r| *r > 0.0)) {
        (false, _) => state.hub.torrents.pause_finished(None).await,
        (true, Some(ratio)) => state.hub.torrents.pause_finished(Some(ratio)).await,
        (true, None) => {}
    }
}

pub async fn refresh_viewer(state: &AppState) -> anyhow::Result<()> {
    let Some(token) = state.token().await else { return Ok(()) };
    let viewer = state.anilist.viewer(&token).await?;
    *state.viewer.write().await = Some(viewer);
    Ok(())
}

async fn viewer(state: &AppState) -> anyhow::Result<Viewer> {
    if state.viewer.read().await.is_none() {
        refresh_viewer(state).await?;
    }
    state
        .viewer
        .read()
        .await
        .clone()
        .ok_or_else(|| anyhow::anyhow!("You're not logged in to AniList. Log in again in Settings → Account."))
}

/// Sends removals and unsynced rows. Returns how many titles were sent.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let _guard = state.anilist_lock.lock().await;
    let Some(token) = state.token().await else { return Ok(0) };
    if state.settings().await.offline_mode {
        return Ok(0);
    }
    let user = viewer(state).await?.id;
    let mut n = 0;
    let mut first_error = None;
    for id in state.store.pending_deletes(user).await? {
        // Added again since the list was read.
        if !state.store.is_pending_delete(id).await? {
            continue;
        }
        match state.anilist.delete_entry(id, &token).await {
            Ok(()) => {
                state.store.finish_delete(id).await?;
                n += 1;
            }
            Err(err) => {
                tracing::warn!("deleting {id} from AniList failed: {err:#}");
                first_error.get_or_insert(err);
            }
        }
    }
    for e in state.store.unsynced().await? {
        match state.anilist.save_entry(e.media.id, e.status, e.progress, e.score, &token).await {
            Ok(()) => {
                state.store.mark_synced(e.media.id, e.updated_at, user).await?;
                n += 1;
            }
            Err(err) => {
                tracing::warn!("AniList push of {} failed: {err:#}", e.media.id);
                first_error.get_or_insert(err);
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(n),
    }
}

/// Updates the library from AniList, removing titles deleted there. Returns how many rows changed.
pub async fn pull(state: &AppState) -> anyhow::Result<usize> {
    let _guard = state.anilist_lock.lock().await;
    let Some(token) = state.token().await else { return Ok(0) };
    if state.settings().await.offline_mode {
        return Ok(0);
    }
    let user = viewer(state).await?.id;
    let mut n = 0;
    for kind in [MediaKind::Anime, MediaKind::Manga] {
        let list = state.anilist.user_list(user, kind, &token).await?;
        n += state.store.import_remote(&list, user).await?;
        let missing = state.store.missing_remote(kind, &list, user).await?;
        if !missing.is_empty() {
            let kept = state.anilist.on_list(user, &missing, &token).await?;
            let gone: Vec<i64> = missing.into_iter().filter(|id| !kept.contains(id)).collect();
            n += state.store.prune_remote(&gone, user).await?;
        }
    }
    Ok(n)
}
