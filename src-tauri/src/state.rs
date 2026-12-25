use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use tauri::{AppHandle, Manager};
use tokio::sync::RwLock;
use yomimi_anilist::AniList;
use yomimi_builtin::Builtins;
use yomimi_core::{AnimeSource, MangaSource, MediaKind, Settings, Viewer};
use yomimi_media::pages::PageCache;
use yomimi_media::{MediaHub, Tools, TorrentEngine};
use yomimi_sources::Registry;
use yomimi_store::Store;

use crate::token;

pub struct Paths {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub downloads: PathBuf,
    pub logs: PathBuf,
}

impl Paths {
    pub fn manga_dir(&self) -> PathBuf {
        self.downloads.join("manga")
    }

    pub fn covers_dir(&self) -> PathBuf {
        self.data.join("covers")
    }
}

pub struct AppState {
    pub store: Store,
    pub http: reqwest::Client,
    pub anilist: AniList,
    pub sources: Registry,
    pub builtins: Builtins,
    pub hub: Arc<MediaHub>,
    pub paths: Paths,
    pub settings: RwLock<Settings>,
    pub token: RwLock<Option<String>>,
    pub login_started: std::sync::Mutex<Option<std::time::Instant>>,
    pub viewer: RwLock<Option<Viewer>>,
    pub downloads_wake: tokio::sync::Notify,
    pub jobs: crate::worker::Jobs,
    pub scanning: std::sync::atomic::AtomicBool,
    pub airing: RwLock<std::collections::HashMap<i64, yomimi_core::AiringStatus>>,
    pub airing_wake: tokio::sync::Notify,
    pub first_seen: std::sync::Mutex<std::collections::HashMap<(i64, i64), i64>>,
    pub presence: crate::presence::Presence,
    pub external: std::sync::Mutex<Option<crate::external::Running>>,
    pub queue: std::sync::Mutex<Option<crate::external::Queue>>,
    pub client:
        tokio::sync::Mutex<Option<(yomimi_core::TorrentClient, Arc<yomimi_clients::Client>)>>,
    pub remote: crate::remote::Remote,
    pub cast: crate::cast::Cast,
    pub sync: crate::sync::SyncHealth,
    pub lock: crate::lock::Lock,
    /// Held while looking for new chapters.
    pub chapter_check: tokio::sync::Mutex<()>,
    /// Why the last automatic backup failed. Held while one is written, so two never overlap.
    pub backup_error: tokio::sync::Mutex<Option<String>>,
    /// Held while talking to AniList about the list, so a pull never sees a half-finished push.
    pub anilist_lock: tokio::sync::Mutex<()>,
    pub mal: yomimi_mal::Mal,
    pub mal_login: std::sync::Mutex<Option<crate::mal::PendingLogin>>,
    pub mal_user: RwLock<Option<yomimi_mal::MalUser>>,
    pub mal_lock: tokio::sync::Mutex<()>,
    pub kitsu: yomimi_kitsu::Kitsu,
    pub kitsu_lock: tokio::sync::Mutex<()>,
    pub mangaupdates: yomimi_mangaupdates::MangaUpdates,
    pub mangaupdates_lock: tokio::sync::Mutex<()>,
    pub shikimori: yomimi_shikimori::Shikimori,
    pub shikimori_lock: tokio::sync::Mutex<()>,
    pub shikimori_login: std::sync::Mutex<Option<crate::mal::PendingLogin>>,
    pub simkl: yomimi_simkl::Simkl,
    pub simkl_lock: tokio::sync::Mutex<()>,
    pub simkl_login: std::sync::Mutex<Option<crate::simkl::PendingLogin>>,
    pub novels: std::sync::Mutex<
        std::collections::HashMap<
            String,
            (std::path::PathBuf, Arc<yomimi_media::novel::BookIndex>),
        >,
    >,
}

impl AppState {
    pub async fn token(&self) -> Option<String> {
        self.token.read().await.clone()
    }

    pub async fn settings(&self) -> Settings {
        self.settings.read().await.clone()
    }

    /// Whether what is read and watched should leave no trace. Checked wherever progress is saved
    /// on its own; changes made by hand, like marking a chapter read, still count.
    pub async fn incognito(&self) -> bool {
        self.settings.read().await.incognito
    }

