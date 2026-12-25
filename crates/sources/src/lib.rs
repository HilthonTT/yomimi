//! Sandboxed Lua extension host. Each extension is one `.lua` file returning a table.

mod helpers;
pub mod net;
mod registry;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use mlua::{Function, Lua, LuaOptions, LuaSerdeExt, StdLib, Table, Value, ffi};
use serde::de::DeserializeOwned;
use yomimi_core::{
    AnimeSource, Chapter, ChapterText, EpisodeQuery, MangaSource, MediaKind, PageUrl, SourceEntry,
    StreamCandidate, StreamKind,
};

pub use net::Http;
pub use registry::Registry;

const CALL_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 60 });
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const HOOK_INSTRUCTIONS: i32 = 1000;

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn deadline_after(timeout: Duration) -> u64 {
    now_ms().saturating_add(timeout.as_millis() as u64)
}

unsafe extern "C-unwind" fn deadline_hook(state: *mut ffi::lua_State, _ar: *mut ffi::lua_Debug) {
    let expired = unsafe {
        let deadline = *(ffi::lua_getextraspace(state) as *const *const AtomicU64);
        !deadline.is_null() && now_ms() >= (*deadline).load(Ordering::Relaxed)
    };
    unsafe {
        if expired {
            ffi::lua_sethook(state, Some(deadline_hook), ffi::LUA_MASKCOUNT, 1);
            ffi::luaL_error(state, c"extension ran for too long".as_ptr());
        } else if ffi::lua_gethookcount(state) != HOOK_INSTRUCTIONS {
            ffi::lua_sethook(
                state,
                Some(deadline_hook),
                ffi::LUA_MASKCOUNT,
                HOOK_INSTRUCTIONS,
            );
        }
    }
}

pub struct LuaExtension {
    pub id: String,
    pub name: String,
    pub kind: MediaKind,
    pub version: String,
    /// Whether its chapters are text instead of page images.
    pub novel: bool,
    pub path: PathBuf,
    headers: BTreeMap<String, String>,
    hosts: Vec<String>,
    lua: Lua,
    module: Table,
    lock: tokio::sync::Mutex<()>,
    deadline: Box<AtomicU64>,
    http: Http,
}

impl LuaExtension {
    pub fn load(path: &Path, http: Http) -> anyhow::Result<Self> {
        let src =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::from_source(&src, path.to_path_buf(), http)
    }

    pub fn from_source(src: &str, path: PathBuf, http: Http) -> anyhow::Result<Self> {
        let deadline = Box::new(AtomicU64::new(deadline_after(CALL_TIMEOUT)));
        // No io, os, package or debug: extensions can't touch files or run programs.
        let lua = Lua::new_with(
            StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE,
            LuaOptions::default(),
        )?;
        let deadline_ptr: *const AtomicU64 = &*deadline;
        unsafe {
            lua.exec_raw::<()>((), |state| {
                *(ffi::lua_getextraspace(state) as *mut *const AtomicU64) = deadline_ptr;
                ffi::lua_sethook(
                    state,
                    Some(deadline_hook),
                    ffi::LUA_MASKCOUNT,
                    HOOK_INSTRUCTIONS,
                );
            })?;
        }
        lua.set_memory_limit(MEMORY_LIMIT)?;
        let globals = lua.globals();
        for name in ["dofile", "loadfile", "load", "require", "collectgarbage"] {
            globals.raw_set(name, Value::Nil)?;
        }
        helpers::install(&lua, http.clone())?;

        let chunk_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let module: Table = lua
            .load(src)
            .set_name(format!("@{chunk_name}"))
            .eval()
            .map_err(|e| anyhow!("{e}"))
            .context("extension must return a table")?;

        let id: String = module.get("id").context("extension is missing `id`")?;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            bail!("extension id must be non-empty and use only letters, digits, '-' or '_'");
        }
        let kind: String = module.get("kind").context("extension is missing `kind`")?;
        let kind = MediaKind::parse(&kind).context("`kind` must be \"anime\" or \"manga\"")?;
        let version: String = module
            .get("version")
            .context("extension is missing `version`")?;
        let name: Option<String> = module.get("name")?;
        let headers: Option<BTreeMap<String, String>> = module.get("headers")?;
        let hosts: Vec<String> = module
            .get::<Option<Vec<String>>>("hosts")
            .context("`hosts` must be a list of domain names")?
            .unwrap_or_default()
            .into_iter()
            .map(|h| normalize_host(&h))
            .filter(|h| !h.is_empty())
            .collect();
        let resolves = matches!(module.get::<Value>("resolve_url")?, Value::Function(_));
        if resolves && hosts.is_empty() {
            bail!("an extension that defines `resolve_url` must list its sites in `hosts`");
        }

