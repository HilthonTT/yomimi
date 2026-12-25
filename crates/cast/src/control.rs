//! Keeps one video going on a device and reports how it's doing.
//!
//! The stream comes straight from ffmpeg and has no length, so the device can't seek in it. A seek
//! or another audio track loads a new stream that starts there, like in the app's own player.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use yomimi_core::{CastAction, CastDevice, CastState, CastStatus};

use crate::client::{Client, Event};
use crate::server::Server;
use crate::{Source, vtt};

/// The device reads a subtitle file once, but a torrent's subtitles are still arriving then. So
/// every video gets this many entries for the same subtitles, and switching to the next one makes
/// the device read them again without stopping the video.
const PARTS: u32 = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub session: String,
    pub title: String,
    pub duration: f64,
    pub position: f64,
    pub audio: usize,
    pub track: Option<u64>,
    pub delay: f64,
}

#[derive(Clone, Debug)]
pub enum Command {
    Open(Item),
    Act(CastAction),
    Stop,
}

struct Loaded {
    load: u32,
    start: f64,
    media: anyhow::Result<i64>,
}

struct Control {
    client: Arc<Client>,
    server: Arc<Server>,
    source: Arc<dyn Source>,
    item: Item,
    status: CastStatus,
    load: u32,
    start: f64,
    /// The device's ID for what it plays, once it's loaded.
    media: Option<i64>,
    loading: Option<AbortHandle>,
    loaded_tx: mpsc::UnboundedSender<Loaded>,
    /// Where the last load started, to tell a stream that broke from one that never worked.
    loaded_at: f64,
    part: u32,
    /// When the device was last told to read the subtitles again.
    switched: Option<Instant>,
    /// Some devices may read every entry at the start. Then only a new load brings new lines.
    can_switch: bool,
}

impl Control {
    fn seek(&mut self, to: f64) {
        let to = if self.item.duration > 0.0 {
            to.clamp(0.0, (self.item.duration - 1.0).max(0.0))
        } else {
            to.max(0.0)
        };
        if let Some(old) = self.loading.take() {
            old.abort();
        }
        self.load += 1;
        self.media = None;
        self.part = 1;
        self.switched = None;
        self.loaded_at = to;
        let autoplay = self.status.state != CastState::Paused;
        self.status.position = to;
        self.status.state = if autoplay {
            CastState::Loading
        } else {
            CastState::Paused
        };
        let (client, server, source, item, load, tx) = (
            self.client.clone(),
            self.server.clone(),
            self.source.clone(),
            self.item.clone(),
            self.load,
            self.loaded_tx.clone(),
        );
        let task = tokio::spawn(async move {
            let start = source.seek_start(&item.session, to).await;
            server.update(|s| {
                *s = crate::server::Stream {
                    load,
                    session: item.session.clone(),
                    start,
                    audio: item.audio,
                    track: item.track,
                    delay: item.delay,
                    sent: None,
                };
            });
            let active: &[u32] = if item.track.is_some() { &[1] } else { &[] };
            let media = client
                .load(describe(&server, &item, load, start), active, autoplay)
                .await;
            let _ = tx.send(Loaded { load, start, media });
        });
        self.loading = Some(task.abort_handle());
    }

    fn loaded(&mut self, l: Loaded) {
        if l.load != self.load {
            return;
        }
        self.loading = None;
        match l.media {
            Ok(id) => {
                self.media = Some(id);
                self.start = l.start;
            }
            Err(e) => {
                tracing::warn!("casting failed: {e:#}");
                self.status.state = CastState::Failed;
            }
        }
    }