    pub fn manga_source(&self, id: &str) -> anyhow::Result<Arc<dyn MangaSource>> {
        if yomimi_builtin::is_builtin(id) {
            return Ok(self.builtins.get(id)?);
        }
        Ok(self.sources.get(id)?)
    }

    /// Fails in offline mode. Call it before asking anything online.
    pub async fn check_online(&self) -> anyhow::Result<()> {
        if self.settings().await.offline_mode {
            anyhow::bail!("Offline mode is on. Turn it off in Settings → Data.");
        }
        Ok(())
    }

    /// A source that's about to be asked for something.
    pub async fn online_source(&self, id: &str) -> anyhow::Result<Arc<dyn MangaSource>> {
        self.check_online().await?;
        self.manga_source(id)
    }

    pub async fn anime_sources(&self) -> Vec<(String, String, Arc<dyn AnimeSource>)> {
        let sites = self.settings().await.torrent_search.sites;
        let mut out: Vec<(String, String, Arc<dyn AnimeSource>)> = self
            .sources
            .enabled(MediaKind::Anime)
            .into_iter()
            .map(|e| (e.id.clone(), e.name.clone(), e as Arc<dyn AnimeSource>))
            .collect();
        for s in yomimi_builtin::torrents::sources(&sites, &self.http) {
            out.push((s.id().to_string(), s.name().to_string(), Arc::new(s)));
        }
        out
    }

    pub fn torrent_in_use(&self, torrent: usize) -> bool {
        self.hub.torrent_in_use(torrent)
            || self
                .external
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|r| r.torrent_id == Some(torrent))
    }

    pub fn source_name(&self, id: &str) -> String {
        if yomimi_builtin::is_builtin(id) {
            return self
                .builtins
                .get(id)
                .map(|s| s.name().to_string())
                .unwrap_or_else(|_| id.to_string());
        }
        self.sources
            .list()
            .into_iter()
            .find(|e| e.id == id)
            .map(|e| e.name)
            .unwrap_or_else(|| id.to_string())
    }
}

/// Sidecars sit next to the main executable in bundles and in `target/*` during dev.
fn sidecar(name: &str) -> PathBuf {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(&file)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(file))
}

