use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::{Context, bail};
use yomimi_core::{ExtensionInfo, MediaKind, RepoExtension};

use crate::{Http, LinkMatch, LuaExtension};

#[derive(Clone)]
pub struct Registry {
    dir: PathBuf,
    http: Http,
    inner: Arc<RwLock<Inner>>,
}

#[derive(Default)]
struct Inner {
    loaded: HashMap<String, Arc<LuaExtension>>,
    failed: Vec<(PathBuf, String)>,
    disabled: std::collections::HashSet<String>,
}

impl Registry {
    pub fn new(dir: PathBuf, http: Http) -> Self {
        Self {
            dir,
            http,
            inner: Default::default(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// (Re)loads every `.lua` file in the extensions directory.
    pub fn reload(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut loaded = HashMap::new();
        let mut failed = Vec::new();
        let mut paths: Vec<_> = std::fs::read_dir(&self.dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "lua"))
            .collect();
        paths.sort();
        for path in paths {
            match LuaExtension::load(&path, self.http.clone()) {
                Ok(ext) => {
                    loaded.insert(ext.id.clone(), Arc::new(ext));
                }
                Err(e) => {
                    tracing::warn!("failed to load {}: {e:#}", path.display());
                    failed.push((path, format!("{e:#}")));
                }
            }
        }
        let mut inner = self.inner.write().unwrap();
        inner.loaded = loaded;
        inner.failed = failed;
        Ok(())
    }

    pub fn set_disabled(&self, ids: impl IntoIterator<Item = String>) {
        self.inner.write().unwrap().disabled = ids.into_iter().collect();
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) {
        let mut inner = self.inner.write().unwrap();
        if enabled {
            inner.disabled.remove(id);
        } else {
            inner.disabled.insert(id.to_string());
        }
    }

    pub fn list(&self) -> Vec<ExtensionInfo> {
        let inner = self.inner.read().unwrap();
        let mut out: Vec<_> = inner
            .loaded
            .values()
            .map(|e| ExtensionInfo {
                id: e.id.clone(),
                name: e.name.clone(),
                kind: e.kind,
                version: e.version.clone(),
                enabled: !inner.disabled.contains(&e.id),
                error: None,
                builtin: false,
                novel: e.novel,
            })
            .collect();
        out.extend(inner.failed.iter().map(|(p, err)| {
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            ExtensionInfo {
                id: stem.clone(),
                name: stem,
                kind: MediaKind::Manga,
                version: "?".into(),
                enabled: false,
                error: Some(err.clone()),
                builtin: false,
                novel: false,
            }
        }));
        out.sort_by_key(|e| e.name.to_lowercase());
        out
    }

    pub fn get(&self, id: &str) -> anyhow::Result<Arc<LuaExtension>> {
        let inner = self.inner.read().unwrap();
        if inner.disabled.contains(id) {
            bail!("extension {id} is disabled");
        }
        inner
            .loaded
            .get(id)
            .cloned()
            .with_context(|| format!("extension {id} is not installed"))
    }

    pub fn enabled(&self, kind: MediaKind) -> Vec<Arc<LuaExtension>> {
        let inner = self.inner.read().unwrap();
        let mut v: Vec<_> = inner
            .loaded
            .values()
            .filter(|e| e.kind == kind && !inner.disabled.contains(&e.id))
            .cloned()
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    pub async fn resolve_url(&self, link: &str) -> Option<(Arc<LuaExtension>, LinkMatch)> {
        let parsed = url::Url::parse(link.trim()).ok()?;
        for ext in self
            .enabled(MediaKind::Manga)
            .into_iter()
            .filter(|e| e.handles(&parsed))
        {
            match ext.resolve_url(link.trim()).await {
                Ok(Some(found)) => return Some((ext, found)),
                Ok(None) => {}
                Err(e) => tracing::warn!("{} couldn't read the link: {e:#}", ext.id),
            }
        }
        None
    }

    /// Validates the script by loading it, then saves it as `{id}.lua`.
    pub fn install_source(&self, src: &str) -> anyhow::Result<ExtensionInfo> {
        let probe = LuaExtension::from_source(src, PathBuf::from("new.lua"), self.http.clone())?;
        if probe.id.starts_with("template-") {
            anyhow::bail!(
                "This is one of the unmodified templates, which point at example.com. \
                 Copy it, change its id, name and URLs to a real site, then install your copy."
            );
        }
        if probe.id.starts_with("builtin:") {
            anyhow::bail!(
                "Extension ids can't start with builtin:, which is reserved for sources inside yomimi."
            );
        }
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(format!("{}.lua", probe.id));
        std::fs::write(&path, src)?;
        self.reload()?;
        self.list()
            .into_iter()
            .find(|e| e.id == probe.id)
            .context("extension vanished after install")
    }

    pub async fn install_url(&self, url: &str) -> anyhow::Result<ExtensionInfo> {
        let res = self.http.client.get(url).send().await.context(
            "Couldn't download the extension. Check the link and your internet connection",
        )?;
        let status = res.status();
        if !status.is_success() {
            bail!(
                "Couldn't download the extension from that link (HTTP {}). Check that the link is correct.",
                status.as_u16()
            );
        }
        let src = res
            .text()
            .await
            .context("The download of the extension was cut off. Try again")?;
        self.install_source(&src)
    }

    pub fn uninstall(&self, id: &str) -> anyhow::Result<()> {
        let path = {
            let inner = self.inner.read().unwrap();
            match inner.loaded.get(id) {
                Some(e) => e.path.clone(),
                None => {
                    if Path::new(id).file_name() != Some(std::ffi::OsStr::new(id)) {
                        bail!("invalid extension id {id:?}");
                    }
                    self.dir.join(format!("{id}.lua"))
                }
            }
        };
        if path.starts_with(&self.dir) && path.exists() {
            std::fs::remove_file(&path)?;
        }
        // Installed again, it starts out enabled.
        self.set_enabled(id, true);
        self.reload()
    }

    /// Fetches a repository's `index.json`, resolving each `file` against the index URL.
    pub async fn fetch_index(&self, index_url: &str) -> anyhow::Result<Vec<RepoExtension>> {
        let base = url::Url::parse(index_url.trim())
            .context("That repository address isn't a valid link. It should start with https:// and end in index.json")?;
        let res = self
            .http
            .client
            .get(base.clone())
            .send()
            .await
            .context("Couldn't reach the extension repository")?;
        let status = res.status();
        if !status.is_success() {
            bail!(
                "Couldn't load the extension list from that repository (HTTP {}). Check the repository address.",
                status.as_u16()
            );
        }
        let mut list: Vec<RepoExtension> = res
            .json()
            .await
            .context("That address doesn't point to an extension list (index.json). Check the repository address")?;
        for e in &mut list {
            e.file = base.join(&e.file)?.to_string();
        }
        Ok(list)
    }
}
