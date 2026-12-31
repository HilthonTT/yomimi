use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use yomimi_core::{
    AutoRule, ListStatus, MediaKind, MediaSummary, ReleasePrefs, StreamCandidate, StreamKind, rank,
};
use yomimi_media::torrent::Want;
use yomimi_store::now;

use crate::AppState;
use crate::worker::safe_name;

const INTERVAL: Duration = Duration::from_secs(15 * 60);
const MAX_PER_PASS: usize = 12;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            if let Err(e) = pass(&app).await {
                tracing::warn!("airing check failed: {e:#}");
            }
            let state = app.state::<AppState>();
            let _ = tokio::time::timeout(INTERVAL, state.airing_wake.notified()).await;
        }
    });
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!("notification failed: {e:#}");
    }
}

async fn pass(app: &AppHandle) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let settings = state.settings().await;
    if settings.offline_mode {
        return Ok(());
    }
    let library = state.store.library(Some(MediaKind::Anime)).await?;
    let watching: HashMap<i64, f64> = library
        .iter()
        .filter(|e| matches!(e.status, ListStatus::Current | ListStatus::Repeating))
        .map(|e| (e.media.id, e.progress))
        .collect();
    let rules = state.store.auto_rules().await?;
    let mut ids: Vec<i64> = watching.keys().copied().collect();
    ids.extend(rules.iter().map(|r| r.media_id));
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        state.airing.write().await.clear();
        return Ok(());
    }
    let statuses = state.anilist.airing(&ids).await?;
    let mut fresh = vec![];
    for (media, status) in &statuses {
        state.store.upsert_media(media).await?;
        let Some(latest) = status.latest_aired else {
            continue;
        };
        match state.store.airing_seen(media.id).await? {
            Some(seen) if latest > seen => {
                if watching.contains_key(&media.id) {
                    fresh.push((media.clone(), latest));
                }
                state.store.set_airing_seen(media.id, latest).await?;
            }
            None => state.store.set_airing_seen(media.id, latest).await?,
            _ => {}
        }
    }
    *state.airing.write().await = statuses.iter().map(|(m, s)| (m.id, s.clone())).collect();
    let _ = app.emit("airing-changed", ());

    if settings.notifications.new_episodes {
        for (media, ep) in fresh.iter().take(5) {
            notify(app, &media.title.display(), &format!("Episode {ep} is out"));
        }
    }

    if !settings.auto_download_enabled {
        return Ok(());
    }
    let mut due = vec![];
    for rule in rules.iter().filter(|r| r.enabled) {
        let Some((media, status)) = statuses.iter().find(|(m, _)| m.id == rule.media_id) else {
            continue;
        };
        let Some(latest) = status.latest_aired else {
            continue;
        };
        let progress = watching.get(&rule.media_id).copied().unwrap_or(0.0).floor() as i64;
        let start = rule.from_episode.max(progress + 1).max(1);
        for ep in start..=latest {
            let epf = ep as f64;
            if state.store.auto_done(rule.media_id, epf).await? {
                continue;
            }
            if ep == latest && rule.delay_minutes > 0 {
                // Seen before yomimi kept the time means the wait is long over.
                let first = state.store.airing_seen_at(rule.media_id, latest).await?;
                if now() - first.unwrap_or(0) < rule.delay_minutes as i64 * 60 {
                    continue;
                }
            }
            due.push((
                state.store.auto_failed_at(rule.media_id, epf).await?,
                rule,
                media,
                ep,
            ));
        }
    }
    // Episodes that never failed go first, then the ones that failed longest ago. Otherwise the
    // same failures could use up every pass.
    due.sort_by_key(|(failed, ..)| *failed);
    for (_, rule, media, ep) in due.into_iter().take(MAX_PER_PASS) {
        let epf = ep as f64;
        match fetch(app, &state, rule, media, epf).await {
            Ok((name, later)) => {
                state
                    .store
                    .record_auto(rule.media_id, epf, &name, None)
                    .await?;
                // Started after that's saved, so a download that fails right away isn't marked done.
                if let Some(start) = later {
                    start();
                }
                if settings.notifications.auto_downloads {
                    notify(
                        app,
                        &media.title.display(),
                        &format!("Downloading episode {ep}"),
                    );
                }
            }
            Err(e) => {
                tracing::warn!("auto download {} ep {ep}: {e:#}", rule.media_id);
                state
                    .store
                    .record_auto(rule.media_id, epf, "", Some(&format!("{e:#}")))
                    .await?;
            }
        }
        let _ = app.emit("auto-download-changed", ());
    }
    Ok(())
}

fn is_hls(c: &StreamCandidate) -> bool {
    let u = c.url.to_lowercase();
    u.contains(".m3u8") || u.contains("/hls/")
}

/// Starts a download that goes on in the background and records it if it fails.
type Later = Box<dyn FnOnce() + Send>;

