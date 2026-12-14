//! Background AniList sync: push local changes every few minutes, pull on login.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::MediaKind;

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

/// Pushes unsynced rows. Returns how many were sent.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let Some(token) = state.token().await else { return Ok(0) };
    if state.settings().await.offline_mode {
        return Ok(0);
    }
    let mut n = 0;
    let mut first_error = None;
    for e in state.store.unsynced().await? {
        match state.anilist.save_entry(e.media.id, e.status, e.progress, e.score, &token).await {
            Ok(()) => {
                state.store.mark_synced(e.media.id, e.updated_at).await?;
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

pub async fn pull(state: &AppState) -> anyhow::Result<usize> {
    let Some(token) = state.token().await else { return Ok(0) };
    let viewer = match state.viewer.read().await.clone() {
        Some(v) => v,
        None => {
            refresh_viewer(state).await?;
            state.viewer.read().await.clone().ok_or_else(|| anyhow::anyhow!("You're not logged in to AniList. Log in again in Settings → Account."))?
        }
    };
    let mut n = 0;
    for kind in [MediaKind::Anime, MediaKind::Manga] {
        let list = state.anilist.user_list(viewer.id, kind, &token).await?;
        n += state.store.import_remote(&list).await?;
    }
    Ok(n)
}
