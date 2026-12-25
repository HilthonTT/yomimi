use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use yomimi_clients::Client;

use crate::AppState;

pub async fn client(state: &AppState) -> anyhow::Result<Option<Arc<Client>>> {
    let cfg = state.settings().await.torrent_client;
    if !cfg.enabled() {
        return Ok(None);
    }
    let mut cached = state.client.lock().await;
    if let Some((c, client)) = cached.as_ref()
        && *c == cfg
    {
        return Ok(Some(client.clone()));
    }
    let client = Arc::new(Client::new(&cfg)?);
    *cached = Some((cfg, client.clone()));
    Ok(Some(client))
}

pub async fn send(
    state: &AppState,
    url: &str,
    media_id: Option<i64>,
    episode: Option<f64>,
) -> anyhow::Result<String> {
    let Some(c) = client(state).await? else {
        anyhow::bail!("No torrent client is set up. Add one in Settings → Playback.");
    };
    state.check_online().await?;
    let cfg = state.settings().await.torrent_client;
    let hash = c
        .add(url, cfg.category.trim(), cfg.save_path.trim())
        .await?;
    if let Some(h) = hash {
        state.store.tag_torrent(&h, media_id, episode).await?;
    }
    Ok(c.name().to_string())
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut finished: Option<HashSet<String>> = None;
        let mut last_kind = String::new();
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let state = app.state::<AppState>();
            let settings = state.settings().await;
            let cfg = &settings.torrent_client;
            if !cfg.enabled() || !cfg.rescan_on_finish {
                finished = None;
                continue;
            }
            if cfg.kind != last_kind {
                last_kind = cfg.kind.clone();
                finished = None;
            }
            let Ok(Some(c)) = client(&state).await else {
                continue;
            };
            let list = match c.list(cfg.category.trim()).await {
                Ok(l) => l,
                Err(e) => {
                    tracing::debug!("torrent client poll failed: {e:#}");
                    continue;
                }
            };
            let done: HashSet<String> = list
                .iter()
                .filter(|t| t.finished())
                .map(|t| t.hash.clone())
                .collect();
            let fresh: Vec<_> = match &finished {
                Some(prev) => list
                    .iter()
                    .filter(|t| t.finished() && !prev.contains(&t.hash))
                    .collect(),
                None => vec![],
            };
            finished = Some(done);
            if fresh.is_empty() {
                continue;
            }
            if settings.notifications.auto_downloads {
                for t in fresh.iter().take(5) {
                    let _ = app
                        .notification()
                        .builder()
                        .title("Download finished")
                        .body(&t.name)
                        .show();
                }
            }
            let _ = app.emit("client-changed", ());
            let has_dirs = !settings.local.anime_dirs.is_empty();
            if has_dirs && let Err(e) = crate::commands::local::scan(&app).await {
                tracing::debug!("rescan after download skipped: {e:#}");
            }
        }
    });
}
