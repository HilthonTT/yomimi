//! Casting to a TV: which devices were found, what is on one, and saving how far it got.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Context;
use bytes::Bytes;
use futures::StreamExt;
use futures::stream::BoxStream;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use yomimi_cast::{Client, Command, Found, Item, Source};
use yomimi_core::{
    CastAction, CastDevice, CastNow, CastRequest, CastState, CastStatus, PlaybackSession,
};
use yomimi_media::MediaHub;

use crate::AppState;

struct Active {
    device: String,
    commands: mpsc::UnboundedSender<Command>,
    task: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Default)]
pub struct Cast {
    found: Mutex<Vec<Found>>,
    active: Mutex<Option<Active>>,
    now: Mutex<Option<CastNow>>,
    /// Held while connecting, so two videos can't fight over a TV.
    starting: tokio::sync::Mutex<()>,
}

struct HubSource(Arc<MediaHub>);

#[async_trait::async_trait]
impl Source for HubSource {
    async fn seek_start(&self, session: &str, t: f64) -> f64 {
        self.0.seek_start(session, t).await.unwrap_or(t)
    }

    async fn video(
        &self,
        session: &str,
        t: f64,
        audio: usize,
    ) -> anyhow::Result<BoxStream<'static, std::io::Result<Bytes>>> {
        Ok(self.0.play(session, None, t, audio).await?.boxed())
    }

    fn subtitles(&self, session: &str, track: u64) -> Option<(Vec<String>, bool)> {
        let snap = self.0.session(session).ok()?.subs.snapshot(Some(track), 0);
        snap.header
            .is_some()
            .then_some((snap.events, snap.complete))
    }
}

pub async fn devices(state: &AppState) -> anyhow::Result<Vec<CastDevice>> {
    let found = yomimi_cast::discover(Duration::from_secs(4))
        .await
        .context("yomimi couldn't look for TVs on your network")?;
    let list = found.iter().map(|f| f.device.clone()).collect();
    *state.cast.found.lock().unwrap() = found;
    Ok(list)
}

pub async fn start(app: &AppHandle, r: CastRequest) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let _starting = state.cast.starting.lock().await;
    let session = state.hub.session(&r.session)?.info.clone();
    let item = Item {
        session: r.session.clone(),
        title: session.title.clone(),
        duration: session.probe.duration.unwrap_or(0.0),
        position: r.position,
        audio: r.audio,
        track: r.track,
        delay: r.delay,
    };
    // Something else on the same TV: it stays connected.
    let same = {
        let active = state.cast.active.lock().unwrap();
        active
            .as_ref()
            .filter(|a| a.device == r.device.id)
            .map(|a| a.commands.clone())
    };
    let old = state
        .cast
        .now
        .lock()
        .unwrap()
        .as_ref()
        .map(|n| (n.session.id.clone(), n.status.position))
        .filter(|(id, _)| *id != session.id);
    if let Some(commands) = same {
        // Known before the TV answers, so its updates are matched to the right episode.
        if let Some(now) = state.cast.now.lock().unwrap().as_mut() {
            now.session = session.clone();
            now.request = r.clone();
            now.status = CastStatus {
                session: session.id.clone(),
                state: CastState::Loading,
                position: r.position,
                ..now.status.clone()
            };
        }
        if commands.send(Command::Open(item.clone())).is_ok() {
            close_old(&state, old).await;
            return Ok(());
        }
    }
    stop(&state).await;
    let known = state
        .cast
        .found
        .lock()
        .unwrap()
        .iter()
        .find(|f| f.device.id == r.device.id)
        .cloned();
    let found =
        known.with_context(|| format!("{} isn't on your network any more.", r.device.name))?;
    let lost = || {
        format!(
            "Couldn't connect to {}. Check that it's on and on the same network as this computer",
            found.device.name
        )
    };
    let (client, events) = Client::connect(found.addr).await.with_context(lost)?;
    client.launch().await?;
    let (commands, rx) = mpsc::unbounded_channel();
    let (tx, updates) = mpsc::unbounded_channel();
    let status = CastStatus {
        device: found.device.clone(),
        session: session.id.clone(),
        state: CastState::Loading,
        position: r.position,
        volume: 1.0,
        muted: false,
    };
    *state.cast.now.lock().unwrap() = Some(CastNow {
        status,
        session,
        request: r,
    });
    let source = Arc::new(HubSource(state.hub.clone()));
    let device = found.device.clone();
    let app = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let play = yomimi_cast::run(client, events, source, device, item, rx, tx);
        let (res, ()) = tokio::join!(play, follow(&app, updates));
        if let Err(e) = res {
            tracing::error!("casting stopped: {e:#}");
            let _ = app.emit("toast", format!("Casting stopped: {e:#}"));
            ended(&app).await;
        }
    });
    *state.cast.active.lock().unwrap() = Some(Active {
        device: found.device.id,
        commands,
        task,
    });
    close_old(&state, old).await;
    Ok(())
}