    /// Returns false when the TV was given something else to do.
    fn media_status(&mut self, state: &str, idle_reason: &str, time: Option<f64>) -> bool {
        if state != "IDLE"
            && let Some(t) = time
        {
            self.status.position = self.start + t;
        }
        let position = self.status.position;
        match (state, idle_reason) {
            ("PLAYING", _) => self.status.state = CastState::Playing,
            ("PAUSED", _) => self.status.state = CastState::Paused,
            ("BUFFERING" | "LOADING", _) => self.status.state = CastState::Loading,
            ("IDLE", "CANCELLED") => return false,
            ("IDLE", "FINISHED" | "ERROR") => {
                let left = self.item.duration - position;
                self.media = None;
                if idle_reason == "FINISHED" && left < 120.0 {
                    self.status.position = position.max(self.item.duration);
                    self.status.state = CastState::Finished;
                } else if position > self.loaded_at + 10.0 {
                    // It broke off, for example after a long pause. Pick it up where it was.
                    self.status.state = CastState::Loading;
                    self.seek(position);
                } else {
                    self.status.state = CastState::Failed;
                }
            }
            _ => {}
        }
        true
    }

    async fn act(&mut self, action: CastAction) -> anyhow::Result<()> {
        match action {
            CastAction::Play => match self.media {
                Some(id) => self.client.media("PLAY", id).await?,
                None => {
                    let from = if self.status.state == CastState::Finished {
                        0.0
                    } else {
                        self.status.position
                    };
                    self.status.state = CastState::Loading;
                    self.seek(from);
                }
            },
            CastAction::Pause => {
                if let Some(id) = self.media {
                    self.client.media("PAUSE", id).await?;
                }
            }
            CastAction::Seek { to } => self.seek(to),
            CastAction::Volume { level } => {
                let level = level.clamp(0.0, 1.0);
                self.status.volume = level;
                self.client.set_volume(json!({ "level": level })).await?;
                if self.status.muted {
                    self.status.muted = false;
                    self.client.set_volume(json!({ "muted": false })).await?;
                }
            }
            CastAction::Mute { on } => {
                self.status.muted = on;
                self.client.set_volume(json!({ "muted": on })).await?;
            }
            CastAction::Audio { index } => {
                self.item.audio = index;
                self.seek(self.status.position);
            }
            CastAction::Subtitles { track, delay } => {
                (self.item.track, self.item.delay) = (track, delay);
                if self.media.is_none() {
                    // Still loading: start over with the new choice.
                    if self.loading.is_some() {
                        self.seek(self.status.position);
                    }
                    return Ok(());
                }
                self.server
                    .update(|s| (s.track, s.delay, s.sent) = (track, delay, None));
                self.read_subtitles_again().await?;
            }
        }
        Ok(())
    }

    async fn read_subtitles_again(&mut self) -> anyhow::Result<()> {
        let Some(id) = self.media else { return Ok(()) };
        if self.item.track.is_none() {
            self.switched = None;
            return self.client.set_tracks(id, &[]).await;
        }
        if !self.can_switch || self.part == PARTS {
            self.seek(self.status.position);
            return Ok(());
        }
        self.part += 1;
        self.server.update(|s| s.sent = None);
        self.switched = Some(Instant::now());
        self.client.set_tracks(id, &[self.part]).await
    }

    /// Gets lines to the device that weren't read yet when it fetched the subtitles.
    async fn follow_subtitles(&mut self) -> anyhow::Result<()> {
        let (Some(track), Some(_)) = (self.item.track, self.media) else {
            return Ok(());
        };
        let Some(sent) = self.server.update(|s| s.sent) else {
            if self
                .switched
                .is_some_and(|t| t.elapsed() > Duration::from_secs(8))
            {
                self.can_switch = false;
                self.seek(self.status.position);
            }
            return Ok(());
        };
        self.switched = None;
        if self.status.position + 30.0 < sent {
            return Ok(());
        }
        let Some((events, complete)) = self.source.subtitles(&self.item.session, track) else {
            return Ok(());
        };
        let last = vtt::last_end(&events);
        if last > sent + if complete { 0.0 } else { 5.0 } {
            self.read_subtitles_again().await?;
        }
        Ok(())
    }
}

