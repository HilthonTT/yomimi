use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use bytes::Bytes;
use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListenerOptions, Magnet, ManagedTorrent,
    Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState, torrent_from_bytes,
};
use yomimi_core::{TorrentFile, TorrentStatus};

pub type Handle = Arc<ManagedTorrent>;

const RESOLVE_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_TORRENT_BYTES: usize = 16 * 1024 * 1024;
const RESOLVED_CACHE: usize = 32;
const SPACE_MARGIN: u64 = 512 * 1024 * 1024;

pub fn is_video(name: &str) -> bool {
    yomimi_core::is_video_name(name)
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub len: u64,
    pub padding: bool,
}

impl FileEntry {
    pub fn new(name: impl Into<String>, len: u64) -> Self {
        Self {
            name: name.into(),
            len,
            padding: false,
        }
    }

    fn is_playable(&self) -> bool {
        !self.padding && is_video(&self.name)
    }
}

#[derive(Clone)]
pub struct TorrentEngine {
    pub session: Arc<Session>,
    pub dir: PathBuf,
    http: reqwest::Client,
    resolved: Arc<Mutex<HashMap<String, Bytes>>>,
    /// Files that were watched to the end, by info hash.
    watched: Arc<Mutex<HashMap<String, HashSet<usize>>>>,
}

pub struct Added {
    pub handle: Handle,
    pub file: usize,
    pub file_name: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Want<'a> {
    pub hint: Option<&'a str>,
    pub episode: Option<f64>,
    pub season: Option<u32>,
}

enum Source {
    Link(String),
    File(Bytes, TorrentIdOrHash),
}

impl Source {
    fn known_hash(&self) -> Option<TorrentIdOrHash> {
        match self {
            Source::Link(url) => Magnet::parse(url)
                .ok()?
                .as_id20()
                .map(TorrentIdOrHash::Hash),
            Source::File(_, hash) => Some(*hash),
        }
    }

    fn into_add(self) -> AddTorrent<'static> {
        match self {
            Source::Link(url) => AddTorrent::from_url(url),
            Source::File(bytes, _) => AddTorrent::from_bytes(bytes),
        }
    }
}

enum Resolved {
    Managed(Handle),
    Listed {
        files: Vec<FileEntry>,
        bytes: Bytes,
        peers: Vec<SocketAddr>,
    },
}

/// How many files can be read at once, by the player, ffmpeg, subtitles and other devices.
const STREAMS: usize = 64;

/// Where other peers connect to: the first free port of a fixed range, so a router or firewall can
/// be set up for it. The system chooses when they're all taken.
fn listen_addr(ip: IpAddr) -> SocketAddr {
    let port = (42_070..42_090).find(|port| TcpListener::bind((ip, *port)).is_ok());
    (ip, port.unwrap_or(0)).into()
}

