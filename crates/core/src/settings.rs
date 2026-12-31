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
#[serde(rename_all = "lowercase")]
pub enum ReaderTone {
    #[default]
    Normal,
    Sepia,
    Grayscale,
    Invert,
}

impl ReaderPrefs {
    pub fn image_filter(&self) -> String {
        let mut parts = Vec::new();
        if self.brightness < 100 {
            parts.push(format!("brightness({}%)", self.brightness.max(30)));
        }
        match self.tone {
            ReaderTone::Normal => {}
            ReaderTone::Sepia => parts.push("sepia(0.7)".into()),
            ReaderTone::Grayscale => parts.push("grayscale(1)".into()),
            ReaderTone::Invert => parts.push("invert(1) hue-rotate(180deg)".into()),
        }
        if parts.is_empty() {
            "none".into()
        } else {
            parts.join(" ")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReaderPrefs {
    pub mode: ReaderMode,
    pub fit: ReaderFit,
    pub direction: ReadingDirection,
    pub auto_next: bool,
    pub scroll_speed: u8,
    pub brightness: u8,
    pub tone: ReaderTone,
    /// Pairs the first page with the second instead of showing it alone like a cover.
    pub shift_pairs: bool,
}

impl Default for ReaderPrefs {
    fn default() -> Self {
        Self {
            mode: ReaderMode::default(),
            fit: ReaderFit::default(),
            direction: ReadingDirection::default(),
            auto_next: true,
            scroll_speed: 4,
            brightness: 100,
            tone: ReaderTone::Normal,
            shift_pairs: false,
        }
    }
}

pub const ACCENTS: &[(&str, &str, &str, &str)] = &[
    ("indigo", "#3e63dd", "#5472e4", "#9eb1ff"),
    ("violet", "#6e56cf", "#7d66d9", "#baa7ff"),
    ("plum", "#ab4aba", "#b658c4", "#e796f3"),
    ("crimson", "#e93d82", "#ee518a", "#ff92ad"),
    ("red", "#e5484d", "#ec5d5e", "#ff9592"),
    ("orange", "#f76b15", "#ff801f", "#ffa057"),
    ("grass", "#46a758", "#53b365", "#71d083"),
    ("teal", "#12a594", "#0eb39e", "#0bd8b6"),
    ("cyan", "#00a2c7", "#23afd0", "#4ccce6"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub accent: String,
    pub background: Option<String>,
    pub background_opacity: u8,
    pub background_blur: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "indigo".into(),
            background: None,
            background_opacity: 25,
            background_blur: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalLibrary {
    pub anime_dirs: Vec<String>,
    pub manga_dirs: Vec<String>,
    pub scan_on_startup: bool,
    pub prefer_local: bool,
}

impl Default for LocalLibrary {
    fn default() -> Self {
        Self {
            anime_dirs: vec![],
            manga_dirs: vec![],
            scan_on_startup: true,
            prefer_local: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExternalPlayer {
    pub kind: String,
    pub mpv_path: String,
    pub vlc_path: String,
    pub mpc_path: String,
    pub mpc_port: u16,
}

impl Default for ExternalPlayer {
    fn default() -> Self {
        Self {
            kind: String::new(),
            mpv_path: String::new(),
            vlc_path: String::new(),
            mpc_path: String::new(),
            mpc_port: 13579,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Discord {
    pub enabled: bool,
    pub client_id: String,
    pub show_reading: bool,
}

impl Default for Discord {
    fn default() -> Self {
        Self {
            enabled: false,
            client_id: String::new(),
            show_reading: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentClient {
    pub kind: String,
    pub url: String,
    pub username: String,
    pub password: String,
    pub category: String,
    pub save_path: String,
    pub use_for_auto: bool,
    pub rescan_on_finish: bool,
}

impl Default for TorrentClient {
    fn default() -> Self {
        Self {
            kind: String::new(),
            url: String::new(),
            username: String::new(),
            password: String::new(),
            category: "yomimi".into(),
            save_path: String::new(),
            use_for_auto: true,
            rescan_on_finish: true,
        }
    }
}

impl TorrentClient {
    pub fn default_url(kind: &str) -> &'static str {
        match kind {
            "qbittorrent" => "http://127.0.0.1:8080",
            "transmission" => "http://127.0.0.1:9091",
            _ => "",
        }
    }

    pub fn enabled(&self) -> bool {
        matches!(self.kind.as_str(), "qbittorrent" | "transmission")
    }
}

pub const DEBRID_SERVICES: &[(&str, &str)] = &[
    ("realdebrid", "Real-Debrid"),
    ("torbox", "TorBox"),
    ("alldebrid", "AllDebrid"),
    ("premiumize", "Premiumize"),
    ("debridlink", "Debrid-Link"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebridSettings {
    pub provider: String,
    pub stream: bool,
    pub use_for_auto: bool,
    pub wait_seconds: u32,
}

impl Default for DebridSettings {
    fn default() -> Self {
        Self {
            provider: String::new(),
            stream: true,
            use_for_auto: false,
            wait_seconds: 90,
        }
    }
}

impl DebridSettings {
    pub fn enabled(&self) -> bool {
        self.label().is_some()
    }

    pub fn label(&self) -> Option<&'static str> {
        DEBRID_SERVICES
            .iter()
            .find(|(id, _)| *id == self.provider)
            .map(|(_, name)| *name)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dns {
    pub provider: String,
    pub custom: String,
}

impl Default for Dns {
    fn default() -> Self {
        Self {
            provider: "system".into(),
            custom: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteAccess {
    pub enabled: bool,
    pub port: u16,
    /// Serve remote access over HTTPS with a self-signed certificate.
    pub https: bool,
}

impl Default for RemoteAccess {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 43210,
            https: false,
        }
    }
}

/// Emailing finished downloads to a Kindle. The email password is kept with the other secrets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kindle {
    pub enabled: bool,
    /// The Kindle's own address, ending in @kindle.com.
    pub to: String,
    /// The address to send from, which has to be approved at Amazon.
    pub from: String,
    pub host: String,
    pub port: u16,
    /// The largest file to send. Mail grows by a third on the way, so this is below most limits.
    pub max_mb: u32,
}

impl Default for Kindle {
    fn default() -> Self {
        Self {
            enabled: false,
            to: String::new(),
            from: String::new(),
            host: "smtp.gmail.com".into(),
            port: 587,
            max_mb: 18,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub new_episodes: bool,
    pub new_chapters: bool,
    pub auto_downloads: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            new_episodes: true,
            new_chapters: true,
            auto_downloads: true,
        }
    }
}

/// Backups yomimi makes on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoBackup {
    pub enabled: bool,
    pub every_hours: u32,
    /// How many to keep. Older ones are deleted.
    pub keep: u32,
    /// None for the backups folder next to the database.
    pub folder: Option<String>,
}

impl Default for AutoBackup {
    fn default() -> Self {
        Self {
            enabled: true,
            every_hours: 24,
            keep: 7,
            folder: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BackupStatus {
    pub folder: String,
    /// Unix time of the last automatic backup that worked.
    pub last: Option<i64>,
    /// Why the latest one failed. None once one works again.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LockStatus {
    /// Whether a password is set.
    pub enabled: bool,
    pub locked: bool,
}

/// Applies what changed between `base` and `new` to `current`, so saving from a window that
/// loaded the settings a while ago doesn't undo what another one changed since.
pub fn merge_settings(
    base: &Settings,
    new: &Settings,
    current: &Settings,
) -> serde_json::Result<Settings> {
    use serde_json::{Map, Value};
    fn apply(base: &Map<String, Value>, new: Map<String, Value>, current: &mut Map<String, Value>) {
        for key in base.keys().filter(|k| !new.contains_key(*k)) {
            current.remove(key);
        }
        for (key, value) in new {
            let was = base.get(&key);
            if was == Some(&value) {
                continue;
            }
            match (was, value, current.get_mut(&key)) {
                (Some(Value::Object(was)), Value::Object(value), Some(Value::Object(now))) => {
                    apply(was, value, now)
                }
                (_, value, _) => {
                    current.insert(key, value);
                }
            }
        }
    }
    let mut merged = serde_json::to_value(current)?;
    if let (Value::Object(base), Value::Object(new), Value::Object(current)) = (
        serde_json::to_value(base)?,
        serde_json::to_value(new)?,
        &mut merged,
    ) {
        apply(&base, new, current);
    }
    serde_json::from_value(merged)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub anilist_client_id: String,
    pub mal_client_id: String,
    /// Client ID of a Simkl app registered for AUTH V2.
    pub simkl_client_id: String,
    pub shikimori_client_id: String,
    pub language: String,
    pub download_dir: Option<String>,
    pub seeding_enabled: bool,
    pub seed_ratio_limit: Option<f64>,
    pub upload_limit_kbps: Option<u32>,
    pub download_limit_kbps: Option<u32>,
    pub keep_torrents_after_watch: bool,
    pub preferred_resolution: String,
    pub autoplay_next: bool,
    pub skip_filler: bool,
    pub close_to_tray: bool,
    pub auto_skip_intro: bool,
    pub hw_encoder: Option<String>,
    pub page_cache_mb: u64,
    pub offline_mode: bool,
    /// Read and watch without saving history, progress or positions, or showing it on Discord.
    pub incognito: bool,
    pub show_adult: bool,
    pub extension_repo: String,
    pub sync_interval_min: u64,
    pub default_reader: ReaderPrefs,
    pub novel: NovelPrefs,
    pub appearance: Appearance,
    pub local: LocalLibrary,
    pub notifications: Notifications,
    /// How often to look for new chapters of manga being read and bookmarks. 0 for never.
    pub chapter_check_hours: u32,
    pub auto_download_enabled: bool,
    pub external_player: ExternalPlayer,
    pub discord: Discord,
    pub torrent_client: TorrentClient,
    pub debrid: DebridSettings,
    pub remote: RemoteAccess,
    pub dns: Dns,
    pub auto_backup: AutoBackup,
    /// Minutes without input before the app locks, when a lock password is set. 0 for never.
    pub lock_after_minutes: u32,
    pub downloads: crate::DownloadSettings,
    pub mangadex: crate::MangaDexSettings,
    pub kindle: Kindle,
    pub torrent_search: crate::TorrentSearch,
    /// Look for a new yomimi version when the app starts.
    pub check_updates: bool,
    pub shortcuts: crate::Shortcuts,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            anilist_client_id: String::new(),
            mal_client_id: String::new(),
            simkl_client_id: String::new(),
            shikimori_client_id: String::new(),
            language: "en".into(),
            download_dir: None,
            seeding_enabled: true,
            seed_ratio_limit: None,
            upload_limit_kbps: None,
            download_limit_kbps: None,
            keep_torrents_after_watch: true,
            preferred_resolution: "1080".into(),
            autoplay_next: true,
            skip_filler: false,
            close_to_tray: false,
            auto_skip_intro: false,
            hw_encoder: None,
            page_cache_mb: 2048,
            offline_mode: false,
            incognito: false,
            show_adult: false,
            extension_repo: String::new(),
            sync_interval_min: 5,
            default_reader: ReaderPrefs::default(),
            novel: NovelPrefs::default(),
            appearance: Appearance::default(),
            local: LocalLibrary::default(),
            notifications: Notifications::default(),
            chapter_check_hours: 12,
            auto_download_enabled: true,
            external_player: ExternalPlayer::default(),
            discord: Discord::default(),
            torrent_client: TorrentClient::default(),
            debrid: DebridSettings::default(),
            remote: RemoteAccess::default(),
            dns: Dns::default(),
            auto_backup: AutoBackup::default(),
            lock_after_minutes: 15,
            downloads: crate::DownloadSettings::default(),
            mangadex: crate::MangaDexSettings::default(),
            kindle: Kindle::default(),
            torrent_search: crate::TorrentSearch::default(),
            check_updates: true,
            shortcuts: crate::Shortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthState {
    pub viewer: Option<Viewer>,
    pub client_id_set: bool,
    pub pending_sync: i64,
    #[serde(default)]
    pub sync: SyncStatus,
}

/// How syncing with one list service is going, since yomimi started.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncStatus {
    /// Unix time of the last sync that worked.
    pub last_ok: Option<i64>,
    /// Why the latest sync failed. None once one works again.
    pub error: Option<String>,
}

use crate::Viewer;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KitsuState {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub pending: i64,
    #[serde(default)]
    pub sync: SyncStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MangaUpdatesState {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub pending: i64,
    #[serde(default)]
    pub sync: SyncStatus,
    /// Manga that weren't found on MangaUpdates: AniList id and title.
    pub missing: Vec<(i64, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShikimoriState {
    pub name: Option<String>,
    pub avatar: Option<String>,
    /// Whether a client secret is saved. The secret itself never leaves the backend.
    pub secret_set: bool,
    pub pending: i64,
    #[serde(default)]
    pub sync: SyncStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MalState {
    pub name: Option<String>,
    pub picture: Option<String>,
    pub client_id_set: bool,
    pub pending: i64,
    #[serde(default)]
    pub sync: SyncStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SimklState {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub client_id_set: bool,
    pub pending: i64,
    #[serde(default)]
    pub sync: SyncStatus,
    /// A login waiting for the person to enter the code on Simkl's site.
    pub login: Option<SimklLogin>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimklLogin {
    pub user_code: String,
    /// Simkl's page for entering the code, with the code filled in when Simkl allows it.
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NovelTheme {
    Dark,
    Black,
    Sepia,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NovelPrefs {
    pub font_size: u32,
    pub line_height: f64,
    pub width: u32,
    pub theme: NovelTheme,
    pub serif: bool,
    /// How fast books are read aloud. 1 is the voice's own speed.
    pub speech_rate: f64,
}

impl Default for NovelPrefs {
    fn default() -> Self {
        Self {
            font_size: 19,
            line_height: 1.7,
            width: 720,
            theme: NovelTheme::Dark,
            serif: true,
            speech_rate: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_image_filter() {
        let mut p = ReaderPrefs::default();
        assert_eq!(p.image_filter(), "none");
        p.brightness = 10;
        p.tone = ReaderTone::Invert;
        assert_eq!(
            p.image_filter(),
            "brightness(30%) invert(1) hue-rotate(180deg)"
        );
        let old: ReaderPrefs =
            serde_json::from_str(r#"{"mode":"strip","scroll_speed":3}"#).unwrap();
        assert_eq!((old.brightness, old.tone), (100, ReaderTone::Normal));
    }

    #[test]
    fn saving_an_old_copy_keeps_changes_made_elsewhere() {
        let base = Settings::default();
        let mut elsewhere = base.clone();
        elsewhere.incognito = !base.incognito;
        elsewhere.local.manga_dirs = vec!["/manga".into()];
        elsewhere.language = "fr".into();
        let mut mine = base.clone();
        mine.appearance.background_opacity = 7;
        mine.local.anime_dirs = vec!["/anime".into()];
        mine.language = "ja".into();
        let merged = merge_settings(&base, &mine, &elsewhere).unwrap();
        assert_eq!(merged.incognito, elsewhere.incognito);
        assert_eq!(merged.local.manga_dirs, ["/manga"]);
        assert_eq!(merged.local.anime_dirs, ["/anime"]);
        assert_eq!(
            (
                merged.language.as_str(),
                merged.appearance.background_opacity
            ),
            ("ja", 7)
        );
        assert_eq!(merge_settings(&base, &base, &elsewhere).unwrap(), elsewhere);
    }
}
