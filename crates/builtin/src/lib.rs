pub mod limiter;
pub mod mangadex;
pub mod torrents;

use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use anyhow::{Context, bail};
use yomimi_core::{ExtensionInfo, MangaSource, MediaKind, Settings, SourceEntry};

pub const PREFIX: &str = "builtin:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlTarget {
    Series(String),
    Chapter(String),
}

#[async_trait::async_trait]
pub trait BuiltinSource: MangaSource {
    fn name(&self) -> &str;
    fn credit(&self) -> &str;
    fn resolve_url(&self, url: &str) -> Option<UrlTarget>;
    async fn entry(&self, entry_id: &str) -> anyhow::Result<SourceEntry>;
    async fn chapter_series(&self, chapter_id: &str) -> anyhow::Result<SourceEntry>;
    fn configure(&self, _settings: &Settings) {}
}

pub fn is_builtin(id: &str) -> bool {
    id.starts_with(PREFIX)
}

pub struct Builtins {
    sources: Vec<Arc<dyn BuiltinSource>>,
    disabled: RwLock<HashSet<String>>,
}

impl Builtins {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with(vec![Arc::new(mangadex::MangaDex::new(http))])
    }

    pub fn with(sources: Vec<Arc<dyn BuiltinSource>>) -> Self {
        Self {
            sources,
            disabled: Default::default(),
        }
    }

    pub fn configure(&self, settings: &Settings) {
        for s in &self.sources {
            s.configure(settings);
        }
    }

    pub fn set_disabled(&self, ids: impl IntoIterator<Item = String>) {
        *self.disabled.write().unwrap() = ids.into_iter().collect();
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) {
        let mut d = self.disabled.write().unwrap();
        if enabled {
            d.remove(id);
        } else {
            d.insert(id.to_string());
        }
    }

    fn is_enabled(&self, id: &str) -> bool {
        !self.disabled.read().unwrap().contains(id)
    }

    pub fn list(&self) -> Vec<ExtensionInfo> {
        self.sources
            .iter()
            .map(|s| ExtensionInfo {
                id: s.id().to_string(),
                name: s.name().to_string(),
                kind: MediaKind::Manga,
                version: env!("CARGO_PKG_VERSION").to_string(),
                enabled: self.is_enabled(s.id()),
                error: None,
                builtin: true,
                novel: false,
            })
            .collect()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.sources.iter().any(|s| s.id() == id)
    }

    pub fn get(&self, id: &str) -> anyhow::Result<Arc<dyn BuiltinSource>> {
        let s = self
            .sources
            .iter()
            .find(|s| s.id() == id)
            .with_context(|| format!("unknown built-in source {id}"))?;
        if !self.is_enabled(id) {
            bail!("{} is turned off in Settings", s.name());
        }
        Ok(s.clone())
    }

    pub fn resolve_url(&self, url: &str) -> Option<(Arc<dyn BuiltinSource>, UrlTarget)> {
        self.sources
            .iter()
            .filter(|s| self.is_enabled(s.id()))
            .find_map(|s| s.resolve_url(url).map(|t| (s.clone(), t)))
    }

    pub fn disabled_match(&self, url: &str) -> Option<String> {
        self.sources
            .iter()
            .find(|s| !self.is_enabled(s.id()) && s.resolve_url(url).is_some())
            .map(|s| s.name().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_enables_and_resolves() {
        let b = Builtins::new(reqwest::Client::new());
        let list = b.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "builtin:mangadex");
        assert!(list[0].builtin && list[0].enabled);
        assert!(is_builtin(&list[0].id));
        let url = "https://mangadex.org/title/0a580438-bc72-4503-940b-12a5da881b56/kimi";
        assert!(b.resolve_url(url).is_some());
        b.set_enabled("builtin:mangadex", false);
        assert!(b.resolve_url(url).is_none());
        assert_eq!(b.disabled_match(url).as_deref(), Some("MangaDex"));
        assert!(b.get("builtin:mangadex").is_err());
        assert!(!b.list()[0].enabled);
        b.set_disabled(vec![]);
        assert!(b.get("builtin:mangadex").is_ok());
        assert!(b.get("builtin:nope").is_err());
    }
}