async fn fetch(
    app: &AppHandle,
    state: &AppState,
    rule: &AutoRule,
    media: &MediaSummary,
    episode: f64,
) -> anyhow::Result<(String, Option<Later>)> {
    let query = crate::commands::anime::episode_query(state, rule.media_id, episode)
        .await
        .map_err(|e| anyhow::anyhow!(e.0))?;
    let sources: Vec<_> = state
        .anime_sources()
        .await
        .into_iter()
        .filter(|(id, _, _)| rule.source_id.as_deref().is_none_or(|want| want == id))
        .collect();
    if sources.is_empty() {
        anyhow::bail!("No torrent site or anime extension is available for this rule.");
    }
    let mut errors = vec![];
    let mut candidates = vec![];
    let mut answered = 0;
    for (_, name, source) in sources {
        match source.episode(&query).await {
            Ok(list) => {
                answered += 1;
                candidates.extend(list);
            }
            Err(e) => errors.push(format!("{name}: {}", crate::error::describe(&e))),
        }
    }
    let mut ok: Vec<StreamCandidate> = candidates
        .into_iter()
        .filter(|c| rule.accepts(&c.title, c.resolution.as_deref()))
        .filter(|c| !(c.kind == StreamKind::Direct && is_hls(c)))
        .collect();
    let settings = state.settings().await;
    rank(
        &mut ok,
        &ReleasePrefs::new(&settings.preferred_resolution, &settings.torrent_search),
    );
    ok.sort_by_key(|c| c.kind == StreamKind::Direct);
    let Some(pick) = ok.into_iter().next() else {
        if answered == 0 {
            anyhow::bail!(
                "Couldn't search for episode {}: {}. yomimi will try again later.",
                yomimi_core::num_str(episode),
                errors.join("; ")
            );
        }
        if errors.is_empty() {
            anyhow::bail!("No release matched the rule's filters.");
        }
        anyhow::bail!(
            "No release matched the rule's filters ({}).",
            errors.join("; ")
        );
    };
    let client = settings.torrent_client;
    match pick.kind {
        StreamKind::Magnet if settings.debrid.enabled() && settings.debrid.use_for_auto => {
            let season = crate::commands::anime::season_of(state, Some(rule.media_id)).await;
            let (app, url, hint) = (app.clone(), pick.url.clone(), pick.file_hint.clone());
            let (folder, rule) = (media.title.display(), rule.media_id);
            let start: Later = Box::new(move || {
                crate::debrid::download(app, url, hint, Some(episode), season, folder, Some(rule))
            });
            return Ok((pick.title, Some(start)));
        }
        StreamKind::Magnet | StreamKind::Torrent if client.enabled() && client.use_for_auto => {
            crate::clients::send(state, &pick.url, Some(rule.media_id), Some(episode)).await?;
            let _ = app.emit("client-changed", ());
        }
        StreamKind::Magnet | StreamKind::Torrent => {
            let season = crate::commands::anime::season_of(state, Some(rule.media_id)).await;
            let want = Want {
                hint: pick.file_hint.as_deref(),
                episode: Some(episode),
                season,
            };
            let added = state.hub.torrents.add(&pick.url, want).await?;
            state
                .store
                .tag_torrent(
                    &added.handle.info_hash().as_string(),
                    Some(rule.media_id),
                    Some(episode),
                )
                .await?;
            let _ = app.emit("downloads-changed", ());
        }
        StreamKind::Direct => {
            let dir = state
                .paths
                .downloads
                .join("anime")
                .join(safe_name(&media.title.display()));
            download_direct(state, &pick, &dir, &media.title.display(), episode).await?;
            let _ = app.emit("local-changed", ());
        }
    }
    Ok((pick.title, None))
}

async fn download_direct(
    state: &AppState,
    c: &StreamCandidate,
    dir: &Path,
    title: &str,
    episode: f64,
) -> anyhow::Result<()> {
    tokio::fs::create_dir_all(dir).await?;
    let ext = c
        .url
        .split(['?', '#'])
        .next()
        .and_then(|p| p.rsplit_once('.'))
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| ["mkv", "mp4", "webm", "avi", "m4v"].contains(&e.as_str()))
        .unwrap_or_else(|| "mp4".into());
    let num = yomimi_media::cbz::trim_num(episode);
    let num = if episode < 10.0 {
        format!("0{num}")
    } else {
        num
    };
    let name = safe_name(&format!("{title} - {num}.{ext}"));
    save_url(&state.http, &c.url, &c.headers, &dir.join(&name)).await
}

pub async fn save_url(
    http: &reqwest::Client,
    url: &str,
    headers: &std::collections::BTreeMap<String, String>,
    target: &Path,
) -> anyhow::Result<()> {
    if let Some(dir) = target.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = target.with_extension(format!(
        "{}.part",
        target.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    let mut req = http.get(url);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let mut res = req.send().await?.error_for_status()?;
    let written = async {
        let mut file = tokio::fs::File::create(&part).await?;
        use tokio::io::AsyncWriteExt;
        while let Some(chunk) = res.chunk().await? {
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        drop(file);
        tokio::fs::rename(&part, target).await?;
        anyhow::Ok(())
    }
    .await;
    if written.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    written
}
