use std::time::{Duration, Instant};

use anyhow::bail;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use yomimi_core::DebridTorrent;
use yomimi_debrid::Debrid;
use yomimi_media::torrent::{FileEntry, Want};

use crate::AppState;
use crate::worker::safe_name;

struct Saved {
    last: String,
    done: usize,
    total: usize,
    failed: Option<(String, anyhow::Error)>,
}

#[derive(Clone, Serialize)]
struct Progress {
    service: String,
    name: String,
    status: String,
    progress: f64,
}

pub fn key_name(provider: &str) -> Option<&'static str> {
    match provider {
        "realdebrid" => Some("debrid-realdebrid"),
        "torbox" => Some("debrid-torbox"),
        "alldebrid" => Some("debrid-alldebrid"),
        "premiumize" => Some("debrid-premiumize"),
        "debridlink" => Some("debrid-debridlink"),
        _ => None,
    }
}

/// The service that's set up. Fails in offline mode, since it's only wanted to ask it something.
pub async fn service(state: &AppState) -> anyhow::Result<Option<Debrid>> {
    let cfg = state.settings().await.debrid;
    if !cfg.enabled() {
        return Ok(None);
    }
    let Some(user) = key_name(&cfg.provider) else { return Ok(None) };
    state.check_online().await?;
    let key = crate::token::load_secret(&state.paths.data, user).await.unwrap_or_default();
    Ok(Some(Debrid::new(&cfg.provider, &key)?))
}

/// Holds a running download while offline mode is on.
async fn wait_online(state: &AppState) {
    while state.settings().await.offline_mode {
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn require(state: &AppState) -> anyhow::Result<Debrid> {
    match service(state).await? {
        Some(d) => Ok(d),
        None => bail!("No debrid service is set up. Add one in Settings → Playback."),
    }
}

fn pick(t: &DebridTorrent, want: Want<'_>) -> anyhow::Result<String> {
    let files: Vec<FileEntry> = t.files.iter().map(|f| FileEntry::new(f.name.clone(), f.size)).collect();
    yomimi_media::torrent::pick_file(&files, want).map(|i| t.files[i].id.clone())
}

pub async fn resolve(app: &AppHandle, magnet: &str, want: Want<'_>) -> anyhow::Result<(String, String)> {
    let state = app.state::<AppState>();
    let d = require(&state).await?;
    let wait = Duration::from_secs(state.settings().await.debrid.wait_seconds.max(10) as u64);
    let id = d.add_magnet(magnet).await?;
    let started = Instant::now();
    let torrent = loop {
        let t = d.info(&id).await?;
        let _ = app.emit(
            "debrid-progress",
            Progress { service: d.name().into(), name: t.name.clone(), status: t.status.clone(), progress: t.progress },
        );
        if t.ready() && !t.files.is_empty() {
            break t;
        }
        if let Some(e) = &t.error {
            bail!("{} couldn't get this torrent: {e}", d.name());
        }
        if started.elapsed() >= wait {
            bail!(
                "This torrent isn't cached on {} yet ({:.0}% downloaded there). It keeps downloading, so try again later or check Downloads → Debrid.",
                d.name(),
                t.progress * 100.0
            );
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    };
    let file = pick(&torrent, want)?;
    let name = torrent.files.iter().find(|f| f.id == file).map(|f| f.name.clone()).unwrap_or_default();
    let url = d.link(&torrent, &file).await?;
    Ok((url, name))
}

pub fn download(app: AppHandle, magnet: String, hint: Option<String>, episode: Option<f64>, season: Option<u32>, folder: String) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let result = async {
            let d = require(&state).await?;
            let id = d.add_magnet(&magnet).await?;
            let deadline = Instant::now() + Duration::from_secs(12 * 3600);
            let mut misses = 0;
            let torrent = loop {
                wait_online(&state).await;
                let t = match d.info(&id).await {
                    Ok(t) => {
                        misses = 0;
                        t
                    }
                    Err(e) if misses < 10 && Instant::now() < deadline => {
                        misses += 1;
                        tracing::debug!("checking debrid progress failed, trying again: {e:#}");
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        continue;
                    }
                    Err(e) => return Err(e.context(format!("{} stopped answering while yomimi waited for the torrent", d.name()))),
                };
                if t.ready() && !t.files.is_empty() {
                    break t;
                }
                if let Some(e) = t.error {
                    bail!("{} couldn't get this torrent: {e}", d.name());
                }
                if Instant::now() > deadline {
                    bail!("{} took too long to finish this torrent.", d.name());
                }
                tokio::time::sleep(Duration::from_secs(30)).await;
            };
            fetch_files(&state, &d, &torrent, Want { hint: hint.as_deref(), episode, season }, &folder).await
        }
        .await;
        notify_result(&app, result);
    });
}

pub fn fetch(app: AppHandle, id: String) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let result = async {
            let d = require(&state).await?;
            let t = d.info(&id).await?;
            if !t.ready() || t.files.is_empty() {
                bail!("{} hasn't finished this torrent yet.", d.name());
            }
            let folder = t.name.clone();
            fetch_files(&state, &d, &t, Want::default(), &folder).await
        }
        .await;
        notify_result(&app, result);
    });
}

async fn fetch_files(
    state: &AppState,
    d: &Debrid,
    t: &DebridTorrent,
    want: Want<'_>,
    folder: &str,
) -> anyhow::Result<Saved> {
    let ids: Vec<String> = match want.episode {
        Some(_) => vec![pick(t, want)?],
        None => t.files.iter().filter(|f| yomimi_core::is_video_name(&f.name)).map(|f| f.id.clone()).collect(),
    };
    if ids.is_empty() {
        bail!("No video file found in this torrent.");
    }
    let dir = state.paths.downloads.join("anime").join(safe_name(folder));
    let mut saved = Saved { last: String::new(), done: 0, total: ids.len(), failed: None };
    for id in ids {
        wait_online(state).await;
        let file = t.files.iter().find(|f| f.id == id).expect("picked file exists");
        let name = file.name.rsplit(['/', '\\']).next().unwrap_or(&file.name).to_string();
        let result = async {
            let url = d.link(t, &id).await?;
            crate::airing::save_url(&state.http, &url, &Default::default(), &dir.join(safe_name(&name))).await
        }
        .await;
        match result {
            Ok(_) => {
                saved.done += 1;
                saved.last = name;
            }
            Err(e) => {
                tracing::warn!("debrid file {name} failed: {e:#}");
                saved.failed.get_or_insert((name, e));
            }
        }
    }
    match saved.failed {
        Some((_, e)) if saved.done == 0 => Err(e),
        _ => Ok(saved),
    }
}

fn notify_result(app: &AppHandle, result: anyhow::Result<Saved>) {
    let (title, body) = match result {
        Ok(saved) => {
            let _ = app.emit("local-changed", ());
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let has_dirs = !app.state::<AppState>().settings().await.local.anime_dirs.is_empty();
                if has_dirs {
                    let _ = crate::commands::local::scan(&app).await;
                }
            });
            match saved.failed {
                None => ("Download finished".to_string(), saved.last),
                Some((name, e)) => (
                    "Download partly finished".to_string(),
                    format!("Saved {} of {} files. Couldn't get {name}: {}", saved.done, saved.total, crate::error::describe(&e)),
                ),
            }
        }
        Err(e) => {
            tracing::warn!("debrid download failed: {e:#}");
            ("Debrid download failed".to_string(), crate::error::describe(&e))
        }
    };
    let _ = app.notification().builder().title(title).body(body).show();
}