        let novel =
            kind == MediaKind::Manga && matches!(module.get::<Value>("text")?, Value::Function(_));
        let required: &[&str] = match kind {
            MediaKind::Manga if novel => &["search", "chapters"],
            MediaKind::Manga => &["search", "chapters", "pages"],
            MediaKind::Anime => &["episode"],
        };
        for f in required {
            if !matches!(module.get::<Value>(*f)?, Value::Function(_)) {
                bail!("{kind:?} extension must define function `{f}`");
            }
        }

        Ok(Self {
            name: name.unwrap_or_else(|| id.clone()),
            id,
            kind,
            version,
            novel,
            path,
            headers: headers.unwrap_or_default(),
            hosts: if resolves { hosts } else { Vec::new() },
            lua,
            module,
            lock: tokio::sync::Mutex::new(()),
            deadline,
            http,
        })
    }

    async fn call<T: DeserializeOwned>(
        &self,
        func: &str,
        arg: impl mlua::IntoLuaMulti,
    ) -> anyhow::Result<T> {
        self.call_or(func, arg, serde_json::json!([])).await
    }

    async fn call_or<T: DeserializeOwned>(
        &self,
        func: &str,
        arg: impl mlua::IntoLuaMulti,
        empty: serde_json::Value,
    ) -> anyhow::Result<T> {
        let _guard = self.lock.lock().await;
        let f: Function = self.module.get(func)?;
        self.deadline
            .store(deadline_after(CALL_TIMEOUT), Ordering::Relaxed);
        let out: Value = tokio::time::timeout(CALL_TIMEOUT, f.call_async(arg))
            .await
            .map_err(|_| anyhow!("The \"{}\" extension took too long to answer ({func}). The site may be slow or down.", self.name))?
            .map_err(|e| {
                tracing::warn!("{}.{func} failed: {e}", self.id);
                let first = e.to_string().lines().next().unwrap_or_default().trim().to_string();
                anyhow!("The \"{}\" extension failed ({func}): {first}. Try updating the extension, or tell its author.", self.name)
            })?;
        if out.is_nil() {
            return serde_json::from_value(empty).map_err(|_| {
                anyhow!(
                    "The \"{}\" extension returned nothing from {func}. It may be outdated.",
                    self.name
                )
            });
        }
        if let Value::Table(t) = &out
            && t.is_empty()
        {
            return Ok(serde_json::from_value(empty)?);
        }
        self.lua
            .from_value(out)
            .map_err(|e| anyhow!("The \"{}\" extension returned data yomimi can't use from {func} ({e}). It may be outdated.", self.name))
    }

    pub fn default_headers(&self) -> &BTreeMap<String, String> {
        &self.headers
    }

    pub fn handles(&self, link: &url::Url) -> bool {
        let Some(host) = link.host_str().map(normalize_host) else {
            return false;
        };
        self.hosts
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
    }

    pub async fn resolve_url(&self, link: &str) -> anyhow::Result<Option<LinkMatch>> {
        let found: Option<LinkMatch> = self
            .call_or("resolve_url", link.to_string(), serde_json::Value::Null)
            .await?;
        Ok(found.filter(|m| !m.id.trim().is_empty()))
    }
}

