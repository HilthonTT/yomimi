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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    pub probe: ProbeInfo,
    /// `{base}/play/{id}`; append `?t=SECONDS&audio=N`.
    pub play_url: String,
    /// `{base}/subs/{id}`; returns subtitle tracks and their ASS content.
    pub subs_url: String,
    pub resume_at: Option<f64>,
    pub encoder: String,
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceLink {
    pub media_id: i64,
    pub source_id: String,
    pub entry_id: String,
    pub entry_title: String,
}