impl TorrentEngine {
    pub async fn new(
        dir: PathBuf,
        state_dir: PathBuf,
        http: reqwest::Client,
    ) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        std::fs::create_dir_all(&state_dir)?;
        // The IPv6 address takes IPv4 connections too, but it can be turned off, as in some containers.
        let ipv6 = IpAddr::from(Ipv6Addr::UNSPECIFIED);
        let ipv4_only = TcpListener::bind((ipv6, 0)).is_err();
        let ip = if ipv4_only {
            Ipv4Addr::UNSPECIFIED.into()
        } else {
            ipv6
        };
        let session = Session::new_with_opts(
            dir.clone(),
            SessionOptions {
                fastresume: true,
                persistence: Some(SessionPersistenceConfig::Json {
                    folder: Some(state_dir),
                }),
                listen: Some(ListenerOptions {
                    listen_addr: listen_addr(ip),
                    enable_upnp_port_forwarding: true,
                    ipv4_only,
                    ..Default::default()
                }),
                ipv4_only,
                // Every open video stream takes one of these until it closes.
                runtime_worker_threads: Some(STREAMS),
                ..Default::default()
            },
        )
        .await
        .context("starting torrent session")?;
        Ok(Self {
            session,
            dir,
            http,
            resolved: Default::default(),
            watched: Default::default(),
        })
    }

    pub fn set_limits(&self, upload_kbps: Option<u32>, download_kbps: Option<u32>) {
        let bps = |k: Option<u32>| k.and_then(|k| NonZeroU32::new(k.saturating_mul(1024)));
        self.session.ratelimits.set_upload_bps(bps(upload_kbps));
        self.session.ratelimits.set_download_bps(bps(download_kbps));
    }

    pub async fn files(&self, url: &str) -> anyhow::Result<Vec<FileEntry>> {
        let files = match self.resolve(url).await? {
            Resolved::Managed(handle) => file_entries(&handle)?,
            Resolved::Listed { files, .. } => files,
        };
        let mut playable: Vec<FileEntry> =
            files.into_iter().filter(FileEntry::is_playable).collect();
        if playable.is_empty() {
            bail!("No video file found in this torrent.");
        }
        playable.sort_by_key(|f| f.name.to_lowercase());
        Ok(playable)
    }

    pub async fn add(&self, url: &str, want: Want<'_>) -> anyhow::Result<Added> {
        let (files, bytes, peers) = match self.resolve(url).await? {
            Resolved::Managed(handle) => return self.reuse(handle, want).await,
            Resolved::Listed {
                files,
                bytes,
                peers,
            } => (files, bytes, peers),
        };
        let file = pick_file(&files, want)?;
        self.ensure_space(&self.dir, files[file].len)?;
        let res = self
            .session
            .add_torrent(
                AddTorrent::TorrentFileBytes(bytes),
                Some(AddTorrentOptions {
                    only_files: Some(vec![file]),
                    initial_peers: Some(peers),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await?;
        let handle = match res {
            AddTorrentResponse::Added(_, handle) => handle,
            AddTorrentResponse::AlreadyManaged(_, handle) => return self.reuse(handle, want).await,
            AddTorrentResponse::ListOnly(_) => bail!("Couldn't add this torrent. Try again."),
        };
        self.forget(url);
        handle.wait_until_initialized().await?;
        Ok(Added {
            file_name: files[file].name.clone(),
            handle,
            file,
        })
    }

    async fn resolve(&self, url: &str) -> anyhow::Result<Resolved> {
        let cached = self.resolved.lock().unwrap().get(url).cloned();
        let source = match cached {
            Some(bytes) => {
                let hash = torrent_info_hash(&bytes)?;
                Source::File(bytes, hash)
            }
            None if is_http(url) => self.fetch_torrent(url).await?,
            None => Source::Link(url.trim().to_string()),
        };
        if let Some(handle) = source.known_hash().and_then(|hash| self.session.get(hash)) {
            return Ok(Resolved::Managed(handle));
        }
        let listed = tokio::time::timeout(
            RESOLVE_TIMEOUT,
            self.session.add_torrent(source.into_add(), Some(AddTorrentOptions { list_only: true, ..Default::default() })),
        )
        .await
        .context("Couldn't get this torrent's file list within 90 seconds. It probably has no seeders right now; try a release with more seeders")??;
        let AddTorrentResponse::ListOnly(list) = listed else {
            bail!("Couldn't add this torrent. Try again.")
        };
        if let Some(handle) = self.session.get(TorrentIdOrHash::Hash(list.info_hash)) {
            return Ok(Resolved::Managed(handle));
        }
        let files = list
            .info
            .iter_file_details()
            .map(|f| FileEntry {
                name: f.filename.to_string(),
                len: f.len,
                padding: f.attrs().padding,
            })
            .collect();
        let mut cache = self.resolved.lock().unwrap();
        if cache.len() >= RESOLVED_CACHE {
            cache.clear();
        }
        cache.insert(url.to_string(), list.torrent_bytes.clone());
        Ok(Resolved::Listed {
            files,
            bytes: list.torrent_bytes,
            peers: list.seen_peers,
        })
    }

    fn forget(&self, url: &str) {
        self.resolved.lock().unwrap().remove(url);
    }

    async fn reuse(&self, handle: Handle, want: Want<'_>) -> anyhow::Result<Added> {
        let handle = self.ready(handle).await?;
        let files = file_entries(&handle)?;
        let file = pick_file(&files, want)?;
        let handle = self.want(handle, file).await?;
        Ok(Added {
            file_name: files[file].name.clone(),
            handle,
            file,
        })
    }

    pub async fn select(&self, id: usize, file: usize) -> anyhow::Result<Handle> {
        let handle = self.ready(self.get(id)?).await?;
        self.want(handle, file).await
    }

    async fn ready(&self, handle: Handle) -> anyhow::Result<Handle> {
        if matches!(handle.stats().state, TorrentStatsState::Error) {
            self.session.unpause(&handle).await?;
        }
        handle.wait_until_initialized().await?;
        Ok(self.repair(&handle).await?.unwrap_or(handle))
    }

    async fn want(&self, handle: Handle, file: usize) -> anyhow::Result<Handle> {
        if let Some(only) = handle.only_files()
            && !only.contains(&file)
        {
            let len = handle
                .with_metadata(|m| m.file_infos.get(file).map(|f| f.len))?
                .context("file not found")?;
            let done = handle.stats().file_progress.get(file).copied().unwrap_or(0);
            self.ensure_space(&self.folder(&handle)?, len.saturating_sub(done))?;
            let mut only: HashSet<usize> = only.into_iter().collect();
            only.insert(file);
            self.session.update_only_files(&handle, &only).await?;
        }
        if matches!(handle.stats().state, TorrentStatsState::Paused) {
            self.session.unpause(&handle).await?;
        }
        Ok(handle)
    }

    fn ensure_space(&self, dir: &Path, needed: u64) -> anyhow::Result<()> {
        let Ok(free) = fs4::available_space(dir) else {
            return Ok(());
        };
        if free < needed.saturating_add(SPACE_MARGIN) {
            bail!(
                "Not enough disk space: this needs {} but only {} is free in {}.",
                fmt_size(needed),
                fmt_size(free),
                dir.display()
            );
        }
        Ok(())
    }

    fn missing_files(&self, handle: &Handle) -> Vec<usize> {
        let progress = handle.stats().file_progress;
        let (Ok(files), Ok(folder)) = (file_entries(handle), self.folder(handle)) else {
            return Vec::new();
        };
        let only = handle.only_files();
        files
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                !f.padding
                    && f.len > 0
                    && only.as_ref().is_none_or(|o| o.contains(i))
                    && progress.get(*i).copied() == Some(f.len)
                    && !folder.join(&f.name).exists()
            })
            .map(|(i, _)| i)
            .collect()
    }

    async fn repair(&self, handle: &Handle) -> anyhow::Result<Option<Handle>> {
        if self.missing_files(handle).is_empty() {
            return Ok(None);
        }
        tracing::info!("re-downloading missing files of torrent {}", handle.id());
        let bytes = handle.with_metadata(|m| m.torrent_bytes.clone())?;
        let only = handle.only_files();
        // A folder that's gone for good, like on a drive that was unplugged, is replaced by the current one.
        let folder = self.folder(handle)?;
        let output_folder = std::fs::create_dir_all(&folder)
            .is_ok()
            .then(|| folder.to_string_lossy().into_owned());
        self.session
            .delete(TorrentIdOrHash::Id(handle.id()), false)
            .await?;
        let res = self
            .session
            .add_torrent(
                AddTorrent::TorrentFileBytes(bytes),
                Some(AddTorrentOptions {
                    only_files: only,
                    overwrite: true,
                    output_folder,
                    ..Default::default()
                }),
            )
            .await?;
        let fresh = res.into_handle().context("torrent was not added back")?;
        fresh.wait_until_initialized().await?;
        Ok(Some(fresh))
    }

    async fn fetch_torrent(&self, url: &str) -> anyhow::Result<Source> {
        let mut res = match self
            .http
            .get(url)
            .timeout(Duration::from_secs(30))
            .send()
            .await
        {
            Ok(res) => res,
            Err(e) => match e.url().filter(|u| u.scheme() == "magnet") {
                Some(magnet) => return Ok(Source::Link(magnet.to_string())),
                None => return Err(e).context("couldn't download the .torrent file"),
            },
        };
        let status = res.status();
        if !status.is_success() {
            bail!("downloading the .torrent file failed: {status}");
        }
        if res
            .content_length()
            .is_some_and(|n| n > MAX_TORRENT_BYTES as u64)
        {
            bail!("the link returned a file too large to be a .torrent");
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = res
            .chunk()
            .await
            .context("couldn't download the .torrent file")?
        {
            if bytes.len() + chunk.len() > MAX_TORRENT_BYTES {
                bail!("the link returned a file too large to be a .torrent");
            }
            bytes.extend_from_slice(&chunk);
        }
        let hash = torrent_info_hash(&bytes).context(
            "the link didn't return a .torrent file (the site may have shown a web page instead)",
        )?;
        Ok(Source::File(bytes.into(), hash))
    }

    pub fn get(&self, id: usize) -> anyhow::Result<Handle> {
        self.session
            .get(TorrentIdOrHash::Id(id))
            .context("torrent not found")
    }

    pub async fn stream(
        &self,
        id: usize,
        file: usize,
    ) -> anyhow::Result<impl tokio::io::AsyncRead + tokio::io::AsyncSeek + Unpin + Send + 'static>
    {
        self.get(id)?.stream(file).await
    }

    pub fn local_path(&self, id: usize, file: usize) -> anyhow::Result<PathBuf> {
        self.path_of(&self.get(id)?, file)
    }

    fn path_of(&self, handle: &Handle, file: usize) -> anyhow::Result<PathBuf> {
        let rel = handle
            .with_metadata(|m| m.file_infos.get(file).map(|f| f.relative_filename.clone()))?;
        Ok(self.folder(handle)?.join(rel.context("file not found")?))
    }

    /// Where this torrent's files are. It stays the same when the download folder is changed.
    fn folder(&self, handle: &Handle) -> anyhow::Result<PathBuf> {
        let details = librqbit::Api::new(self.session.clone(), None)
            .api_torrent_details(TorrentIdOrHash::Id(handle.id()))?;
        Ok(details.output_folder.into())
    }

    pub fn list(&self) -> Vec<TorrentStatus> {
        self.handles()
            .iter()
            .map(|h| {
                let mut s = status(h);
                if s.error.is_none() && !self.missing_files(h).is_empty() {
                    s.error = Some(MISSING_FILES.into());
                }
                s
            })
            .collect()
    }

    fn handles(&self) -> Vec<Handle> {
        self.session
            .with_torrents(|it| it.map(|(_, h)| h.clone()).collect())
    }

    pub async fn pause(&self, id: usize) -> anyhow::Result<()> {
        self.session.pause(&self.get(id)?).await
    }

    pub async fn resume(&self, id: usize) -> anyhow::Result<()> {
        let handle = self.get(id)?;
        if !matches!(handle.stats().state, TorrentStatsState::Initializing { .. })
            && self.repair(&handle).await?.is_some()
        {
            return Ok(());
        }
        self.session.unpause(&handle).await
    }

    /// Notes that `file` was watched to the end, and deletes the torrent with its files once that's
    /// true for every video chosen from it. Episodes that are still to be watched keep it.
    pub async fn finish(&self, id: usize, file: usize, in_use: bool) -> anyhow::Result<()> {
        let handle = self.get(id)?;
        let only = handle.only_files();
        let chosen: Vec<usize> = file_entries(&handle)?
            .iter()
            .enumerate()
            .filter(|(i, f)| f.is_playable() && only.as_ref().is_none_or(|o| o.contains(i)))
            .map(|(i, _)| i)
            .collect();
        let done = {
            let mut all = self.watched.lock().unwrap();
            let watched = all.entry(handle.info_hash().as_string()).or_default();
            watched.insert(file);
            chosen.iter().all(|i| watched.contains(i))
        };
        if done && !in_use {
            self.remove(id, true).await?;
        }
        Ok(())
    }

    pub async fn remove(&self, id: usize, delete_files: bool) -> anyhow::Result<()> {
        if let Ok(handle) = self.get(id) {
            self.watched
                .lock()
                .unwrap()
                .remove(&handle.info_hash().as_string());
        }
        self.session
            .delete(TorrentIdOrHash::Id(id), delete_files)
            .await
    }

    /// Pauses every running torrent except those `in_use` and adds what it paused to `held`, so
    /// `release` can start them again. True when some couldn't be paused yet.
    pub async fn hold(&self, held: &mut Vec<String>, in_use: impl Fn(usize) -> bool) -> bool {
        let mut waiting = false;
        for h in self.handles() {
            if h.is_paused() || in_use(h.id()) {
                continue;
            }
            match h.stats().state {
                // A torrent that's being checked can't be paused until that's done.
                TorrentStatsState::Initializing { .. } => waiting = true,
                TorrentStatsState::Live => match self.session.pause(&h).await {
                    Ok(()) => {
                        let hash = h.info_hash().as_string();
                        if !held.contains(&hash) {
                            held.push(hash);
                        }
                    }
                    Err(e) => tracing::warn!("couldn't pause torrent {}: {e:#}", h.id()),
                },
                TorrentStatsState::Paused | TorrentStatsState::Error => {}
            }
        }
        waiting
    }

    /// Resumes what `hold` paused. Only torrents that are still being checked stay in `held`.
    pub async fn release(&self, held: &mut Vec<String>) {
        let handles = self.handles();
        let mut waiting = vec![];
        for hash in held.drain(..) {
            let Some(h) = handles.iter().find(|h| h.info_hash().as_string() == hash) else {
                continue;
            };
            match h.stats().state {
                TorrentStatsState::Initializing { .. } => waiting.push(hash),
                TorrentStatsState::Paused => {
                    if let Err(e) = self.resume(h.id()).await {
                        tracing::warn!("couldn't resume torrent {}: {e:#}", h.id());
                    }
                }
                TorrentStatsState::Live | TorrentStatsState::Error => {}
            }
        }
        *held = waiting;
    }

    /// A torrent whose `file` can be played from disk, without starting the torrent.
    pub async fn downloaded(&self, id: usize, file: usize) -> anyhow::Result<Handle> {
        let handle = self.get(id)?;
        handle.wait_until_initialized().await?;
        let size = handle
            .with_metadata(|m| m.file_infos.get(file).map(|f| f.len))?
            .context("file not found")?;
        let done = handle.stats().file_progress.get(file).copied().unwrap_or(0);
        if done < size || !self.path_of(&handle, file)?.exists() {
            bail!("This file isn't fully downloaded and offline mode is on.");
        }
        Ok(handle)
    }

    pub async fn pause_finished(&self, min_ratio: Option<f64>) {
        for h in self.handles() {
            let s = h.stats();
            let reached = min_ratio.is_none_or(|r| {
                s.total_bytes > 0 && s.uploaded_bytes as f64 >= r * s.total_bytes as f64
            });
            if s.finished
                && reached
                && matches!(s.state, TorrentStatsState::Live)
                && let Err(e) = self.session.pause(&h).await
            {
                tracing::warn!("couldn't pause finished torrent {}: {e:#}", h.id());
            }
        }
    }
}

const MISSING_FILES: &str =
    "Downloaded files are missing from disk. Resume or play to download them again.";

fn fmt_size(bytes: u64) -> String {
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gib >= 1.0 {
        format!("{gib:.1} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn is_http(url: &str) -> bool {
    let u = url.trim_start().to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

fn torrent_info_hash(bytes: &[u8]) -> anyhow::Result<TorrentIdOrHash> {
    if bytes.first() != Some(&b'd') {
        bail!("not a bencoded dictionary");
    }
    Ok(TorrentIdOrHash::Hash(torrent_from_bytes(bytes)?.info_hash))
}

pub fn file_entries(h: &Handle) -> anyhow::Result<Vec<FileEntry>> {
    h.with_metadata(|m| {
        m.file_infos
            .iter()
            .map(|f| FileEntry {
                name: f.relative_filename.to_string_lossy().into_owned(),
                len: f.len,
                padding: f.attrs.padding,
            })
            .collect()
    })
}

fn state_name(state: &TorrentStatsState) -> &'static str {
    match state {
        TorrentStatsState::Initializing { .. } => "initializing",
        TorrentStatsState::Live => "live",
        TorrentStatsState::Paused => "paused",
        TorrentStatsState::Error => "error",
    }
}

pub fn status(h: &Handle) -> TorrentStatus {
    let s = h.stats();
    let files = file_entries(h).unwrap_or_default();
    let only = h.only_files();
    let live = s.live.as_ref();
    TorrentStatus {
        id: h.id(),
        info_hash: h.info_hash().as_string(),
        name: h.name().unwrap_or_else(|| "Resolving…".into()),
        state: state_name(&s.state).to_string(),
        progress_bytes: s.progress_bytes,
        total_bytes: s.total_bytes,
        uploaded_bytes: s.uploaded_bytes,
        down_mbps: live.map(|l| l.download_speed.mbps).unwrap_or(0.0),
        up_mbps: live.map(|l| l.upload_speed.mbps).unwrap_or(0.0),
        peers: live
            .map(|l| l.snapshot.peer_stats.live as usize)
            .unwrap_or(0),
        finished: s.finished,
        error: s.error,
        files: files
            .into_iter()
            .enumerate()
            .filter(|(_, f)| !f.padding)
            .map(|(index, f)| TorrentFile {
                index,
                is_video: is_video(&f.name),
                selected: only.as_ref().is_none_or(|o| o.contains(&index)),
                progress: s.file_progress.get(index).copied().unwrap_or(0),
                size: f.len,
                name: f.name,
            })
            .collect(),
        media_id: None,
        episode: None,
    }
}

pub fn pick_file(files: &[FileEntry], want: Want<'_>) -> anyhow::Result<usize> {
    let videos: Vec<usize> = (0..files.len())
        .filter(|&i| files[i].is_playable())
        .collect();
    let largest = |set: &[usize]| set.iter().copied().max_by_key(|&i| files[i].len);
    if videos.is_empty() {
        bail!("No video file found in this torrent.");
    }
    if let Some(h) = want.hint.map(str::trim).filter(|h| !h.is_empty()) {
        let h = h.to_lowercase();
        let exact = videos.iter().find(|&&i| files[i].name.to_lowercase() == h);
        if let Some(&i) = exact.or_else(|| {
            videos
                .iter()
                .find(|&&i| files[i].name.to_lowercase().contains(&h))
        }) {
            return Ok(i);
        }
    }
    let main: Vec<usize> = videos
        .iter()
        .copied()
        .filter(|&i| !is_extra(&files[i].name))
        .collect();
    let main = if main.is_empty() { videos } else { main };
    let Some(ep) = want.episode.filter(|_| main.len() > 1) else {
        return largest(&main).context("No video file found in this torrent.");
    };
    let mut numbered: Vec<(usize, Option<u32>, f64)> = main
        .iter()
        .filter_map(|&i| {
            episode_in_name(&files[i].name).map(|n| (i, season_in_name(&files[i].name), n))
        })
        .collect();
    if numbered.is_empty() {
        return largest(&main).context("No video file found in this torrent.");
    }
    if let Some(season) = want.season
        && numbered.iter().any(|n| n.1 == Some(season))
    {
        numbered.retain(|n| n.1 == Some(season));
    }
    let matching = |n: f64| numbered.iter().filter(|e| e.2 == n).collect::<Vec<_>>();
    let found = matching(ep);
    match found.as_slice() {
        [one] => return Ok(one.0),
        [] => {}
        many => {
            let season = want.season.unwrap_or(1);
            let in_season: Vec<_> = many.iter().filter(|e| e.1 == Some(season)).collect();
            if let [one] = in_season.as_slice() {
                return Ok(one.0);
            }
            bail!(
                "Episode {} matches {} files in this torrent, so it's not clear which one to play. Choose the file yourself.",
                crate::cbz::trim_num(ep),
                many.len()
            );
        }
    }
    let first = numbered
        .iter()
        .map(|e| e.2)
        .filter(|e| e.fract() == 0.0)
        .fold(f64::INFINITY, f64::min);
    if first.is_finite()
        && first > 1.0
        && let [one] = matching(first + ep - 1.0).as_slice()
    {
        return Ok(one.0);
    }
    let last = numbered
        .iter()
        .map(|e| e.2)
        .fold(f64::NEG_INFINITY, f64::max);
    let lowest = numbered.iter().map(|e| e.2).fold(f64::INFINITY, f64::min);
    bail!(
        "Episode {} isn't in this torrent (it has episodes {}–{}). Choose the file yourself.",
        crate::cbz::trim_num(ep),
        crate::cbz::trim_num(lowest),
        crate::cbz::trim_num(last)
    )
}

/// The episode in `file`, for a torrent that was added to play episode `tag`. A pack holds other
/// episodes too, so those are counted from the file `tag` is in: a pack can number them another way.
pub fn episode_of_file(
    files: &[FileEntry],
    file: usize,
    tag: Option<f64>,
    season: Option<u32>,
) -> Option<f64> {
    if files.iter().filter(|f| f.is_playable()).count() < 2 {
        return tag;
    }
    let name = &files.get(file)?.name;
    let own = episode_in_name(name).filter(|_| !is_extra(name));
    let Some(tag) = tag else { return own };
    let want = Want {
        episode: Some(tag),
        season,
        ..Default::default()
    };
    let Ok(tagged) = pick_file(files, want) else {
        return own;
    };
    if tagged == file {
        return Some(tag);
    }
    let tagged = &files[tagged].name;
    if season_in_name(tagged) != season_in_name(name) {
        return None;
    }
    let episode = tag + own? - episode_in_name(tagged)?;
    (episode >= 0.0).then_some(episode)
}

pub fn season_in_name(name: &str) -> Option<u32> {
    let lower = name.to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    for (i, t) in tokens.iter().enumerate() {
        if let Some(rest) = t.strip_prefix('s') {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let after = &rest[digits.len()..];
            if (1..=2).contains(&digits.len()) && (after.is_empty() || after.starts_with('e')) {
                return digits.parse().ok();
            }
        }
        if *t == "season"
            && let Some(n) = tokens.get(i + 1).and_then(|n| n.parse().ok())
        {
            return Some(n);
        }
        if tokens.get(i + 1) == Some(&"season")
            && let Some(n) = ["st", "nd", "rd", "th"]
                .iter()
                .find_map(|s| t.strip_suffix(s))
                .and_then(|n| n.parse().ok())
        {
            return Some(n);
        }
    }
    None
}

const EXTRA_WORDS: &[&str] = &[
    "nc",
    "ncop",
    "nced",
    "creditless",
    "extra",
    "extras",
    "special",
    "specials",
    "bonus",
    "menu",
    "menus",
    "trailer",
    "trailers",
    "pv",
    "cm",
    "preview",
    "previews",
    "sp",
    "sample",
    "samples",
];

fn is_extra(name: &str) -> bool {
    name.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| {
            let word = t.trim_end_matches(|c: char| c.is_ascii_digit());
            !word.is_empty() && EXTRA_WORDS.contains(&word)
        })
}

const AUDIO_WORDS: &[&str] = &[
    "aac", "ac3", "eac3", "dd", "ddp", "dts", "flac", "opus", "truehd", "atmos", "mp3",
];

pub fn episode_in_name(name: &str) -> Option<f64> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base);
    let mut clean = String::new();
    let mut depth = 0;
    for c in stem.chars() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = (depth - 1).max(0),
            _ if depth == 0 => clean.push(c),
            _ => {}
        }
    }
    let lower = clean.to_lowercase();
    for (i, _) in lower
        .match_indices('e')
        .filter(|&(i, _)| i > 0 && lower.as_bytes()[i - 1].is_ascii_digit())
    {
        let digits: String = lower[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return digits.parse().ok();
        }
    }
    // "Show - 05 - 100 Years": a number on its own between dashes comes before one in the title.
    let alone = lower.split(" - ").skip(1).find_map(|part| {
        let n = part.trim().split('v').next()?;
        let year = n.len() == 4 && (n.starts_with("19") || n.starts_with("20"));
        (is_number(n) && !year).then(|| n.parse::<f64>().ok())?
    });
    if alone.is_some() {
        return alone;
    }
    let tokens: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .flat_map(split_dotted)
        .filter(|t| !t.is_empty())
        .collect();
    (0..tokens.len()).rev().find_map(|i| {
        if i > 0 && AUDIO_WORDS.contains(&tokens[i - 1]) {
            return None;
        }
        // "H.264" is split into "h" and "264".
        if i > 0 && matches!(tokens[i - 1], "h" | "x") && matches!(tokens[i], "264" | "265" | "266")
        {
            return None;
        }
        if tokens.get(i + 1).is_some_and(|n| n.starts_with("bit")) {
            return None;
        }
        let t = tokens[i];
        if let Some((season, ep)) = t.split_once('x')
            && (1..=2).contains(&season.len())
            && (1..=3).contains(&ep.len())
            && is_number(season)
            && is_number(ep)
        {
            return ep.parse().ok();
        }
        let t = t
            .strip_prefix("ep")
            .or_else(|| t.strip_prefix('e'))
            .unwrap_or(t);
        let t = t.split('v').next().unwrap_or(t);
        let looks_like_year = t.len() == 4 && (t.starts_with("19") || t.starts_with("20"));
        let is_res = matches!(t, "480" | "720" | "1080" | "2160");
        if !is_number(t) || looks_like_year || is_res {
            return None;
        }
        t.parse::<f64>().ok().filter(|n| *n < 5000.0)
    })
}

