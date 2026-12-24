use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceEntry {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub number: f64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

/// The chapters of a title on a source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterList {
    pub chapters: Vec<Chapter>,
    /// Why the source couldn't be asked. The list is then only what's downloaded.
    #[serde(default)]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageUrl {
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EpisodeQuery {
    pub anilist_id: i64,
    pub mal_id: Option<i64>,
    pub titles: Vec<String>,
    pub episode: f64,
    pub absolute_episode: Option<f64>,
    pub total_episodes: Option<i64>,
    pub resolution: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    Magnet,
    Torrent,
    Direct,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamCandidate {
    pub title: String,
    pub url: String,
    pub kind: StreamKind,
    #[serde(default)]
    pub seeders: Option<i64>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub resolution: Option<String>,
    /// For batch torrents: a hint about which file holds the episode.
    #[serde(default)]
    pub file_hint: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub kind: crate::MediaKind,
    pub version: String,
    pub enabled: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub builtin: bool,
    /// A manga source whose chapters are text, for novels.
    #[serde(default)]
    pub novel: bool,
}

/// The text of a novel chapter, as the site wrote it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChapterText {
    pub html: String,
    /// The page it comes from, to resolve links and images.
    #[serde(default)]
    pub url: Option<String>,
}

/// One entry in an extension repository's `index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepoExtension {
    pub id: String,
    pub name: String,
    pub kind: crate::MediaKind,
    pub version: String,
    /// Relative to the index URL, or absolute.
    pub file: String,
    #[serde(default)]
    pub nsfw: bool,
}

#[async_trait::async_trait]
pub trait MangaSource: Send + Sync {
    fn id(&self) -> &str;
    async fn search(&self, query: &str) -> anyhow::Result<Vec<SourceEntry>>;
    async fn chapters(&self, entry_id: &str) -> anyhow::Result<Vec<Chapter>>;
    async fn pages(&self, chapter_id: &str) -> anyhow::Result<Vec<PageUrl>>;
    /// Whether chapters are text, read with `text`, rather than page images.
    fn is_novel(&self) -> bool {
        false
    }
    async fn text(&self, _chapter_id: &str) -> anyhow::Result<ChapterText> {
        anyhow::bail!("this source has no text chapters")
    }
    /// Turns the images of a text chapter into requests. The ones that aren't allowed are `None`.
    async fn text_images(&self, urls: Vec<String>) -> Vec<Option<PageUrl>> {
        urls.into_iter().map(|_| None).collect()
    }
}

#[async_trait::async_trait]
pub trait AnimeSource: Send + Sync {
    fn id(&self) -> &str;
    /// Returns magnet links or direct URLs for one episode.
    async fn episode(&self, query: &EpisodeQuery) -> anyhow::Result<Vec<StreamCandidate>>;
}

/// Results from one anime source for one episode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamResults {
    pub source_id: String,
    pub source_name: String,
    pub candidates: Vec<StreamCandidate>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub source_id: String,
    #[serde(default)]
    pub source_name: String,
    pub entry: SourceEntry,
    #[serde(default)]
    pub seen: Option<f64>,
    #[serde(default)]
    pub latest: Option<f64>,
    #[serde(default)]
    pub added_at: i64,
}

/// A chapter that came out since the title was last checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterUpdate {
    pub source_id: String,
    pub source_name: String,
    pub entry: SourceEntry,
    /// None for a bookmark.
    pub media: Option<crate::MediaSummary>,
    pub number: f64,
    pub chapter_title: Option<String>,
    pub found_at: i64,
    pub read: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChapterFeed {
    pub updates: Vec<ChapterUpdate>,
    /// Unix time of the last check that reached a source.
    pub checked_at: Option<i64>,
}

/// What one check found, counted in titles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ChapterCheck {
    pub updated: usize,
    pub failed: usize,
}

/// A source and how many titles are matched or bookmarked on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceUsage {
    pub source_id: String,
    pub source_name: String,
    pub titles: i64,
}

/// A title on one source: a library title matched to it, or a bookmark when there's no `media_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceTitle {
    pub media_id: Option<i64>,
    pub entry: SourceEntry,
    /// The last chapter read, or for a bookmark the newest one seen.
    pub chapter: Option<f64>,
}

/// What another source has for a title, closest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleMatch {
    pub entries: Vec<SourceEntry>,
    /// The first entry has the same name, or was picked for this title before.
    pub sure: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceMove {
    pub media_id: Option<i64>,
    pub entry_id: String,
    pub to: SourceEntry,
    /// The newest chapter on the new source, when it's known.
    pub latest: Option<f64>,
}

/// What the person wrote about a title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub media_id: i64,
    pub text: String,
    #[serde(default)]
    pub updated_at: i64,
}

impl Bookmark {
    pub fn has_new(&self) -> bool {
        matches!((self.latest, self.seen), (Some(l), Some(s)) if l > s)
    }
}
