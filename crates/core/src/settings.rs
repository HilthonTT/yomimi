use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReaderMode {
    #[default]
    Paged,
    Double,
    Strip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReaderFit {
    #[default]
    Height,
    Width,
    Original,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReadingDirection {
    #[default]
    Rtl,
    Ltr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ReaderPrefs {
    pub mode: ReaderMode,
    pub fit: ReaderFit,
    pub direction: ReadingDirection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub anilist_client_id: String,
    pub language: String,
    pub download_dir: Option<String>,
    pub seeding_enabled: bool,
    pub upload_limit_kbps: Option<u32>,
    pub download_limit_kbps: Option<u32>,
    pub keep_torrents_after_watch: bool,
    pub preferred_resolution: String,
    pub autoplay_next: bool,
    pub auto_skip_intro: bool,
    pub hw_encoder: Option<String>,
    pub page_cache_mb: u64,
    pub offline_mode: bool,
    pub show_adult: bool,
    pub extension_repo: String,
    pub sync_interval_min: u64,
    pub default_reader: ReaderPrefs,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            anilist_client_id: String::new(),
            language: "en".into(),
            download_dir: None,
            seeding_enabled: true,
            upload_limit_kbps: None,
            download_limit_kbps: None,
            keep_torrents_after_watch: true,
            preferred_resolution: "1080".into(),
            autoplay_next: true,
            auto_skip_intro: false,
            hw_encoder: None,
            page_cache_mb: 2048,
            offline_mode: false,
            show_adult: false,
            extension_repo: String::new(),
            sync_interval_min: 5,
            default_reader: ReaderPrefs::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthState {
    pub viewer: Option<Viewer>,
    pub client_id_set: bool,
    pub pending_sync: i64,
}

use crate::Viewer;