fn describe(server: &Server, item: &Item, load: u32, start: f64) -> Value {
    let tracks: Vec<Value> = (1..=PARTS)
        .map(|part| {
            json!({
                "trackId": part, "type": "TEXT", "subtype": "SUBTITLES", "name": "Subtitles", "language": "en",
                "trackContentId": server.subtitles_url(load, part), "trackContentType": "text/vtt",
            })
        })
        .collect();
    let mut media = json!({
        "contentId": server.video_url(load),
        "contentType": "video/mp4",
        "streamType": "BUFFERED",
        "metadata": { "metadataType": 0, "title": item.title },
        "tracks": tracks,
        "textTrackStyle": {
            "backgroundColor": "#00000000", "foregroundColor": "#FFFFFFFF",
            "edgeType": "OUTLINE", "edgeColor": "#000000FF", "fontScale": 1.0,
        },
    });
    if item.duration > start {
        media["duration"] = (item.duration - start).into();
    }
    media
}

/// Plays `item`, then whatever `commands` bring, until told to stop or the device goes away.
/// The last update says [`CastState::Ended`].
pub async fn run(
    client: Client,
    mut events: mpsc::Receiver<Event>,
    source: Arc<dyn Source>,
    device: CastDevice,
    item: Item,
    mut commands: mpsc::UnboundedReceiver<Command>,
    updates: mpsc::UnboundedSender<CastStatus>,
) -> anyhow::Result<()> {
    let server = Arc::new(Server::start(source.clone(), client.local, client.peer).await?);
    let (loaded_tx, mut loaded) = mpsc::unbounded_channel();
    let status = CastStatus {
        device,
        session: item.session.clone(),
        state: CastState::Loading,
        position: item.position,
        volume: 1.0,
        muted: false,
    };
    let position = item.position;
    let mut c = Control {
        client: Arc::new(client),
        server,
        source,
        item,
        status,
        load: 0,
        start: 0.0,
        media: None,
        loading: None,
        loaded_tx,
        loaded_at: 0.0,
        part: 1,
        switched: None,
        can_switch: true,
    };
    c.seek(position);
    let _ = c.client.device_status().await;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut told: Option<CastStatus> = None;
    let stopped = loop {
        if told.as_ref() != Some(&c.status) {
            told = Some(c.status.clone());
            let _ = updates.send(c.status.clone());
        }
        let res = tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Open(item)) => {
                    c.status.session = item.session.clone();
                    c.status.state = CastState::Loading;
                    let position = item.position;
                    c.item = item;
                    c.seek(position);
                    Ok(())
                }
                Some(Command::Act(action)) => c.act(action).await,
                Some(Command::Stop) | None => break true,
            },
            Some(l) = loaded.recv() => {
                c.loaded(l);
                Ok(())
            }
            event = events.recv() => match event {
                Some(Event::Media { id, state, idle_reason, time }) if Some(id) == c.media => {
                    if !c.media_status(&state, &idle_reason, time) {
                        break false;
                    }
                    Ok(())
                }
                Some(Event::Media { .. }) => Ok(()),
                Some(Event::Volume { level, muted }) => {
                    (c.status.volume, c.status.muted) = (level, muted);
                    Ok(())
                }
                Some(Event::Closed) | None => break false,
            },
            _ = tick.tick() => {
                let asked = match c.media {
                    Some(id) => c.client.media("GET_STATUS", id).await,
                    None => Ok(()),
                };
                match asked {
                    Ok(()) => c.follow_subtitles().await,
                    e => e,
                }
            }
        };
        if let Err(e) = res {
            tracing::warn!("cast connection: {e:#}");
            break false;
        }
    };
    if let Some(l) = c.loading.take() {
        l.abort();
    }
    if stopped {
        c.client.stop().await;
    }
    c.status.state = CastState::Ended;
    let _ = updates.send(c.status);
    Ok(())
}