fn normalize_host(h: &str) -> String {
    let h = h.trim().trim_end_matches('.').to_ascii_lowercase();
    h.strip_prefix("www.").map(str::to_string).unwrap_or(h)
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct LinkMatch {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub chapter: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum RawText {
    Html(String),
    Full(ChapterText),
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum RawPage {
    Url(String),
    Full(PageUrl),
}

#[async_trait::async_trait]
impl MangaSource for LuaExtension {
    fn id(&self) -> &str {
        &self.id
    }

    async fn search(&self, query: &str) -> anyhow::Result<Vec<SourceEntry>> {
        self.call("search", query.to_string()).await
    }

    async fn chapters(&self, entry_id: &str) -> anyhow::Result<Vec<Chapter>> {
        let mut ch: Vec<Chapter> = self.call("chapters", entry_id.to_string()).await?;
        ch.sort_by(|a, b| a.number.total_cmp(&b.number));
        Ok(ch)
    }

    fn is_novel(&self) -> bool {
        self.novel
    }

    async fn text(&self, chapter_id: &str) -> anyhow::Result<ChapterText> {
        if !self.novel {
            bail!("The \"{}\" extension has no text chapters.", self.name);
        }
        let text = match self
            .call_or("text", chapter_id.to_string(), serde_json::Value::Null)
            .await?
        {
            Some(RawText::Html(html)) => ChapterText { html, url: None },
            Some(RawText::Full(t)) => t,
            None => ChapterText {
                html: String::new(),
                url: None,
            },
        };
        if text.html.trim().is_empty() {
            bail!(
                "The \"{}\" extension found no text in this chapter. The site may have changed, or the chapter may need an account.",
                self.name
            );
        }
        Ok(text)
    }

    async fn text_images(&self, urls: Vec<String>) -> Vec<Option<PageUrl>> {
        let mut seen = HashMap::new();
        let mut out = Vec::with_capacity(urls.len());
        for url in urls {
            out.push(match self.http.check_link(&url, false, &mut seen).await {
                Ok(()) => Some(PageUrl {
                    url,
                    headers: self.headers.clone(),
                }),
                Err(e) => {
                    tracing::warn!("{}: leaving out an image: {e}", self.id);
                    None
                }
            });
        }
        out
    }

    async fn pages(&self, chapter_id: &str) -> anyhow::Result<Vec<PageUrl>> {
        if self.novel {
            bail!(
                "The \"{}\" extension has text chapters, not pages.",
                self.name
            );
        }
        let raw: Vec<RawPage> = self.call("pages", chapter_id.to_string()).await?;
        let mut seen = HashMap::new();
        let mut pages = Vec::with_capacity(raw.len());
        for p in raw {
            let mut page = match p {
                RawPage::Url(url) => PageUrl {
                    url,
                    headers: BTreeMap::new(),
                },
                RawPage::Full(p) => p,
            };
            if let Err(e) = self.http.check_link(&page.url, false, &mut seen).await {
                bail!(
                    "The \"{}\" extension gave a page link yomimi won't open: {e}.",
                    self.name
                );
            }
            for (k, v) in &self.headers {
                page.headers.entry(k.clone()).or_insert_with(|| v.clone());
            }
            pages.push(page);
        }
        Ok(pages)
    }
}

#[async_trait::async_trait]
impl AnimeSource for LuaExtension {
    fn id(&self) -> &str {
        &self.id
    }

    async fn episode(&self, query: &EpisodeQuery) -> anyhow::Result<Vec<StreamCandidate>> {
        let arg = self.lua.to_value(query)?;
        let found: Vec<StreamCandidate> = self.call("episode", arg).await?;
        let mut seen = HashMap::new();
        let mut out = Vec::with_capacity(found.len());
        for c in found {
            match self
                .http
                .check_link(&c.url, c.kind == StreamKind::Magnet, &mut seen)
                .await
            {
                Ok(()) => out.push(c),
                Err(e) => tracing::warn!("{}: skipping stream {:?}: {e}", self.id, c.title),
            }
        }
        for c in &mut out {
            for (k, v) in &self.headers {
                c.headers.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
