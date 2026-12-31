use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use anyhow::{Context, bail};
use bytes::Bytes;
use futures::{Stream, StreamExt};
use tokio_util::io::ReaderStream;
use tokio_util::sync::CancellationToken;
use yomimi_core::{PlaybackSession, ProbeInfo, SubtitleTrack};

use crate::pages::PageCache;
use crate::subs::{self, SubtitleStore};
use crate::torrent::TorrentEngine;
use crate::{mkv, transcode};

#[derive(Clone, Debug)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

#[derive(Clone, Debug)]
pub enum Input {
    Torrent {
        id: usize,
        file: usize,
    },
    Url {
        url: String,
        headers: BTreeMap<String, String>,
    },
    File(PathBuf),
}

impl Input {
    /// Refuses inputs that ffmpeg or an external player would read as something other than
    /// a video: links that aren't http or https (`file:`, `concat:`…), and relative paths or
    /// anything starting with `-`, which a player could take as one of its options.
    pub fn check(&self) -> anyhow::Result<()> {
        match self {
            Input::Torrent { .. } => Ok(()),
            Input::Url { url, .. } => {
                let parsed = url::Url::parse(url)
                    .map_err(|e| anyhow::anyhow!("This isn't a valid video link ({e})."))?;
                anyhow::ensure!(
                    matches!(parsed.scheme(), "http" | "https") && !url.starts_with('-'),
                    "yomimi only plays http and https video links, not {}: links.",
                    parsed.scheme()
                );
                Ok(())
            }
            Input::File(p) => {
                anyhow::ensure!(
                    p.is_absolute(),
                    "yomimi can't play {}: the path isn't absolute.",
                    p.display()
                );
                Ok(())
            }
        }
    }
}

pub struct PlaySession {
    pub info: PlaybackSession,
    pub input: Input,
    pub subs: Arc<SubtitleStore>,
    cancel_subs: Arc<AtomicBool>,
    /// The running stream of each viewer. Guests of a watch party share the session.
    streams: Mutex<HashMap<String, CancellationToken>>,
}

pub struct MediaHub {
    pub tools: Tools,
    pub torrents: TorrentEngine,
    pub pages: PageCache,
    pub token: String,
    sessions: RwLock<HashMap<String, Arc<PlaySession>>>,
    encoder: tokio::sync::RwLock<Option<String>>,
    base: OnceLock<String>,
    pub background: RwLock<Option<PathBuf>>,
    /// Folder of the covers the person picked.
    pub covers: RwLock<PathBuf>,
    pub books: RwLock<HashMap<String, PathBuf>>,
}

impl MediaHub {
    pub fn new(tools: Tools, torrents: TorrentEngine, pages: PageCache) -> Self {
        Self {
            tools,
            torrents,
            pages,
            token: uuid::Uuid::new_v4().simple().to_string(),
            sessions: Default::default(),
            encoder: Default::default(),
            base: OnceLock::new(),
            background: Default::default(),
            covers: Default::default(),
            books: Default::default(),
        }
    }

    /// `http://127.0.0.1:{port}/{token}`, or an empty string before the server starts.
    pub fn base(&self) -> &str {
        self.base.get().map(String::as_str).unwrap_or("")
    }

    pub(crate) fn set_base(&self, base: String) {
        let _ = self.base.set(base);
    }

    pub async fn set_encoder(&self, enc: Option<String>) {
        *self.encoder.write().await = enc;
    }

    /// The configured encoder, or the first one that works on this machine.
    pub async fn encoder(&self) -> String {
        if let Some(e) = self.encoder.read().await.clone() {
            return e;
        }
        let mut w = self.encoder.write().await;
        if w.is_none() {
            *w = Some(
                transcode::detect_encoder(&self.tools.ffmpeg)
                    .await
                    .unwrap_or_else(|| "libx264".into()),
            );
        }
        w.clone().unwrap_or_default()
    }

    pub fn torrent_in_use(&self, torrent: usize) -> bool {
        self.sessions
            .read()
            .unwrap()
            .values()
            .any(|s| s.info.torrent_id == Some(torrent))
    }

    pub fn session(&self, id: &str) -> anyhow::Result<Arc<PlaySession>> {
        self.sessions
            .read()
            .unwrap()
            .get(id)
            .cloned()
            .context("playback session not found")
    }

