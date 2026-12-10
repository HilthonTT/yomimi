use std::collections::HashSet;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use librqbit::api::TorrentIdOrHash;
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, ManagedTorrent, Session, SessionOptions, SessionPersistenceConfig};
use yomimi_core::{TorrentFile, TorrentStatus};

pub type Handle = Arc<ManagedTorrent>;

const RESOLVE_TIMEOUT: Duration = Duration::from_secs(90);

pub fn is_video(name: &str) -> bool {
    yomimi_core::is_video_name(name)
}

#[derive(Clone)]
pub struct TorrentEngine {
    pub session: Arc<Session>,
    pub dir: PathBuf,
    http: reqwest::Client,
}

pub struct Added {
    pub handle: Handle,
    pub file: usize,
    pub file_name: String,
}

impl TorrentEngine {
    pub async fn new(dir: PathBuf, state_dir: PathBuf, http: reqwest::Client) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        std::fs::create_dir_all(&state_dir)?;
        let session = Session::new_with_opts(
            dir.clone(),
            SessionOptions {
                fastresume: true,
                persistence: Some(SessionPersistenceConfig::Json { folder: Some(state_dir) }),
                listen_port_range: Some(42_070..42_090),
                enable_upnp_port_forwarding: true,
                ..Default::default()
            },
        )
        .await
        .context("starting torrent session")?;
        Ok(Self { session, dir, http })
    }

    pub fn set_limits(&self, upload_kbps: Option<u32>, download_kbps: Option<u32>) {
        let bps = |k: Option<u32>| k.and_then(|k| NonZeroU32::new(k.saturating_mul(1024)));
        self.session.ratelimits.set_upload_bps(bps(upload_kbps));
        self.session.ratelimits.set_download_bps(bps(download_kbps));
    }

    /// Adds a torrent but only downloads the one file we want to play.
    pub async fn add(&self, url: &str, file_hint: Option<&str>, episode: Option<f64>) -> anyhow::Result<Added> {
        let source = if is_http(url) {
            AddTorrent::from_bytes(self.fetch_torrent(url).await?)
        } else {
            AddTorrent::from_url(url.to_string())
        };
        let listed = tokio::time::timeout(
            RESOLVE_TIMEOUT,
            self.session.add_torrent(source, Some(AddTorrentOptions { list_only: true, ..Default::default() })),
        )
        .await
        .context("timed out fetching torrent metadata (no peers?)")??;
        let AddTorrentResponse::ListOnly(list) = listed else {
            // Already in the session.
            let AddTorrentResponse::AlreadyManaged(_, handle) = listed else { bail!("unexpected torrent response") };
            let files = managed_files(&handle)?;
            let file = pick_file(&files, file_hint, episode).context("torrent has no video files")?;
            let mut only: HashSet<usize> = handle.only_files().unwrap_or_default().into_iter().collect();
            if only.insert(file) {
                self.session.update_only_files(&handle, &only).await?;
            }
            if matches!(handle.stats().state, librqbit::TorrentStatsState::Paused) {
                self.session.unpause(&handle).await?;
            }
            return Ok(Added { file_name: files[file].0.clone(), handle, file });
        };
        let files: Vec<(String, u64, bool)> = list
            .info
            .iter_file_details()?
            .map(|f| (f.filename.to_string().unwrap_or_default(), f.len, f.attrs().padding))
            .collect();
        let file = pick_file(&files, file_hint, episode).context("torrent has no video files")?;
        let res = self
            .session
            .add_torrent(
                AddTorrent::TorrentFileBytes(list.torrent_bytes),
                Some(AddTorrentOptions {
                    only_files: Some(vec![file]),
                    initial_peers: Some(list.seen_peers),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await?;
        let handle = res.into_handle().context("torrent was not added")?;
        handle.wait_until_initialized().await?;
        Ok(Added { file_name: files[file].0.clone(), handle, file })
    }

    async fn fetch_torrent(&self, url: &str) -> anyhow::Result<Vec<u8>> {
        let res = self
            .http
            .get(url)
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .context("couldn't download the .torrent file")?;
        let status = res.status();
        if !status.is_success() {
            bail!("downloading the .torrent file failed: {status}");
        }
        let bytes = res.bytes().await.context("couldn't download the .torrent file")?;
        if !looks_like_torrent(&bytes) {
            bail!("the link didn't return a .torrent file (the site may have shown a web page instead)");
        }
        Ok(bytes.to_vec())
    }

    pub fn get(&self, id: usize) -> anyhow::Result<Handle> {
        self.session.get(TorrentIdOrHash::Id(id)).context("torrent not found")
    }

    pub fn stream(
        &self,
        id: usize,
        file: usize,
    ) -> anyhow::Result<impl tokio::io::AsyncRead + tokio::io::AsyncSeek + Unpin + Send + 'static> {
        self.get(id)?.stream(file)
    }

    pub fn local_path(&self, id: usize, file: usize) -> anyhow::Result<PathBuf> {
        let h = self.get(id)?;
        let name = h.with_metadata(|m| m.file_infos.get(file).map(|f| f.relative_filename.clone()))?;
        let rel = name.context("file not found")?;
        let base = h.with_metadata(|m| m.name.clone())?;
        // Multi-file torrents live in a folder named after the torrent.
        let multi = h.with_metadata(|m| m.file_infos.len() > 1)?;
        Ok(match (multi, base) {
            (true, Some(b)) => self.dir.join(b).join(rel),
            _ => self.dir.join(rel),
        })
    }

    pub fn list(&self) -> Vec<TorrentStatus> {
        let handles: Vec<Handle> = self.session.with_torrents(|it| it.map(|(_, h)| h.clone()).collect());
        handles.iter().map(status).collect()
    }

    pub async fn pause(&self, id: usize) -> anyhow::Result<()> {
        self.session.pause(&self.get(id)?).await
    }

    pub async fn resume(&self, id: usize) -> anyhow::Result<()> {
        self.session.unpause(&self.get(id)?).await
    }

    pub async fn remove(&self, id: usize, delete_files: bool) -> anyhow::Result<()> {
        self.session.delete(TorrentIdOrHash::Id(id), delete_files).await
    }

    /// Stops seeding: pauses every torrent that has finished downloading.
    pub async fn pause_finished(&self) {
        let handles: Vec<Handle> = self.session.with_torrents(|it| it.map(|(_, h)| h.clone()).collect());
        for h in handles {
            let s = h.stats();
            if s.finished && matches!(s.state, librqbit::TorrentStatsState::Live) {
                let _ = self.session.pause(&h).await;
            }
        }
    }
}

fn is_http(url: &str) -> bool {
    let u = url.trim_start().to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

fn looks_like_torrent(bytes: &[u8]) -> bool {
    bytes.first() == Some(&b'd') && bytes.windows(6).any(|w| w == b"4:info")
}

fn managed_files(h: &Handle) -> anyhow::Result<Vec<(String, u64, bool)>> {
    h.with_metadata(|m| {
        m.file_infos
            .iter()
            .map(|f| (f.relative_filename.to_string_lossy().into_owned(), f.len, f.attrs.padding))
            .collect()
    })
}

pub fn status(h: &Handle) -> TorrentStatus {
    let s = h.stats();
    let files = managed_files(h).unwrap_or_default();
    let live = s.live.as_ref();
    TorrentStatus {
        id: h.id(),
        info_hash: h.info_hash().as_string(),
        name: h.name().unwrap_or_else(|| "Resolving…".into()),
        state: format!("{:?}", s.state).to_lowercase(),
        progress_bytes: s.progress_bytes,
        total_bytes: s.total_bytes,
        uploaded_bytes: s.uploaded_bytes,
        down_mbps: live.map(|l| l.download_speed.mbps).unwrap_or(0.0),
        up_mbps: live.map(|l| l.upload_speed.mbps).unwrap_or(0.0),
        peers: live.map(|l| l.snapshot.peer_stats.live).unwrap_or(0),
        finished: s.finished,
        error: s.error,
        files: files
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.2)
            .map(|(index, (name, size, _))| TorrentFile {
                index,
                name: name.clone(),
                size: *size,
                progress: s.file_progress.get(index).copied().unwrap_or(0),
                is_video: is_video(name),
            })
            .collect(),
        media_id: None,
        episode: None,
    }
}

/// Picks the file to play: an explicit hint, else the file numbered `episode`, else the largest video.
pub fn pick_file(files: &[(String, u64, bool)], hint: Option<&str>, episode: Option<f64>) -> Option<usize> {
    let videos: Vec<usize> = (0..files.len()).filter(|&i| !files[i].2 && is_video(&files[i].0)).collect();
    if let Some(h) = hint.filter(|h| !h.is_empty()) {
        let h = h.to_lowercase();
        if let Some(&i) = videos.iter().find(|&&i| files[i].0.to_lowercase().contains(&h)) {
            return Some(i);
        }
    }
    if videos.len() > 1
        && let Some(ep) = episode
        && let Some(&i) = videos.iter().find(|&&i| episode_in_name(&files[i].0) == Some(ep))
    {
        return Some(i);
    }
    videos.into_iter().max_by_key(|&i| files[i].1)
}

/// Finds the episode number in a release name like `[Grp] Show - 05v2 (1080p).mkv` or `Show S01E05.mkv`.
pub fn episode_in_name(name: &str) -> Option<f64> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base);
    // Drop bracketed groups: [Group], (1080p), [ABCD1234].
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
    for (i, _) in lower.match_indices('e').filter(|&(i, _)| i > 0 && lower.as_bytes()[i - 1].is_ascii_digit()) {
        let digits: String = lower[i + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits.parse().ok();
        }
    }
    let tokens: Vec<&str> = lower.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).filter(|t| !t.is_empty()).collect();
    tokens.iter().rev().find_map(|t| {
        let t = t.trim_start_matches("ep").trim_start_matches('e');
        let t = t.split('v').next().unwrap_or(t);
        let looks_like_year = t.len() == 4 && (t.starts_with("19") || t.starts_with("20"));
        let is_res = t.ends_with('p') || matches!(t, "720" | "1080" | "480" | "2160");
        if t.is_empty() || looks_like_year || is_res || !t.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
        t.parse::<f64>().ok().filter(|n| *n < 5000.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_numbers() {
        assert_eq!(episode_in_name("[SubsPlease] Sousou no Frieren - 05 (1080p) [ABCD1234].mkv"), Some(5.0));
        assert_eq!(episode_in_name("Show/Season 1/Show S01E12 1080p.mkv"), Some(12.0));
        assert_eq!(episode_in_name("[Grp] Show - 07v2 [720p].mkv"), Some(7.0));
        assert_eq!(episode_in_name("[Grp] Show 2024 - 13.5.mkv"), Some(13.5));
        assert_eq!(episode_in_name("Show.mkv"), None);
        assert_eq!(episode_in_name("The Eminence in Shadow S02E07 1080p.mkv"), Some(7.0));
    }

    #[test]
    fn spots_torrent_files() {
        assert!(is_http("https://feed.example/download/1234567.torrent"));
        assert!(!is_http("magnet:?xt=urn:btih:abc"));
        assert!(!is_http("0123456789abcdef0123456789abcdef01234567"));
        assert!(looks_like_torrent(b"d8:announce3:url4:infod4:name1:xee"));
        assert!(!looks_like_torrent(b"<!DOCTYPE html><html>"));
    }

    #[test]
    fn picks_files() {
        let files = vec![
            ("Show - 01.mkv".to_string(), 900, false),
            ("Show - 02.mkv".to_string(), 1000, false),
            ("_____padding".to_string(), 5000, true),
            ("extras.txt".to_string(), 9999, false),
        ];
        assert_eq!(pick_file(&files, None, Some(1.0)), Some(0));
        assert_eq!(pick_file(&files, None, None), Some(1));
        assert_eq!(pick_file(&files, Some("- 01"), Some(2.0)), Some(0));
        assert_eq!(pick_file(&files[2..], None, None), None);
    }
}