async fn close_old(state: &AppState, old: Option<(String, f64)>) {
    if let Some((id, position)) = old {
        crate::commands::player::close(state, &id, position).await;
    }
}

pub fn act(state: &AppState, action: CastAction) -> anyhow::Result<()> {
    if let Some(now) = state.cast.now.lock().unwrap().as_mut() {
        match action {
            CastAction::Audio { index } => now.request.audio = index,
            CastAction::Subtitles { track, delay } => {
                (now.request.track, now.request.delay) = (track, delay)
            }
            _ => {}
        }
    }
    let active = state.cast.active.lock().unwrap();
    active
        .as_ref()
        .and_then(|a| a.commands.send(Command::Act(action)).ok())
        .context("Nothing is playing on a TV")
}

/// Ends casting and waits for the TV to close its player.
pub async fn stop(state: &AppState) {
    let Some(active) = state.cast.active.lock().unwrap().take() else {
        return;
    };
    let _ = active.commands.send(Command::Stop);
    let _ = tokio::time::timeout(Duration::from_secs(4), active.task).await;
}

/// What is on the TV. None once it's no longer connected.
pub fn now(state: &AppState) -> Option<CastNow> {
    state
        .cast
        .now
        .lock()
        .unwrap()
        .clone()
        .filter(|n| n.status.connected())
}

/// Passes updates on to the window and saves the position every few seconds.
async fn follow(app: &AppHandle, mut updates: mpsc::UnboundedReceiver<CastStatus>) {
    let state = app.state::<AppState>();
    let mut saved = Instant::now();
    let mut last_state = CastState::Loading;
    while let Some(status) = updates.recv().await {
        let session = {
            let mut now = state.cast.now.lock().unwrap();
            let Some(now) = now.as_mut() else { continue };
            // From just before another episode was opened.
            if now.session.id != status.session {
                continue;
            }
            now.status = status.clone();
            now.session.clone()
        };
        let _ = app.emit("cast-changed", &status);
        let changed = status.state != last_state;
        last_state = status.state;
        if status.state != CastState::Loading
            && (changed || saved.elapsed() >= Duration::from_secs(5))
        {
            saved = Instant::now();
            save(app, &session, &status).await;
        }
    }
    state.presence.clear();
}

async fn ended(app: &AppHandle) {
    let state = app.state::<AppState>();
    let status = state.cast.now.lock().unwrap().as_mut().map(|n| {
        n.status.state = CastState::Ended;
        n.status.clone()
    });
    if let Some(s) = status {
        let _ = app.emit("cast-changed", &s);
    }
}

async fn save(app: &AppHandle, session: &PlaybackSession, status: &CastStatus) {
    let state = app.state::<AppState>();
    let (Some(id), Some(episode)) = (session.media_id, session.episode) else {
        return;
    };
    let duration = session.probe.duration.unwrap_or(0.0);
    if status.active()
        && let Ok(Some(media)) = state.store.cached_media(id).await
    {
        state.presence.watching(
            &state.settings().await,
            &media,
            episode,
            status.position,
            duration,
            status.state == CastState::Paused,
        );
    }
    if status.position < 1.0 {
        return;
    }
    if let Err(e) =
        crate::commands::player::record_position(app, id, episode, status.position, duration).await
    {
        tracing::warn!("saving the position on the TV failed: {e:#}");
    }
}
