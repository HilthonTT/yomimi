use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::Command;
use yomimi_core::{PlaybackSession, Playlist, PlaylistPosition, ProbeInfo};
use yomimi_media::Input;

use crate::AppState;

pub struct Running {
    pub id: String,
    pub torrent_id: Option<usize>,
    stop: Arc<tokio::sync::Notify>,
}

pub struct Queue {
    pub playlist: Playlist,
    pub index: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Mpv,
    Vlc,
    Mpc,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "mpv" => Some(Self::Mpv),
            "vlc" => Some(Self::Vlc),
            "mpc-hc" => Some(Self::Mpc),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv",
            Self::Vlc => "VLC",
            Self::Mpc => "MPC-HC",
        }
    }

    fn candidates(self) -> Vec<PathBuf> {
        let list: &[&str] = match self {
            Self::Mpv if cfg!(windows) => &[
                r"C:\Program Files\mpv\mpv.exe",
                r"C:\Program Files (x86)\mpv\mpv.exe",
            ],
            Self::Mpv if cfg!(target_os = "macos") => &[
                "/Applications/mpv.app/Contents/MacOS/mpv",
                "/opt/homebrew/bin/mpv",
                "/usr/local/bin/mpv",
            ],
            Self::Mpv => &["/usr/bin/mpv", "/usr/local/bin/mpv"],
            Self::Vlc if cfg!(windows) => &[
                r"C:\Program Files\VideoLAN\VLC\vlc.exe",
                r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
            ],
            Self::Vlc if cfg!(target_os = "macos") => &["/Applications/VLC.app/Contents/MacOS/VLC"],
            Self::Vlc => &["/usr/bin/vlc", "/usr/local/bin/vlc", "/snap/bin/vlc"],
            Self::Mpc => &[
                r"C:\Program Files\MPC-HC\mpc-hc64.exe",
                r"C:\Program Files (x86)\MPC-HC\mpc-hc.exe",
                r"C:\Program Files\MPC-BE x64\mpc-be64.exe",
            ],
        };
        list.iter().map(PathBuf::from).collect()
    }

    fn binary(self, configured: &str) -> PathBuf {
        if !configured.trim().is_empty() {
            return PathBuf::from(configured.trim());
        }
        self.candidates()
            .into_iter()
            .find(|p| p.exists())
            .unwrap_or_else(|| {
                PathBuf::from(match self {
                    Self::Mpv => "mpv",
                    Self::Vlc => "vlc",
                    Self::Mpc => "mpc-hc64",
                })
            })
    }
}

enum Tracker {
    Mpv(String),
    Vlc { port: u16, password: String },
    Mpc { port: u16 },
}

#[derive(Clone, Copy)]
struct Sample {
    position: f64,
    duration: f64,
    paused: bool,
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(48231)
}

async fn mpv_query<S: AsyncRead + AsyncWrite + Unpin>(stream: S) -> anyhow::Result<Sample> {
    let (r, mut w) = tokio::io::split(stream);
    w.write_all(
        b"{\"command\":[\"get_property\",\"time-pos\"],\"request_id\":1}\n{\"command\":[\"get_property\",\"duration\"],\"request_id\":2}\n{\"command\":[\"get_property\",\"pause\"],\"request_id\":3}\n",
    )
    .await?;
    let mut lines = BufReader::new(r).lines();
    let (mut pos, mut dur, mut paused) = (None, None, None);
    while pos.is_none() || dur.is_none() || paused.is_none() {
        let Some(line) = lines.next_line().await? else {
            break;
        };
        let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        match v["request_id"].as_i64() {
            Some(1) => pos = Some(v["data"].as_f64().unwrap_or(0.0)),
            Some(2) => dur = Some(v["data"].as_f64().unwrap_or(0.0)),
            Some(3) => paused = Some(v["data"].as_bool().unwrap_or(false)),
            _ => {}
        }
    }
    Ok(Sample {
        position: pos.context("no position")?,
        duration: dur.unwrap_or(0.0),
        paused: paused.unwrap_or(false),
    })
}

fn html_value(html: &str, id: &str) -> Option<f64> {
    let marker = format!("id=\"{id}\">");
    let start = html.find(&marker)? + marker.len();
    let rest = &html[start..];
    rest[..rest.find('<')?].trim().parse().ok()
}

