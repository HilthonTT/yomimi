//! Background list sync: every few minutes, changes go out to each connected service and the
//! AniList lists come in.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::{MediaKind, SyncStatus, Viewer};

use crate::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    AniList,
    MyAnimeList,
    Kitsu,
    Simkl,
    MangaUpdates,
    Shikimori,
}

impl Service {
    const ALL: [Service; 6] = [
        Service::AniList,
        Service::MyAnimeList,
        Service::Kitsu,
        Service::Simkl,
        Service::MangaUpdates,
        Service::Shikimori,
    ];

    fn name(self) -> &'static str {
        match self {
            Service::AniList => "AniList",
            Service::MyAnimeList => "MyAnimeList",
            Service::Kitsu => "Kitsu",
            Service::Simkl => "Simkl",
            Service::MangaUpdates => "MangaUpdates",
            Service::Shikimori => "Shikimori",
        }
    }
}

/// One failed sync is usually a short network problem, so people are told about the second in a row.
const FAILURES_BEFORE_NOTICE: u32 = 2;

#[derive(Default)]
struct Health {
    status: SyncStatus,
    failures: u32,
    noticed: bool,
}

#[derive(Default)]
pub struct SyncHealth(Mutex<HashMap<Service, Health>>);

impl SyncHealth {
    pub fn status(&self, service: Service) -> SyncStatus {
        self.0
            .lock()
            .unwrap()
            .get(&service)
            .map(|h| h.status.clone())
            .unwrap_or_default()
    }

    /// Remembers how a sync went and passes the count on. `Ok(None)` means nothing was tried,
    /// because the person is logged out or offline mode is on.
    pub fn record(
        &self,
        service: Service,
        result: anyhow::Result<Option<usize>>,
    ) -> anyhow::Result<usize> {
        let mut all = self.0.lock().unwrap();
        match &result {
            Ok(None) => {}
            Ok(Some(_)) => {
                all.insert(
                    service,
                    Health {
                        status: SyncStatus {
                            last_ok: Some(yomimi_store::now()),
                            error: None,
                        },
                        ..Default::default()
                    },
                );
            }
            Err(e) => {
                let h = all.entry(service).or_default();
                h.status.error = Some(crate::error::describe(e));
                h.failures += 1;
            }
        }
        result.map(Option::unwrap_or_default)
    }

    pub fn forget(&self, service: Service) {
        self.0.lock().unwrap().remove(&service);
    }