fn split_dotted(t: &str) -> Vec<&str> {
    let b = t.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, _) in t.match_indices('.') {
        let next = t[i + 1..].split('.').next().unwrap_or("");
        let decimal = i > 0
            && b[i - 1].is_ascii_digit()
            && next.len() == 1
            && next.as_bytes()[0].is_ascii_digit();
        if !decimal {
            out.push(&t[start..i]);
            start = i + 1;
        }
    }
    out.push(&t[start..]);
    out
}

fn is_number(t: &str) -> bool {
    let mut parts = t.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_numbers() {
        assert_eq!(
            episode_in_name("[SubsPlease] Sousou no Frieren - 05 (1080p) [ABCD1234].mkv"),
            Some(5.0)
        );
        assert_eq!(
            episode_in_name("Show/Season 1/Show S01E12 1080p.mkv"),
            Some(12.0)
        );
        assert_eq!(episode_in_name("[Grp] Show - 07v2 [720p].mkv"), Some(7.0));
        assert_eq!(episode_in_name("[Grp] Show 2024 - 13.5.mkv"), Some(13.5));
        assert_eq!(episode_in_name("Show.mkv"), None);
        assert_eq!(episode_in_name("Show - 05 - 100 Years.mkv"), Some(5.0));
        assert_eq!(
            episode_in_name("[Grp] Show - 03v2 - Part 5 [1080p].mkv"),
            Some(3.0)
        );
        assert_eq!(episode_in_name("Mob Psycho 100 - 04.mkv"), Some(4.0));
        assert_eq!(episode_in_name("Show - 2011 - 04.mkv"), Some(4.0));
        assert_eq!(
            episode_in_name("The Eminence in Shadow S02E07 1080p.mkv"),
            Some(7.0)
        );
        assert_eq!(
            episode_in_name("[Grp] Show - 05 HEVC 10-bit.mkv"),
            Some(5.0)
        );
        assert_eq!(episode_in_name("[Grp] Show - 05 AAC 5.1.mkv"), Some(5.0));
        assert_eq!(episode_in_name("[Grp] Show - 05 WEB DDP5.1.mkv"), Some(5.0));
        assert_eq!(episode_in_name("Show.05.1080p.WEB.mkv"), Some(5.0));
        assert_eq!(episode_in_name("Show.05.1080p.WEB.H.264.mkv"), Some(5.0));
        assert_eq!(
            episode_in_name("[Grp] Show - 05 AAC2.0 H 265.mkv"),
            Some(5.0)
        );
        assert_eq!(episode_in_name("Show.13.5.1080p.mkv"), Some(13.5));
        assert_eq!(episode_in_name("Show 1x05 1920x1080.mkv"), Some(5.0));
        assert_eq!(episode_in_name("Show - E05 END.mkv"), Some(5.0));
    }

    #[test]
    fn spots_torrent_files() {
        assert!(is_http("https://feed.example/download/1234567.torrent"));
        assert!(!is_http("magnet:?xt=urn:btih:abc"));
        assert!(!is_http("0123456789abcdef0123456789abcdef01234567"));
        assert!(torrent_info_hash(b"<!DOCTYPE html><html>").is_err());
        assert!(torrent_info_hash(b"d8:announce3:url4:infod6:lengthi1e4:name1:x12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee").is_ok());
    }

    #[test]
    fn hashes_magnets() {
        let hash = "cab507494d02ebb1178b38f2e9d7be299c86b862";
        let magnet = Source::Link(format!("magnet:?xt=urn:btih:{hash}&dn=x"));
        assert!(
            matches!(magnet.known_hash(), Some(TorrentIdOrHash::Hash(h)) if h.as_string() == hash)
        );
        assert!(Source::Link("not a link".into()).known_hash().is_none());
    }

    #[test]
    fn finds_the_episode_of_a_file_in_a_pack() {
        let pack = |names: &[&str]| -> Vec<FileEntry> {
            names.iter().map(|n| FileEntry::new(*n, 100)).collect()
        };
        let files = pack(&[
            "Show - 01.mkv",
            "Show - 02.mkv",
            "Show - 03.mkv",
            "Show NCOP1.mkv",
        ]);
        assert_eq!(episode_of_file(&files, 2, Some(3.0), None), Some(3.0));
        assert_eq!(episode_of_file(&files, 0, Some(3.0), None), Some(1.0));
        assert_eq!(episode_of_file(&files, 0, None, None), Some(1.0));
        assert_eq!(episode_of_file(&files, 3, Some(3.0), None), None);
        // AniList's episode 1 can be 13 in the pack.
        let files = pack(&["Show - 13.mkv", "Show - 14.mkv"]);
        assert_eq!(episode_of_file(&files, 1, Some(1.0), None), Some(2.0));
        // Another season is another title.
        let files = pack(&["Show S01E01.mkv", "Show S01E02.mkv", "Show S02E01.mkv"]);
        assert_eq!(episode_of_file(&files, 2, Some(2.0), Some(1)), None);
        // With one video the file's name doesn't matter.
        let files = pack(&["Movie 2.mkv", "readme.txt"]);
        assert_eq!(episode_of_file(&files, 0, Some(1.0), None), Some(1.0));
    }

    #[test]
    fn picks_files() {
        let files = vec![
            FileEntry::new("Show - 01.mkv", 900),
            FileEntry::new("Show - 02.mkv", 1000),
            FileEntry {
                name: "_____padding".into(),
                len: 5000,
                padding: true,
            },
            FileEntry::new("extras.txt", 9999),
        ];
        assert_eq!(pick_file(&files, ep(1.0)).unwrap(), 0);
        assert_eq!(pick_file(&files, Want::default()).unwrap(), 1);
        assert_eq!(
            pick_file(
                &files,
                Want {
                    hint: Some("- 01"),
                    episode: Some(2.0),
                    season: None
                }
            )
            .unwrap(),
            0
        );
        assert_eq!(
            pick_file(
                &files,
                Want {
                    hint: Some("show - 02.mkv"),
                    ..ep(1.0)
                }
            )
            .unwrap(),
            1
        );
        assert!(pick_file(&files[2..], Want::default()).is_err());
    }

    fn ep(n: f64) -> Want<'static> {
        Want {
            episode: Some(n),
            ..Default::default()
        }
    }

    #[test]
    fn picks_seasons() {
        let batch = vec![
            FileEntry::new("Show/Season 1/Show S01E05.mkv", 900),
            FileEntry::new("Show/Season 1/Show S01E06.mkv", 900),
            FileEntry::new("Show/Season 2/Show S02E05.mkv", 900),
            FileEntry::new("Show/Season 2/Show S02E06.mkv", 900),
        ];
        assert_eq!(
            pick_file(
                &batch,
                Want {
                    season: Some(2),
                    ..ep(5.0)
                }
            )
            .unwrap(),
            2
        );
        assert_eq!(pick_file(&batch, ep(5.0)).unwrap(), 0);
        let unlabeled = vec![
            FileEntry::new("A/Show - 05.mkv", 900),
            FileEntry::new("B/Show - 05.mkv", 900),
        ];
        assert!(
            pick_file(&unlabeled, ep(5.0))
                .unwrap_err()
                .to_string()
                .contains("matches 2 files")
        );
        assert_eq!(season_in_name("Sousou no Frieren 2nd Season"), Some(2));
        assert_eq!(season_in_name("Attack on Titan Season 3"), Some(3));
        assert_eq!(season_in_name("Show S02E05 1080p.mkv"), Some(2));
        assert_eq!(season_in_name("[SubsPlease] Show - 05 (1080p).mkv"), None);
        assert_eq!(season_in_name("Sp1"), None);
    }

    #[test]
    fn picks_episodes_from_batches() {
        let batch = vec![
            FileEntry::new("Show/Extras/[Grp] Show - NCOP 01.mkv", 300),
            FileEntry::new("Show/[Grp] Show - 01.mkv", 900),
            FileEntry::new("Show/[Grp] Show - 02.mkv", 900),
            FileEntry::new("Show/[Grp] Show - 03.mkv", 900),
        ];
        assert_eq!(pick_file(&batch, ep(1.0)).unwrap(), 1);
        assert_eq!(pick_file(&batch, ep(3.0)).unwrap(), 3);
        let err = pick_file(&batch, ep(7.0)).unwrap_err().to_string();
        assert!(err.contains("Episode 7") && err.contains("1–3"), "{err}");

        let sampled = vec![
            FileEntry::new("Show - 01 Sample.mkv", 50),
            FileEntry::new("Show - 01.mkv", 900),
            FileEntry::new("Show - 02.mkv", 900),
        ];
        assert_eq!(pick_file(&sampled, ep(1.0)).unwrap(), 1);

        let season2 = vec![
            FileEntry::new("[Grp] Show - 13.mkv", 900),
            FileEntry::new("[Grp] Show - 14.mkv", 900),
            FileEntry::new("[Grp] Show - 15.mkv", 900),
        ];
        assert_eq!(pick_file(&season2, ep(2.0)).unwrap(), 1);
        assert_eq!(pick_file(&season2, ep(14.0)).unwrap(), 1);
        assert!(pick_file(&season2, ep(9.0)).is_err());

        let single = vec![
            FileEntry::new("[Grp] Show - 13.mkv", 900),
            FileEntry::new("[Grp] Show - NCED.mkv", 200),
        ];
        assert_eq!(pick_file(&single, ep(1.0)).unwrap(), 0);

        let unnumbered = vec![
            FileEntry::new("Show Movie.mkv", 900),
            FileEntry::new("Show Movie Part B.mkv", 1200),
        ];
        assert_eq!(pick_file(&unnumbered, ep(1.0)).unwrap(), 1);
    }

    /// An engine that never leaves this computer.
    async fn offline_engine(dir: &std::path::Path) -> TorrentEngine {
        let options = SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            ..Default::default()
        };
        let session = Session::new_with_opts(dir.to_path_buf(), options)
            .await
            .unwrap();
        TorrentEngine {
            session,
            dir: dir.to_path_buf(),
            http: reqwest::Client::new(),
            resolved: Default::default(),
            watched: Default::default(),
        }
    }

    async fn add(engine: &TorrentEngine, name: &str, body: &[u8], paused: bool) -> Handle {
        std::fs::write(engine.dir.join(name), body).unwrap();
        add_existing(
            engine,
            name,
            AddTorrentOptions {
                paused,
                ..Default::default()
            },
        )
        .await
    }

    async fn add_existing(
        engine: &TorrentEngine,
        name: &str,
        options: AddTorrentOptions,
    ) -> Handle {
        let bytes = librqbit::create_torrent(
            &engine.dir.join(name),
            Default::default(),
            &librqbit::spawn_utils::BlockingSpawner::new(1),
        )
        .await
        .unwrap()
        .as_bytes()
        .unwrap();
        let options = AddTorrentOptions {
            overwrite: true,
            ..options
        };
        let handle = engine
            .session
            .add_torrent(AddTorrent::from_bytes(bytes), Some(options))
            .await
            .unwrap()
            .into_handle()
            .unwrap();
        handle.wait_until_initialized().await.unwrap();
        handle
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deletes_only_after_every_chosen_episode_was_watched() {
        let dir = std::env::temp_dir().join(format!("yomimi-torrents-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("Show")).unwrap();
        for n in 1..=3 {
            std::fs::write(
                dir.join(format!("Show/Show - 0{n}.mkv")),
                format!("episode {n}"),
            )
            .unwrap();
        }
        let engine = offline_engine(&dir).await;
        let all = add_existing(&engine, "Show", Default::default()).await;
        let names: Vec<String> = file_entries(&all)
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        let index = |n: usize| {
            names
                .iter()
                .position(|x| x.ends_with(&format!("0{n}.mkv")))
                .unwrap()
        };
        let on_disk = |n: usize| dir.join(format!("Show/Show - 0{n}.mkv")).exists();
        engine
            .session
            .update_only_files(&all, &HashSet::from([index(1), index(2)]))
            .await
            .unwrap();

        engine.finish(all.id(), index(1), false).await.unwrap();
        assert!(
            engine.get(all.id()).is_ok() && on_disk(1) && on_disk(2),
            "episode 2 is still to be watched"
        );
        engine.finish(all.id(), index(2), true).await.unwrap();
        assert!(on_disk(2), "something still plays from it");
        engine.finish(all.id(), index(2), false).await.unwrap();
        assert!(engine.get(all.id()).is_err() && !on_disk(1) && !on_disk(2));

        engine.session.stop().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn torrents_stay_in_their_folder_when_the_download_folder_changes() {
        let dir = std::env::temp_dir().join(format!("yomimi-torrents-{}", uuid::Uuid::new_v4()));
        let (old, new) = (dir.join("old"), dir.join("new"));
        std::fs::create_dir_all(old.join("Show")).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        for n in 1..=2 {
            std::fs::write(
                old.join(format!("Show/Show - 0{n}.mkv")),
                format!("episode {n}"),
            )
            .unwrap();
        }
        let engine = offline_engine(&new).await;
        let bytes = librqbit::create_torrent(
            &old.join("Show"),
            Default::default(),
            &librqbit::spawn_utils::BlockingSpawner::new(1),
        )
        .await
        .unwrap()
        .as_bytes()
        .unwrap();
        let folder = old.join("Show").to_string_lossy().into_owned();
        let options = AddTorrentOptions {
            overwrite: true,
            output_folder: Some(folder),
            ..Default::default()
        };
        let show = engine
            .session
            .add_torrent(AddTorrent::from_bytes(bytes), Some(options))
            .await
            .unwrap()
            .into_handle()
            .unwrap();
        show.wait_until_initialized().await.unwrap();

        assert_eq!(engine.missing_files(&show), [] as [usize; 0]);
        assert!(engine.repair(&show).await.unwrap().is_none());
        let first = engine.local_path(show.id(), 0).unwrap();
        assert!(first.starts_with(old.join("Show")) && first.exists());
        assert!(engine.downloaded(show.id(), 0).await.is_ok());

        // A file that's really gone comes back in the same folder.
        std::fs::remove_file(&first).unwrap();
        assert_eq!(engine.missing_files(&show), [0]);
        let fresh = engine.repair(&show).await.unwrap().unwrap();
        assert_eq!(engine.local_path(fresh.id(), 0).unwrap(), first);
        assert!(!new.join("Show").exists());

        engine.session.stop().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn holds_and_releases_running_torrents() {
        use tokio::io::AsyncReadExt;
        let dir = std::env::temp_dir().join(format!("yomimi-torrents-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let engine = offline_engine(&dir).await;
        let running = add(&engine, "a.mkv", b"running", false).await;
        let playing = add(&engine, "b.mkv", b"playing", false).await;
        let paused = add(&engine, "c.mkv", b"paused by hand", true).await;
        let live = |h: &Handle| matches!(h.stats().state, TorrentStatsState::Live);
        assert!(live(&running) && live(&playing) && !live(&paused));

        let mut held = vec![];
        assert!(!engine.hold(&mut held, |id| id == playing.id()).await);
        assert_eq!(held, [running.info_hash().as_string()]);
        assert!(!live(&running) && live(&playing));

        // What's on disk still plays, and playing it doesn't start the torrent.
        engine.downloaded(running.id(), 0).await.unwrap();
        let mut body = vec![];
        engine
            .stream(running.id(), 0)
            .await
            .unwrap()
            .read_to_end(&mut body)
            .await
            .unwrap();
        assert_eq!(body, b"running");
        assert!(!live(&running));
        std::fs::remove_file(dir.join("c.mkv")).unwrap();
        assert!(engine.downloaded(paused.id(), 0).await.is_err());

        engine.hold(&mut held, |_| false).await;
        assert_eq!(
            held.len(),
            2,
            "held once each, and not the one paused by hand"
        );
        held.push("removed since".into());
        engine.release(&mut held).await;
        assert!(held.is_empty());
        assert!(live(&running) && live(&playing) && !live(&paused));

        engine.session.stop().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
