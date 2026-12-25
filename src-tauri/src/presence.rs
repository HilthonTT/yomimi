use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Button, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use yomimi_core::{MediaKind, MediaSummary, Settings};

pub struct Status {
    pub client_id: String,
    pub details: String,
    pub state: String,
    pub image: Option<String>,
    pub url: String,
    pub kind: MediaKind,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

enum Msg {
    Set(Box<Status>),
    Clear,
}

pub struct Presence {
    tx: std::sync::Mutex<Sender<Msg>>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn client_id(settings: &Settings) -> Option<String> {
    let id = settings.discord.client_id.trim();
    let id = if id.is_empty() {
        option_env!("YOMIMI_DISCORD_CLIENT_ID").unwrap_or("")
    } else {
        id
    };
    (settings.discord.enabled && !settings.incognito && !id.is_empty()).then(|| id.to_string())
}

impl Presence {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || run(rx))
            .ok();
        Self {
            tx: std::sync::Mutex::new(tx),
        }
    }

    fn send(&self, msg: Msg) {
        let _ = self.tx.lock().unwrap().send(msg);
    }

    pub fn clear(&self) {
        self.send(Msg::Clear);
    }

    pub fn watching(
        &self,
        settings: &Settings,
        media: &MediaSummary,
        episode: f64,
        position: f64,
        duration: f64,
        paused: bool,
    ) {
        let Some(client_id) = client_id(settings) else {
            return self.clear();
        };
        let total = media
            .episodes
            .map(|n| format!(" of {n}"))
            .unwrap_or_default();
        let ep = yomimi_media::cbz::trim_num(episode);
        let (start, end) = if paused || duration <= 0.0 {
            (None, None)
        } else {
            let start = now_ms() - (position * 1000.0) as i64;
            (Some(start), Some(start + (duration * 1000.0) as i64))
        };
        self.send(Msg::Set(Box::new(Status {
            client_id,
            details: media.title.display(),
            state: if paused {
                format!("Episode {ep}{total} · paused")
            } else {
                format!("Episode {ep}{total}")
            },
            image: media.cover.clone(),
            url: format!("https://anilist.co/anime/{}", media.id),
            kind: MediaKind::Anime,
            start,
            end,
        })));
    }

    pub fn reading(
        &self,
        settings: &Settings,
        media: &MediaSummary,
        chapter: f64,
        page: usize,
        pages: usize,
    ) {
        let Some(client_id) = client_id(settings).filter(|_| settings.discord.show_reading) else {
            return self.clear();
        };
        self.send(Msg::Set(Box::new(Status {
            client_id,
            details: media.title.display(),
            state: format!(
                "Chapter {} · page {} of {pages}",
                yomimi_media::cbz::trim_num(chapter),
                page + 1
            ),
            image: media.cover.clone(),
            url: format!("https://anilist.co/manga/{}", media.id),
            kind: MediaKind::Manga,
            start: None,
            end: None,
        })));
    }
}

fn run(rx: Receiver<Msg>) {
    let mut client: Option<(String, DiscordIpcClient)> = None;
    let mut last_attempt: Option<Instant> = None;
    let mut started: Option<(String, i64)> = None;
    while let Ok(mut msg) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            msg = newer;
        }
        match msg {
            Msg::Clear => {
                started = None;
                if let Some((_, c)) = client.as_mut() {
                    let _ = c.clear_activity();
                }
            }
            Msg::Set(status) => {
                if client
                    .as_ref()
                    .is_some_and(|(id, _)| *id != status.client_id)
                    && let Some((_, mut c)) = client.take()
                {
                    let _ = c.close();
                }
                if client.is_none() {
                    if last_attempt.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
                        continue;
                    }
                    last_attempt = Some(Instant::now());
                    let mut c = DiscordIpcClient::new(&status.client_id);
                    match c.connect() {
                        Ok(()) => client = Some((status.client_id.clone(), c)),
                        Err(e) => {
                            tracing::debug!("discord not reachable: {e}");
                            continue;
                        }
                    }
                }
                let session_start = match &started {
                    Some((key, t)) if *key == status.details => *t,
                    _ => {
                        let t = now_ms();
                        started = Some((status.details.clone(), t));
                        t
                    }
                };
                let mut timestamps = Timestamps::new();
                match (status.start, status.end) {
                    (Some(s), Some(e)) => timestamps = timestamps.start(s).end(e),
                    _ => timestamps = timestamps.start(session_start),
                }
                let mut assets = Assets::new().large_text(status.details.as_str());
                if let Some(img) = status.image.as_deref() {
                    assets = assets.large_image(img);
                }
                let label = if status.kind == MediaKind::Anime {
                    "View anime"
                } else {
                    "View manga"
                };
                let activity = Activity::new()
                    .activity_type(if status.kind == MediaKind::Anime {
                        ActivityType::Watching
                    } else {
                        ActivityType::Playing
                    })
                    .details(status.details.as_str())
                    .state(status.state.as_str())
                    .assets(assets)
                    .timestamps(timestamps)
                    .buttons(vec![Button::new(label, status.url.as_str())]);
                let ok = client
                    .as_mut()
                    .is_some_and(|(_, c)| c.set_activity(activity).is_ok());
                if !ok {
                    client = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incognito_hides_presence() {
        let mut s = Settings::default();
        s.discord.enabled = true;
        s.discord.client_id = "123".into();
        assert_eq!(client_id(&s).as_deref(), Some("123"));
        s.incognito = true;
        assert_eq!(client_id(&s), None);
    }
}
