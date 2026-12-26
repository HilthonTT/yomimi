use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
pub use yomimi_core::safe_name;
use yomimi_engine::download::{self, Engine};
pub use yomimi_engine::download::{POST_COMMAND_KEY, chapter_title};
use yomimi_store::DownloadJob;

use crate::AppState;
use crate::spool;

/// Torrents that offline mode paused, to resume when it's turned off, even after a restart.
const HELD_TORRENTS_KEY: &str = "offline_held_torrents";

#[derive(Default)]
pub struct Jobs {
    running: Mutex<HashMap<String, (u64, Arc<AtomicBool>)>>,
    generation: AtomicU64,
    last_emit: Mutex<Option<Instant>>,
}

impl Jobs {
    fn start(&self, id: &str) -> (u64, Arc<AtomicBool>) {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
        let flag = Arc::new(AtomicBool::new(false));
        self.running
            .lock()
            .unwrap()
            .insert(id.to_string(), (generation, flag.clone()));
        (generation, flag)
    }

    fn finish(&self, id: &str, generation: u64) {
        let mut running = self.running.lock().unwrap();
        if running.get(id).is_some_and(|(g, _)| *g == generation) {
            running.remove(id);
        }
    }

    fn count(&self) -> usize {
        self.running.lock().unwrap().len()
    }

    pub fn cancel(&self, id: &str) -> bool {
        match self.running.lock().unwrap().get(id) {
            Some((_, flag)) => {
                flag.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.running.lock().unwrap().contains_key(id)
    }

    fn emit_throttled(&self, app: &AppHandle) {
        let mut last = self.last_emit.lock().unwrap();
        if last.is_none_or(|t| t.elapsed() >= Duration::from_millis(400)) {
            *last = Some(Instant::now());
            let _ = app.emit("downloads-changed", ());
        }
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        match state.store.downloads().await {
            Ok(all) => {
                let unfinished = all
                    .into_iter()
                    .filter(|d| d.state != "done")
                    .map(|d| d.id)
                    .collect();
                let downloads = state.paths.downloads.clone();
                let _ = tokio::task::spawn_blocking(move || spool::sweep(&downloads, &unfinished))
                    .await;
            }
            Err(e) => tracing::warn!("couldn't check for leftover pages: {e:#}"),
        }
        let mut ticks = 0u32;
        loop {
            let again = hold_torrents(&state).await.unwrap_or_else(|e| {
                tracing::warn!("couldn't pause or resume torrents for offline mode: {e:#}");
                false
            });
            let settings = state.settings().await;
            // In offline mode, the queue waits.
            let limit = if settings.offline_mode {
                0
            } else {
                settings.downloads.clamped().chapter_concurrency as usize
            };
            let mut started = false;
            while state.jobs.count() < limit {
                match state.store.next_queued().await {
                    Ok(Some(job)) => {
                        started = true;
                        let (generation, cancel) = state.jobs.start(&job.download.id);
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            run(app, job, generation, cancel).await
                        });
                    }
                    Ok(None) => break,
                    Err(e) => {
                        tracing::error!("download queue error: {e:#}");
                        break;
                    }
                }
            }
            if started {
                let _ = app.emit("downloads-changed", ());
            }
            ticks += 1;
            if ticks.is_multiple_of(20) {
                let pages = &state.hub.pages;
                if let Err(e) = pages.evict() {
                    tracing::warn!("page cache eviction failed: {e:#}");
                }
            }
            let wait = Duration::from_secs(if again { 2 } else { 30 });
            let _ = tokio::time::timeout(wait, state.downloads_wake.notified()).await;
        }
    });
}

/// Pauses running torrents in offline mode and resumes the same ones afterwards. True when some
/// need another try soon.
async fn hold_torrents(state: &AppState) -> anyhow::Result<bool> {
    let saved = state
        .store
        .get_value(HELD_TORRENTS_KEY)
        .await?
        .unwrap_or_default();
    let before: Vec<String> = serde_json::from_str(&saved).unwrap_or_default();
    let mut held = before.clone();
    let again = if state.settings().await.offline_mode {
        // An episode that's being watched keeps loading until it's closed.
        state
            .hub
            .torrents
            .hold(&mut held, |id| state.torrent_in_use(id))
            .await
    } else {
        state.hub.torrents.release(&mut held).await;
        !held.is_empty()
    };
    if held != before {
        state
            .store
            .set_value(HELD_TORRENTS_KEY, &serde_json::to_string(&held)?)
            .await?;
    }
    Ok(again)
}

async fn run(app: AppHandle, job: DownloadJob, generation: u64, cancel: Arc<AtomicBool>) {
    let state = app.state::<AppState>();
    let engine = Engine {
        store: &state.store,
        pages: &state.hub.pages,
        downloads: &state.paths.downloads,
        progress: &|| state.jobs.emit_throttled(&app),
    };
    let source = state.manga_source(&job.source_id);
    let wrote = download::run(&engine, source, &job, &cancel).await;
    state.jobs.finish(&job.download.id, generation);
    state.downloads_wake.notify_one();
    let _ = app.emit("downloads-changed", ());
    if !wrote {
        return;
    }
    if let Some(problem) = download::run_post_command(&state.store, &job).await {
        let _ = app.emit("toast", problem);
    }
    let kindle = state.settings().await.kindle;
    if let Err(e) = yomimi_engine::kindle::after_download(&state.paths.data, &kindle, &job).await {
        tracing::warn!("sending {} to Kindle failed: {e:#}", job.download.path);
        let _ = app.emit("toast", format!("Couldn't send to Kindle: {e:#}"));
    }
}
