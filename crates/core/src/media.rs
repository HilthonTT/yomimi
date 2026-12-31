use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Anime,
    Manga,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anime => "anime",
            Self::Manga => "manga",
        }
    }

    pub fn anilist_type(self) -> &'static str {
        match self {
            Self::Anime => "ANIME",
            Self::Manga => "MANGA",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "anime" => Some(Self::Anime),
            "manga" => Some(Self::Manga),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Title {
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub native: Option<String>,
}

impl Title {
    pub fn display(&self) -> String {
        self.english
            .clone()
            .or_else(|| self.romaji.clone())
            .or_else(|| self.native.clone())
            .unwrap_or_default()
    }

    /// Whether every word of `query` is in one of the names.
    pub fn matches(&self, query: &str) -> bool {
        let names = [&self.english, &self.romaji, &self.native]
            .into_iter()
            .flatten()
            .map(|n| n.to_lowercase())
            .collect::<Vec<_>>()
            .join("\n");
        query
            .to_lowercase()
            .split_whitespace()
            .all(|w| names.contains(w))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaSummary {
    pub id: i64,
    pub kind: MediaKind,
    pub title: Title,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub color: Option<String>,
    pub episodes: Option<i64>,
    pub chapters: Option<i64>,
    pub status: Option<String>,
    pub format: Option<String>,
    pub score: Option<i64>,
    pub year: Option<i64>,
}

impl MediaSummary {
    pub fn total_units(&self) -> Option<i64> {
        match self.kind {
            MediaKind::Anime => self.episodes,
            MediaKind::Manga => self.chapters,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaDetails {
    #[serde(flatten)]
    pub summary: MediaSummary,
    pub id_mal: Option<i64>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub synonyms: Vec<String>,
    pub season: Option<String>,
    pub duration: Option<i64>,
    pub volumes: Option<i64>,
    pub next_airing_episode: Option<i64>,
    pub studios: Vec<String>,
    pub relations: Vec<MediaSummary>,
    pub recommendations: Vec<MediaSummary>,
    pub list_entry: Option<LibraryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ListStatus {
    Current,
    Planning,
    Completed,
    Paused,
    Dropped,
    Repeating,
}

impl ListStatus {
    pub const ALL: [ListStatus; 6] = [
        Self::Current,
        Self::Planning,
        Self::Completed,
        Self::Paused,
        Self::Dropped,
        Self::Repeating,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "CURRENT",
            Self::Planning => "PLANNING",
            Self::Completed => "COMPLETED",
            Self::Paused => "PAUSED",
            Self::Dropped => "DROPPED",
            Self::Repeating => "REPEATING",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str().eq_ignore_ascii_case(s))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Current => "Watching / Reading",
            Self::Planning => "Planning",
            Self::Completed => "Completed",
            Self::Paused => "Paused",
            Self::Dropped => "Dropped",
            Self::Repeating => "Repeating",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub media: MediaSummary,
    pub status: ListStatus,
    /// Episode or chapter number.
    pub progress: f64,
    /// Seconds into the episode or page index in the chapter `position_unit`.
    pub position: Option<f64>,
    /// The episode or chapter `position` is in. None when that isn't known.
    #[serde(default)]
    pub position_unit: Option<f64>,
    pub score: Option<f64>,
    pub synced: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub media: MediaSummary,
    pub unit: f64,
    pub position: Option<f64>,
    pub total: Option<f64>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub id: i64,
    pub name: String,
    pub avatar: Option<String>,
}

/// Titles per page of a browse list or search. A shorter page is the last one.
pub const MEDIA_PAGE_SIZE: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Browse {
    Trending,
    Popular,
    Season,
    TopRated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteResults {
    pub library: Vec<LibraryEntry>,
    pub anime: Vec<MediaSummary>,
    pub manga: Vec<MediaSummary>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeriesUsage {
    pub name: String,
    pub bytes: u64,
    pub files: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageUsage {
    pub page_cache: u64,
    pub manga: Vec<SeriesUsage>,
    pub other_downloads: u64,
    pub database: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DnsTest {
    pub addresses: Vec<String>,
    pub millis: u64,
    pub via_doh: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub downloads_dir: String,
    #[serde(default)]
    pub logs_dir: String,
    pub ffmpeg: String,
    pub encoder: Option<String>,
}

/// A yomimi release: one offered as an update, or the one just installed ("What's new").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    /// Release notes in Markdown, empty when the release has none.
    pub notes: String,
}

/// Download progress of an update, sent with the `update-progress` event.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomList {
    pub name: String,
    pub kind: MediaKind,
    pub media_ids: Vec<i64>,
}