    fn input_url(&self, input: &Input) -> (String, BTreeMap<String, String>) {
        match input {
            Input::Torrent { id, file } => {
                (format!("{}/raw/{id}/{file}", self.base()), BTreeMap::new())
            }
            Input::Url { url, headers } => (url.clone(), headers.clone()),
            Input::File(p) => (p.to_string_lossy().into_owned(), BTreeMap::new()),
        }
    }

    pub async fn open(
        &self,
        input: Input,
        title: String,
        media_id: Option<i64>,
        episode: Option<f64>,
        resume_at: Option<f64>,
    ) -> anyhow::Result<PlaybackSession> {
        input.check()?;
        let (url, headers) = self.input_url(&input);
        let probe: ProbeInfo = transcode::probe(&self.tools.ffprobe, &url, &headers).await?;
        if probe.video_codec.is_none() {
            bail!(
                "This file has no video track. It may be audio only or not a video; choose another file or release."
            );
        }
        let encoder = if probe.copy_video {
            "copy".to_string()
        } else {
            self.encoder().await
        };
        let id = uuid::Uuid::new_v4().simple().to_string();
        let subs = Arc::new(SubtitleStore::default());
        let cancel_subs = Arc::new(AtomicBool::new(false));
        self.spawn_subtitles(&input, &url, subs.clone(), cancel_subs.clone())
            .await;

        let info = PlaybackSession {
            play_url: format!("{}/play/{id}", self.base()),
            subs_url: format!("{}/subs/{id}", self.base()),
            id: id.clone(),
            title,
            media_id,
            episode,
            torrent_id: match input {
                Input::Torrent { id, .. } => Some(id),
                _ => None,
            },
            torrent_file: match input {
                Input::Torrent { file, .. } => Some(file),
                _ => None,
            },
            probe,
            resume_at,
            encoder,
            external: None,
            playlist: None,
            party: false,
        };
        let session = Arc::new(PlaySession {
            info: info.clone(),
            input,
            subs,
            cancel_subs,
            streams: Default::default(),
        });
        self.sessions.write().unwrap().insert(id, session);
        Ok(info)
    }

    async fn spawn_subtitles(
        &self,
        input: &Input,
        url: &str,
        store: Arc<SubtitleStore>,
        cancel: Arc<AtomicBool>,
    ) {
        let is_mkv = |s: &str| {
            let s = s.to_ascii_lowercase();
            s.ends_with(".mkv") || s.ends_with(".mka") || s.ends_with(".webm")
        };
        let run = move |res: anyhow::Result<()>| {
            if let Err(e) = res {
                tracing::debug!("subtitle extraction stopped: {e:#}");
            }
        };
        match input {
            Input::Torrent { id, file } => {
                let Ok(stream) = self.torrents.stream(*id, *file).await else {
                    store.set_complete();
                    return;
                };
                let bridge = tokio_util::io::SyncIoBridge::new(stream);
                tokio::task::spawn_blocking(move || run(mkv::extract(bridge, &store, &cancel)));
            }
            Input::File(path) if is_mkv(&path.to_string_lossy()) => {
                let path = path.clone();
                tokio::task::spawn_blocking(move || {
                    run(std::fs::File::open(&path)
                        .map_err(Into::into)
                        .and_then(|f| mkv::extract(f, &store, &cancel)))
                });
            }
            Input::Url { url: u, headers } if is_mkv(u.split(['?', '#']).next().unwrap_or(u)) => {
                let reader = crate::http_reader::HttpReader::new(
                    self.pages.http().clone(),
                    u.clone(),
                    headers.clone(),
                    tokio::runtime::Handle::current(),
                );
                tokio::task::spawn_blocking(move || run(mkv::extract(reader, &store, &cancel)));
            }
            _ => {
                let _ = url;
                store.set_complete();
            }
        }
    }

    pub fn close(&self, id: &str) {
        if let Some(s) = self.sessions.write().unwrap().remove(id) {
            s.cancel_subs.store(true, Ordering::Relaxed);
            for (_, t) in s.streams.lock().unwrap().drain() {
                t.cancel();
            }
        }
    }

    pub fn close_all(&self) {
        let ids: Vec<String> = self.sessions.read().unwrap().keys().cloned().collect();
        for id in ids {
            self.close(&id);
        }
    }

