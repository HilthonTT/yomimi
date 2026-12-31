use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaServer {
    /// `http://127.0.0.1:{port}/{token}`, every media URL starts with this.
    pub base: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TorrentFile {
    pub index: usize,
    pub name: String,
    pub size: u64,
    pub progress: u64,
    pub is_video: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateFile {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TorrentStatus {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub state: String,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub down_mbps: f64,
    pub up_mbps: f64,
    pub peers: usize,
    pub finished: bool,
    pub error: Option<String>,
    pub files: Vec<TorrentFile>,
    pub media_id: Option<i64>,
    pub episode: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioTrack {
    pub index: usize,
    pub codec: String,
    pub language: Option<String>,
    pub title: Option<String>,
    pub channels: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitleTrack {
    /// Matroska track number for embedded tracks, or an index for external files.
    pub id: u64,
    pub codec: String,
    pub language: Option<String>,
    pub title: Option<String>,
    pub default: bool,
    pub forced: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProbeInfo {
    pub duration: Option<f64>,
    pub video_codec: Option<String>,
    pub pix_fmt: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub audio: Vec<AudioTrack>,
    pub copy_video: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackSession {
    pub id: String,
    pub title: String,
    pub media_id: Option<i64>,
    pub episode: Option<f64>,
    pub torrent_id: Option<usize>,
    /// The file of the torrent that plays.
    #[serde(default)]
    pub torrent_file: Option<usize>,
    pub probe: ProbeInfo,
    /// `{base}/play/{id}`; append `?t=SECONDS&audio=N&client=ID`.
    pub play_url: String,
    /// `{base}/subs/{id}`; returns subtitle tracks and their ASS content.
    pub subs_url: String,
    pub resume_at: Option<f64>,
    pub encoder: String,
    #[serde(default)]
    pub external: Option<String>,
    #[serde(default)]
    pub playlist: Option<PlaylistPosition>,
    #[serde(default)]
    pub party: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyState {
    pub id: String,
    pub host: String,
    pub session: PlaybackSession,
    pub playing: bool,
    pub position: f64,
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteStatus {
    pub running: bool,
    pub port: u16,
    pub urls: Vec<String>,
    pub has_password: bool,
    pub error: Option<String>,
    pub https: bool,
    /// SHA-256 fingerprint of the HTTPS certificate, to compare on the other device.
    pub fingerprint: Option<String>,
    /// Browsers signed in right now.
    pub devices: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistPosition {
    pub id: i64,
    pub name: String,
    pub index: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub media_id: i64,
    pub episode: f64,
    #[serde(default)]
    pub media: Option<crate::MediaSummary>,
    #[serde(default)]
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub items: Vec<PlaylistItem>,
}

/// Subtitle state for a playback session, polled by the player.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SubtitleSnapshot {
    pub tracks: Vec<SubtitleTrack>,
    pub fonts: Vec<String>,
    /// ASS header (`[Script Info]` + styles) for the requested track.
    pub header: Option<String>,
    /// `Dialogue:` lines with index >= the requested cursor.
    pub events: Vec<String>,
    pub cursor: usize,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkipTimes {
    pub op: Option<(f64, f64)>,
    pub ed: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FillerInfo {
    pub filler: Vec<f64>,
    pub recap: Vec<f64>,
}

impl FillerInfo {
    pub fn is_filler(&self, episode: f64) -> bool {
        self.filler.contains(&episode)
    }

    pub fn next_canon(&self, after: f64, last: Option<f64>) -> f64 {
        let mut ep = after + 1.0;
        while self.is_filler(ep) && last.is_none_or(|l| ep < l) {
            ep += 1.0;
        }
        ep
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReaderChapter {
    /// Key for `/page/{key}/{index}` on the media server.
    pub key: String,
    pub base: String,
    pub pages: usize,
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MangaDownload {
    pub id: String,
    pub media_id: Option<i64>,
    pub title: String,
    pub chapter: f64,
    pub path: String,
    pub state: String,
    pub pages_done: i64,
    pub pages_total: Option<i64>,
    pub error: Option<String>,
    #[serde(default)]
    pub format: crate::OutputFormat,
    #[serde(default)]
    pub kind: crate::Grouping,
    #[serde(default)]
    pub items: i64,
    #[serde(default)]
    pub items_done: i64,
    #[serde(default)]
    pub current: Option<f64>,
    #[serde(default)]
    pub chapters: Vec<f64>,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub series: Option<String>,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceLink {
    pub media_id: i64,
    pub source_id: String,
    pub entry_id: String,
    pub entry_title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientTorrent {
    pub hash: String,
    pub name: String,
    pub progress: f64,
    pub state: String,
    pub down_speed: u64,
    pub up_speed: u64,
    pub size: u64,
    pub eta: Option<i64>,
    pub save_path: String,
    pub error: Option<String>,
}

impl ClientTorrent {
    pub fn finished(&self) -> bool {
        self.progress >= 1.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebridFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebridTorrent {
    pub id: String,
    pub name: String,
    pub status: String,
    pub progress: f64,
    pub speed: u64,
    pub size: u64,
    pub files: Vec<DebridFile>,
    pub error: Option<String>,
}

impl DebridTorrent {
    pub fn ready(&self) -> bool {
        self.status == "ready"
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebridAccount {
    pub provider: String,
    pub username: String,
    pub premium: bool,
    pub expires: Option<String>,
}

/// Whether an episode counts as watched. The rest is usually the ending and the preview.
pub fn is_watched(position: f64, duration: f64) -> bool {
    duration > 0.0 && position / duration >= 0.85
}

pub const VIDEO_EXT: &[&str] = &[
    "mkv", "mp4", "m4v", "webm", "avi", "mov", "ts", "m2ts", "wmv", "flv",
];

pub fn is_video_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    VIDEO_EXT.iter().any(|e| n.ends_with(&format!(".{e}")))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JimakuFile {
    pub entry: String,
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[cfg(test)]
mod filler_tests {
    use super::FillerInfo;

    #[test]
    fn next_canon_skips_filler_runs() {
        let f = FillerInfo {
            filler: vec![5.0, 6.0, 7.0, 10.0],
            recap: vec![8.0],
        };
        assert_eq!(f.next_canon(3.0, None), 4.0);
        assert_eq!(f.next_canon(4.0, None), 8.0);
        assert_eq!(f.next_canon(9.0, Some(10.0)), 10.0);
        assert!(f.is_filler(6.0) && !f.is_filler(8.0));
    }
}