impl Tracker {
    async fn poll(&self, http: &reqwest::Client) -> anyhow::Result<Sample> {
        let timeout = Duration::from_secs(2);
        match self {
            Self::Mpv(path) => {
                #[cfg(unix)]
                let stream = tokio::net::UnixStream::connect(path).await?;
                #[cfg(windows)]
                let stream = tokio::net::windows::named_pipe::ClientOptions::new().open(path)?;
                tokio::time::timeout(timeout, mpv_query(stream)).await?
            }
            Self::Vlc { port, password } => {
                let v: serde_json::Value = http
                    .get(format!("http://127.0.0.1:{port}/requests/status.json"))
                    .basic_auth("", Some(password))
                    .timeout(timeout)
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                let duration = v["length"].as_f64().unwrap_or(0.0);
                let position = v["position"]
                    .as_f64()
                    .map(|p| p * duration)
                    .filter(|_| duration > 0.0)
                    .or(v["time"].as_f64())
                    .unwrap_or(0.0);
                Ok(Sample {
                    position,
                    duration,
                    paused: v["state"].as_str() == Some("paused"),
                })
            }
            Self::Mpc { port } => {
                let html = http
                    .get(format!("http://127.0.0.1:{port}/variables.html"))
                    .timeout(timeout)
                    .send()
                    .await?
                    .text()
                    .await?;
                Ok(Sample {
                    position: html_value(&html, "position")
                        .context("MPC-HC web interface is off")?
                        / 1000.0,
                    duration: html_value(&html, "duration").unwrap_or(0.0) / 1000.0,
                    paused: html_value(&html, "state") == Some(1.0),
                })
            }
        }
    }
}

fn target(state: &AppState, input: &Input) -> (String, BTreeMap<String, String>) {
    match input {
        Input::Torrent { id, file } => (
            format!("{}/raw/{id}/{file}", state.hub.base()),
            BTreeMap::new(),
        ),
        Input::Url { url, headers } => (url.clone(), headers.clone()),
        Input::File(p) => (p.to_string_lossy().into_owned(), BTreeMap::new()),
    }
}