    /// Where playback will really start for a seek to `t` (a keyframe when copying video).
    pub async fn seek_start(&self, id: &str, t: f64) -> anyhow::Result<f64> {
        let s = self.session(id)?;
        if !s.info.probe.copy_video || t <= 0.0 {
            return Ok(t.max(0.0));
        }
        let (url, headers) = self.input_url(&s.input);
        Ok(transcode::keyframe_before(&self.tools.ffprobe, &url, &headers, t).await)
    }

    /// Spawns ffmpeg for `t` and returns its fMP4 output. The viewer's previous stream of the
    /// same session is cancelled, which kills its ffmpeg. Without a viewer, all of them are.
    pub async fn play(
        &self,
        id: &str,
        viewer: Option<&str>,
        t: f64,
        audio: usize,
    ) -> anyhow::Result<impl Stream<Item = std::io::Result<Bytes>> + Send + 'static> {
        let s = self.session(id)?;
        let token = CancellationToken::new();
        {
            let mut streams = s.streams.lock().unwrap();
            streams.retain(|v, old| {
                let replaced = viewer.is_none_or(|viewer| viewer == v);
                if replaced {
                    old.cancel();
                }
                !replaced
            });
            streams.insert(viewer.unwrap_or_default().to_string(), token.clone());
        }
        let (url, headers) = self.input_url(&s.input);
        let encoder = s.info.encoder.clone();
        let args = transcode::ffmpeg_args(&transcode::PlayArgs {
            input: &url,
            headers: &headers,
            start: t,
            copy_video: s.info.probe.copy_video,
            encoder: &encoder,
            audio,
        });
        let mut child = transcode::command(&self.tools.ffmpeg)
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .context("failed to start ffmpeg")?;
        let stdout = child.stdout.take().context("ffmpeg has no stdout")?;
        if let Some(mut err) = child.stderr.take() {
            tokio::spawn(async move {
                use tokio::io::AsyncReadExt;
                let mut buf = String::new();
                let _ = err.read_to_string(&mut buf).await;
                if !buf.trim().is_empty() {
                    tracing::warn!("ffmpeg: {}", buf.trim());
                }
            });
        }
        // The child is killed when the stream is dropped (client gone) or cancelled (seek).
        let guard = child;
        let stream = ReaderStream::with_capacity(stdout, 256 * 1024)
            .take_until(token.cancelled_owned())
            .map(move |chunk| {
                let _keep_alive = &guard;
                chunk
            });
        Ok(stream)
    }

    /// Adds an external `.ass`/`.srt`/`.vtt` file as a new subtitle track.
    pub fn add_external_subs(
        &self,
        id: &str,
        name: &str,
        content: &str,
    ) -> anyhow::Result<SubtitleTrack> {
        let s = self.session(id)?;
        let lower = name.to_ascii_lowercase();
        let ass = if lower.ends_with(".ass") || lower.ends_with(".ssa") {
            content.to_string()
        } else {
            subs::srt_to_ass(content)
        };
        let (header, events) = subs::split_ass(&ass);
        let track_id = 10_000 + s.subs.snapshot(None, 0).tracks.len() as u64;
        let info = SubtitleTrack {
            id: track_id,
            codec: "ass".into(),
            language: None,
            title: Some(name.to_string()),
            default: false,
            forced: false,
        };
        s.subs.add_track(info.clone(), header);
        for (i, line) in events.into_iter().enumerate() {
            s.subs.push_event(track_id, i.to_string(), line);
        }
        Ok(info)
    }
}

#[cfg(test)]
mod tests {
    use super::Input;

    fn url(u: &str) -> Input {
        Input::Url {
            url: u.into(),
            headers: Default::default(),
        }
    }

    #[test]
    fn only_plays_safe_inputs() {
        assert!(url("https://cdn.example.com/a.mkv").check().is_ok());
        assert!(url("http://127.0.0.1:1234/raw/0/1").check().is_ok());
        for bad in [
            "file:///etc/passwd",
            "concat:a.mkv|b.mkv",
            "--sout=#file{dst=x}",
            "/play",
            "javascript:x",
            "subfile:,start,0,end,1,:/x",
        ] {
            assert!(url(bad).check().is_err(), "{bad}");
        }
        let abs = std::env::temp_dir().join("a.mkv");
        assert!(Input::File(abs).check().is_ok());
        assert!(Input::File("-x.mkv".into()).check().is_err());
        assert!(Input::File("relative/a.mkv".into()).check().is_err());
        assert!(Input::Torrent { id: 0, file: 0 }.check().is_ok());
    }
}