pub async fn init(app: &AppHandle) -> anyhow::Result<AppState> {
    let data = app.path().app_data_dir()?;
    let cache = app.path().app_cache_dir()?;
    let logs = app.path().app_log_dir()?;
    std::fs::create_dir_all(&data).with_context(|| {
        format!(
            "yomimi couldn't create its data folder at {}",
            data.display()
        )
    })?;
    std::fs::create_dir_all(&cache).with_context(|| {
        format!(
            "yomimi couldn't create its cache folder at {}",
            cache.display()
        )
    })?;

    let store = Store::open(&data.join("yomimi.db"))
        .await
        .context("opening database")?;
    store.requeue_interrupted().await?;
    let mut settings = store.settings().await?;
    if settings.anilist_client_id.is_empty()
        && let Some(id) = option_env!("YOMIMI_ANILIST_CLIENT_ID")
    {
        settings.anilist_client_id = id.to_string();
    }
    if settings.simkl_client_id.is_empty()
        && let Some(id) = option_env!("YOMIMI_SIMKL_CLIENT_ID")
    {
        settings.simkl_client_id = id.to_string();
    }

    let fallback = data.join("downloads");
    let downloads = match settings.download_dir.as_ref().map(PathBuf::from) {
        Some(dir) => match std::fs::create_dir_all(&dir) {
            Ok(()) => dir,
            Err(e) => {
                tracing::warn!("download folder {} is unavailable: {e}", dir.display());
                let notice = format!(
                    "Your download folder ({}) isn't available, so yomimi is using its default folder for now. Reconnect the drive and restart yomimi, or pick another folder in Settings → Playback.",
                    dir.display()
                );
                let h = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    let _ = tauri::Emitter::emit(&h, "toast", notice);
                });
                fallback
            }
        },
        None => fallback,
    };
    std::fs::create_dir_all(&downloads).with_context(|| {
        format!(
            "yomimi couldn't create its download folder at {}",
            downloads.display()
        )
    })?;

    let http = crate::dns::client(&settings.dns)?;

    let sources = Registry::new(
        data.join("extensions"),
        crate::dns::extension_client(&settings.dns)?,
    );
    sources.reload()?;
    let disabled: Vec<String> = {
        let mut v = vec![];
        for e in sources.list() {
            if !store.extension_enabled(&e.id).await? {
                v.push(e.id.clone());
            }
            if e.error.is_none() {
                store.upsert_extension(&e.id, e.kind, &e.version).await?;
            }
        }
        v
    };
    sources.set_disabled(disabled);

    let builtins = Builtins::new(http.clone());
    builtins.configure(&settings);
    let mut builtin_off = vec![];
    for e in builtins.list() {
        if !store.extension_enabled(&e.id).await? {
            builtin_off.push(e.id.clone());
        }
        store.upsert_extension(&e.id, e.kind, &e.version).await?;
    }
    builtins.set_disabled(builtin_off);

    let torrents =
        TorrentEngine::new(downloads.join("anime"), data.join("torrents"), http.clone()).await?;
    torrents.set_limits(settings.upload_limit_kbps, settings.download_limit_kbps);
    let pages = PageCache::new(
        cache.join("pages"),
        settings.page_cache_mb * 1024 * 1024,
        http.clone(),
    );
    let tools = Tools {
        ffmpeg: sidecar("ffmpeg"),
        ffprobe: sidecar("ffprobe"),
    };
    tracing::info!("ffmpeg: {}", tools.ffmpeg.display());
    let hub = Arc::new(MediaHub::new(tools, torrents, pages));
    *hub.background.write().unwrap() = settings
        .appearance
        .background
        .as_deref()
        .and_then(|n| crate::commands::settings::background_path(&data, n));
    *hub.covers.write().unwrap() = data.join("covers");
    hub.set_encoder(settings.hw_encoder.clone()).await;
    yomimi_media::server::start(hub.clone()).await.context(
        "yomimi couldn't start its media server. Close other copies of yomimi and try again",
    )?;

    let token = token::load(&data).await;
    let http_mal = http.clone();
    let http_kitsu = http.clone();
    let http_simkl = http.clone();
    let http_shikimori = http.clone();
    let http_mangaupdates = http.clone();
    Ok(AppState {
        store,
        anilist: AniList::new(http.clone()),
        http,
        sources,
        builtins,
        hub,
        lock: crate::lock::Lock::new(&data),
        chapter_check: Default::default(),
        paths: Paths {
            data,
            cache,
            downloads,
            logs,
        },
        settings: RwLock::new(settings),
        token: RwLock::new(token),
        login_started: Default::default(),
        viewer: RwLock::new(None),
        downloads_wake: tokio::sync::Notify::new(),
        jobs: Default::default(),
        scanning: Default::default(),
        airing: Default::default(),
        airing_wake: tokio::sync::Notify::new(),
        first_seen: Default::default(),
        presence: crate::presence::Presence::new(),
        external: Default::default(),
        queue: Default::default(),
        client: Default::default(),
        remote: Default::default(),
        cast: Default::default(),
        sync: Default::default(),
        backup_error: Default::default(),
        anilist_lock: tokio::sync::Mutex::new(()),
        mal: yomimi_mal::Mal::new(http_mal),
        mal_login: Default::default(),
        mal_user: RwLock::new(None),
        mal_lock: tokio::sync::Mutex::new(()),
        kitsu: yomimi_kitsu::Kitsu::new(http_kitsu),
        kitsu_lock: tokio::sync::Mutex::new(()),
        mangaupdates: yomimi_mangaupdates::MangaUpdates::new(http_mangaupdates),
        mangaupdates_lock: tokio::sync::Mutex::new(()),
        shikimori: yomimi_shikimori::Shikimori::new(http_shikimori),
        shikimori_lock: tokio::sync::Mutex::new(()),
        shikimori_login: Default::default(),
        simkl: yomimi_simkl::Simkl::new(http_simkl),
        simkl_lock: tokio::sync::Mutex::new(()),
        simkl_login: Default::default(),
        novels: Default::default(),
    })
}