    /// The error to tell the person about, once per run of failures.
    fn notice(&self, service: Service) -> Option<String> {
        let mut all = self.0.lock().unwrap();
        let h = all.get_mut(&service)?;
        if h.noticed || h.failures < FAILURES_BEFORE_NOTICE {
            return None;
        }
        h.noticed = true;
        h.status.error.clone()
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        loop {
            match round(&state).await {
                Ok(0) => {}
                Ok(_) => {
                    let _ = app.emit("library-changed", ());
                }
                Err(e) => {
                    tracing::warn!("AniList sync failed: {e:#}");
                    // Part of it may have worked.
                    let _ = app.emit("library-changed", ());
                }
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
            if let Err(e) = crate::mangaupdates::push(&state).await {
                tracing::warn!("MangaUpdates push failed: {e:#}");
            }
            if let Err(e) = crate::shikimori::push(&state).await {
                tracing::warn!("Shikimori push failed: {e:#}");
            }
            for service in Service::ALL {
                if let Some(error) = state.sync.notice(service) {
                    let _ = app.emit(
                        "toast",
                        format!("Syncing with {} isn't working. {error}", service.name()),
                    );
                }
            }
            let _ = app.emit("sync-changed", ());
            enforce_seeding(&state).await;
            // Wake every 30 s for the seeding check, sync on the configured interval.
            let minutes = state.settings().await.sync_interval_min.max(1);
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
    let (anilist, mal, kitsu, simkl, mangaupdates, shikimori) = tokio::join!(
        push(state),
        crate::mal::push(state),
        crate::kitsu::push(state),
        crate::simkl::push(state),
        crate::mangaupdates::push(state),
        crate::shikimori::push(state),
    );
    for (service, result) in
        Service::ALL
            .into_iter()
            .zip([anilist, mal, kitsu, simkl, mangaupdates, shikimori])
    {
        if let Err(e) = result {
            tracing::warn!("{} push on exit failed: {e:#}", service.name());
        }
    }
}

async fn enforce_seeding(state: &AppState) {
    let settings = state.settings().await;
    match (
        settings.seeding_enabled,
        settings.seed_ratio_limit.filter(|r| *r > 0.0),
    ) {
        (false, _) => state.hub.torrents.pause_finished(None).await,
        (true, Some(ratio)) => state.hub.torrents.pause_finished(Some(ratio)).await,
        (true, None) => {}
    }
}

pub async fn refresh_viewer(state: &AppState) -> anyhow::Result<()> {
    let Some(token) = state.token().await else {
        return Ok(());
    };
    let viewer = state.anilist.viewer(&token).await?;
    *state.viewer.write().await = Some(viewer);
    Ok(())
}

async fn viewer(state: &AppState) -> anyhow::Result<Viewer> {
    if state.viewer.read().await.is_none() {
        refresh_viewer(state).await?;
    }
    state.viewer.read().await.clone().ok_or_else(|| {
        anyhow::anyhow!("You're not logged in to AniList. Log in again in Settings → Account.")
    })
}

/// Sends local changes, then updates the library from AniList. Returns how many titles changed
/// on either side.
pub async fn round(state: &AppState) -> anyhow::Result<usize> {
    let _guard = state.anilist_lock.lock().await;
    let sent = send(state).await;
    // Changes that couldn't be sent stay unsynced, and fetching leaves those alone.
    let fetched = fetch(state).await;
    let changed = sent.and_then(|s| Ok(s.zip(fetched?).map(|(s, f)| s + f)));
    state.sync.record(Service::AniList, changed)
}

/// Sends local changes only. Returns how many titles were sent or compared.
pub async fn push(state: &AppState) -> anyhow::Result<usize> {
    let _guard = state.anilist_lock.lock().await;
    let sent = send(state).await;
    state.sync.record(Service::AniList, sent)
}

async fn send(state: &AppState) -> anyhow::Result<Option<usize>> {
    let Some(token) = state.token().await else {
        return Ok(None);
    };
    if state.settings().await.offline_mode {
        return Ok(None);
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
    // These could overwrite newer progress, so they aren't sent before they're compared.
    let uncompared = state.store.uncompared(user).await?;
    if !uncompared.is_empty() {
        match state.anilist.entries(user, &uncompared, &token).await {
            Ok(found) => {
                state.store.merge_remote(&uncompared, &found, user).await?;
                n += uncompared.len();
            }
            Err(err) => {
                tracing::warn!(
                    "reading {} titles from AniList failed: {err:#}",
                    uncompared.len()
                );
                first_error.get_or_insert(err);
            }
        }
    }
    for e in state.store.unsynced(user).await? {
        match state
            .anilist
            .save_entry(e.media.id, e.status, e.progress, e.score, &token)
            .await
        {
            Ok(()) => {
                state
                    .store
                    .mark_synced(e.media.id, e.updated_at, user)
                    .await?;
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
        None => Ok(Some(n)),
    }
}

async fn fetch(state: &AppState) -> anyhow::Result<Option<usize>> {
    let Some(token) = state.token().await else {
        return Ok(None);
    };
    if state.settings().await.offline_mode {
        return Ok(None);
    }
    let user = viewer(state).await?.id;
    let mut n = 0;
    for kind in [MediaKind::Anime, MediaKind::Manga] {
        let list = state.anilist.user_list(user, kind, &token).await?;
        n += state.store.import_remote(&list, user).await?;
        let missing = state.store.missing_remote(kind, &list, user).await?;
        if !missing.is_empty() {
            let kept = state.anilist.on_list(user, &missing, &token).await?;
            let gone: Vec<i64> = missing
                .into_iter()
                .filter(|id| !kept.contains(id))
                .collect();
            n += state.store.prune_remote(&gone, user).await?;
        }
    }
    Ok(Some(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fail() -> anyhow::Result<Option<usize>> {
        Err(anyhow::anyhow!("no network"))
    }

    #[test]
    fn repeated_failures_are_reported_once_until_it_works_again() {
        let h = SyncHealth::default();
        assert!(h.record(Service::Kitsu, fail()).is_err());
        assert_eq!(
            h.status(Service::Kitsu).error.as_deref(),
            Some("no network")
        );
        assert_eq!(h.notice(Service::Kitsu), None);
        let _ = h.record(Service::Kitsu, fail());
        assert_eq!(h.notice(Service::Kitsu).as_deref(), Some("no network"));
        let _ = h.record(Service::Kitsu, fail());
        assert_eq!(h.notice(Service::Kitsu), None);

        assert_eq!(h.record(Service::Kitsu, Ok(Some(3))).unwrap(), 3);
        let s = h.status(Service::Kitsu);
        assert!(s.last_ok.is_some() && s.error.is_none());
        let _ = h.record(Service::Kitsu, fail());
        assert_eq!(h.notice(Service::Kitsu), None);
        assert!(
            h.status(Service::Kitsu).last_ok.is_some(),
            "the last good sync stays visible"
        );
    }

    #[test]
    fn skipped_syncs_dont_count() {
        let h = SyncHealth::default();
        assert_eq!(h.record(Service::Simkl, Ok(None)).unwrap(), 0);
        assert_eq!(h.status(Service::Simkl), SyncStatus::default());
        assert_eq!(h.status(Service::AniList), SyncStatus::default());
    }
}