pub fn stop(state: &AppState) {
    if let Some(r) = state.external.lock().unwrap().take() {
        r.stop.notify_one();
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn start(
    app: &AppHandle,
    input: Input,
    title: String,
    media_id: Option<i64>,
    episode: Option<f64>,
    resume: Option<f64>,
    playlist: Option<PlaylistPosition>,
) -> anyhow::Result<PlaybackSession> {
    let state = app.state::<AppState>();
    let settings = state.settings().await;
    let kind =
        Kind::parse(&settings.external_player.kind).filter(|_| !crate::remote::is_remote_call());
    let Some(kind) = kind else {
        let mut s = state
            .hub
            .open(input, title, media_id, episode, resume)
            .await?;
        s.playlist = playlist;
        return Ok(s);
    };
    input.check()?;
    stop(&state);
    let (url, headers) = target(&state, &input);
    let cfg = &settings.external_player;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let start_at = resume.unwrap_or(0.0).max(0.0);
    let (binary, args, tracker) = match kind {
        Kind::Mpv => {
            let ipc = if cfg!(windows) {
                format!(r"\\.\pipe\yomimi-mpv-{id}")
            } else {
                std::env::temp_dir()
                    .join(format!("yomimi-mpv-{id}.sock"))
                    .to_string_lossy()
                    .into_owned()
            };
            let mut args = vec![
                format!("--input-ipc-server={ipc}"),
                format!("--force-media-title={title}"),
                "--force-window=immediate".into(),
            ];
            if start_at > 0.0 {
                args.push(format!("--start={start_at:.0}"));
            }
            if !headers.is_empty() {
                let fields: Vec<String> = headers
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", v.replace(',', "\\,")))
                    .collect();
                args.push(format!("--http-header-fields={}", fields.join(",")));
            }
            args.push("--".into());
            args.push(url.clone());
            (kind.binary(&cfg.mpv_path), args, Tracker::Mpv(ipc))
        }
        Kind::Vlc => {
            let port = free_port();
            let password = uuid::Uuid::new_v4().simple().to_string();
            let mut args = vec![
                "--extraintf=http".into(),
                "--http-host=127.0.0.1".into(),
                format!("--http-port={port}"),
                format!("--http-password={password}"),
                "--play-and-exit".into(),
                "--no-video-title-show".into(),
                format!("--meta-title={title}"),
            ];
            if start_at > 0.0 {
                args.push(format!("--start-time={start_at:.0}"));
            }
            args.push(url.clone());
            for (k, v) in &headers {
                match k.to_ascii_lowercase().as_str() {
                    "user-agent" => args.push(format!(":http-user-agent={v}")),
                    "referer" => args.push(format!(":http-referrer={v}")),
                    _ => {}
                }
            }
            (
                kind.binary(&cfg.vlc_path),
                args,
                Tracker::Vlc { port, password },
            )
        }
        Kind::Mpc => {
            let mut args = vec![url.clone(), "/play".into(), "/close".into()];
            if start_at > 0.0 {
                args.push("/start".into());
                args.push(format!("{}", (start_at * 1000.0) as i64));
            }
            (
                kind.binary(&cfg.mpc_path),
                args,
                Tracker::Mpc { port: cfg.mpc_port },
            )
        }
    };
    let child = Command::new(&binary)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .with_context(|| {
            format!(
                "Couldn't start {} ({}). Set its path in Settings → Player.",
                kind.name(),
                binary.display()
            )
        })?;

    let (torrent_id, torrent_file) = match input {
        Input::Torrent { id, file } => (Some(id), Some(file)),
        _ => (None, None),
    };
    let stop_signal = Arc::new(tokio::sync::Notify::new());
    *state.external.lock().unwrap() = Some(Running {
        id: id.clone(),
        torrent_id,
        stop: stop_signal.clone(),
    });
    let session = PlaybackSession {
        id: id.clone(),
        title,
        media_id,
        episode,
        torrent_id,
        torrent_file,
        probe: ProbeInfo::default(),
        play_url: url,
        subs_url: String::new(),
        resume_at: resume,
        encoder: String::new(),
        external: Some(kind.name().into()),
        playlist,
        party: false,
    };
    let app = app.clone();
    let s = session.clone();
    tauri::async_runtime::spawn(watch(app, s, input, child, tracker, stop_signal));
    Ok(session)
}

type Task = std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>;

fn watch(
    app: AppHandle,
    session: PlaybackSession,
    input: Input,
    child: tokio::process::Child,
    tracker: Tracker,
    stop: Arc<tokio::sync::Notify>,
) -> Task {
    Box::pin(watch_inner(app, session, input, child, tracker, stop))
}

async fn watch_inner(
    app: AppHandle,
    session: PlaybackSession,
    input: Input,
    mut child: tokio::process::Child,
    tracker: Tracker,
    stop: Arc<tokio::sync::Notify>,
) {
    let state = app.state::<AppState>();
    let media = match session.media_id {
        Some(id) => state.store.cached_media(id).await.ok().flatten(),
        None => None,
    };
    let mut last: Option<Sample> = None;
    let mut last_save = Instant::now();
    let mut stopped = false;
    let mut failures = 0u32;
    loop {
        tokio::select! {
            _ = stop.notified() => {
                stopped = true;
                let _ = child.start_kill();
                let _ = child.wait().await;
                break;
            }
            _ = child.wait() => break,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
        match tracker.poll(&state.http).await {
            Ok(sample) => {
                failures = 0;
                last = Some(sample);
                if let (Some(m), Some(ep)) = (media.as_ref(), session.episode) {
                    state.presence.watching(
                        &state.settings().await,
                        m,
                        ep,
                        sample.position,
                        sample.duration,
                        sample.paused,
                    );
                }
                if last_save.elapsed() >= Duration::from_secs(5) {
                    last_save = Instant::now();
                    save(&app, &session, sample).await;
                }
            }
            Err(e) => {
                failures += 1;
                if failures == 10 {
                    tracing::warn!("external player progress unavailable: {e:#}");
                    if last.is_none() {
                        let hint = match &tracker {
                            Tracker::Mpc { port } => format!(
                                "yomimi can't see MPC-HC's playback position, so your progress won't be saved. In MPC-HC, open Options → Player → Web Interface, turn on \"Listen on port\" and set it to {port}."
                            ),
                            _ => "yomimi can't see the player's playback position, so your progress won't be saved for this episode.".to_string(),
                        };
                        let _ = app.emit("toast", hint);
                    }
                }
            }
        }
    }
    if let Some(sample) = last {
        save(&app, &session, sample).await;
    }
    state.presence.clear();
    {
        let mut running = state.external.lock().unwrap();
        if running.as_ref().is_some_and(|r| r.id == session.id) {
            *running = None;
        }
    }
    let completed = last.is_some_and(|s| yomimi_core::is_watched(s.position, s.duration));
    if completed {
        crate::commands::player::watched(&state, &input).await;
    }
    let _ = app.emit("external-ended", &session.id);
    if stopped || !completed {
        return;
    }
    let next = match session.playlist {
        Some(_) => crate::commands::playlists::advance(app.clone()).await,
        None => match (
            session.media_id,
            session.episode,
            state.settings().await.autoplay_next,
        ) {
            (Some(m), Some(ep), true) => crate::commands::local::open_local(&app, m, ep + 1.0)
                .await
                .ok(),
            _ => None,
        },
    };
    if let Some(s) = next {
        let _ = app.emit("playback-changed", &s);
    }
}

async fn save(app: &AppHandle, session: &PlaybackSession, sample: Sample) {
    let (Some(m), Some(ep)) = (session.media_id, session.episode) else {
        return;
    };
    if sample.position < 1.0 {
        return;
    }
    if let Err(e) =
        crate::commands::player::record_position(app, m, ep, sample.position, sample.duration).await
    {
        tracing::warn!("saving external player position failed: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mpc_variables() {
        let html = r#"<p id="state">2</p><p id="position">83500</p><p id="duration">1420000</p>"#;
        assert_eq!(html_value(html, "position"), Some(83500.0));
        assert_eq!(html_value(html, "duration"), Some(1420000.0));
        assert_eq!(html_value(html, "state"), Some(2.0));
        assert_eq!(html_value(html, "missing"), None);
    }

    #[tokio::test]
    async fn reads_mpv_replies() {
        let (client, mut server) = tokio::io::duplex(4096);
        server
            .write_all(
                b"{\"event\":\"playback-restart\"}\n{\"data\":12.5,\"error\":\"success\",\"request_id\":1}\n{\"data\":1440.0,\"error\":\"success\",\"request_id\":2}\n{\"data\":true,\"error\":\"success\",\"request_id\":3}\n",
            )
            .await
            .unwrap();
        let s = mpv_query(client).await.unwrap();
        assert_eq!((s.position, s.duration, s.paused), (12.5, 1440.0, true));
    }
}
