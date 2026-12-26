//! The built-in sources and the Lua extensions together.

use std::path::Path;
use std::sync::Arc;

use anyhow::bail;
use yomimi_builtin::{Builtins, UrlTarget};
use yomimi_core::{MangaSource, ResolvedUrl, Settings, SourceEntry};
use yomimi_sources::Registry;
use yomimi_store::Store;

/// Loads the installed extensions and the built-in sources, with the ones that were turned off.
pub async fn open(
    store: &Store,
    data: &Path,
    settings: &Settings,
    http: &reqwest::Client,
) -> anyhow::Result<(Registry, Builtins)> {
    let sources = Registry::new(
        data.join("extensions"),
        crate::dns::extension_client(&settings.dns)?,
    );
    sources.reload()?;
    let mut disabled = vec![];
    for e in sources.list() {
        if !store.extension_enabled(&e.id).await? {
            disabled.push(e.id.clone());
        }
        if e.error.is_none() {
            store.upsert_extension(&e.id, e.kind, &e.version).await?;
        }
    }
    sources.set_disabled(disabled);

    let builtins = Builtins::new(http.clone());
    builtins.configure(settings);
    let mut disabled = vec![];
    for e in builtins.list() {
        if !store.extension_enabled(&e.id).await? {
            disabled.push(e.id.clone());
        }
        store.upsert_extension(&e.id, e.kind, &e.version).await?;
    }
    builtins.set_disabled(disabled);
    Ok((sources, builtins))
}

pub fn manga_source(
    sources: &Registry,
    builtins: &Builtins,
    id: &str,
) -> anyhow::Result<Arc<dyn MangaSource>> {
    if yomimi_builtin::is_builtin(id) {
        return Ok(builtins.get(id)?);
    }
    Ok(sources.get(id)?)
}

/// Finds the source a link belongs to, and the series it points to.
pub async fn resolve_url(
    sources: &Registry,
    builtins: &Builtins,
    url: &str,
) -> anyhow::Result<ResolvedUrl> {
    let Some((source, target)) = builtins.resolve_url(url) else {
        if let Some(name) = builtins.disabled_match(url) {
            bail!("{name} is turned off. Turn it on in Settings → Downloads.");
        }
        if let Some((ext, found)) = sources.resolve_url(url).await {
            return Ok(ResolvedUrl {
                source_id: ext.id.clone(),
                source_name: ext.name.clone(),
                entry: SourceEntry {
                    id: found.id,
                    title: found.title,
                    cover: found.cover,
                },
                chapter_id: found.chapter,
            });
        }
        bail!(
            "yomimi doesn't recognise this link. Paste a MangaDex link or a link to a site one of your extensions supports, or search a source instead."
        );
    };
    let (entry, chapter_id) = match target {
        UrlTarget::Series(id) => (source.entry(&id).await?, None),
        UrlTarget::Chapter(id) => (source.chapter_series(&id).await?, Some(id)),
    };
    Ok(ResolvedUrl {
        source_id: source.id().to_string(),
        source_name: source.name().to_string(),
        entry,
        chapter_id,
    })
}
