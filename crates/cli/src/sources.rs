//! Listing sources, and installing extensions.

use std::path::Path;

use anyhow::{Context, bail};
use yomimi_core::{ExtensionInfo, MediaKind, RepoExtension};

use crate::Outcome;
use crate::app::{App, is_link, print_json};
use crate::args::SourcesAction;

async fn repo(app: &App, url: Option<&str>) -> anyhow::Result<Vec<RepoExtension>> {
    app.check_online()?;
    let url = url.unwrap_or(&app.settings.extension_repo).trim();
    if url.is_empty() {
        bail!(
            "no repository is set. Set one with `yomimi-cli config set extension_repo <address>`"
        );
    }
    let mut list = app.registry.fetch_index(url).await?;
    if !app.settings.show_adult {
        list.retain(|e| !e.nsfw);
    }
    Ok(list)
}

async fn install(app: &App, what: &str) -> anyhow::Result<ExtensionInfo> {
    let info = if is_link(what) {
        app.check_online()?;
        app.registry.install_url(what).await?
    } else if what.ends_with(".lua") || Path::new(what).is_file() {
        let src = std::fs::read_to_string(what).with_context(|| format!("couldn't read {what}"))?;
        app.registry.install_source(&src)?
    } else {
        let list = repo(app, None).await?;
        let e = list
            .iter()
            .find(|e| e.id == what)
            .with_context(|| format!("your repository has no extension {what:?}"))?;
        app.registry.install_url(&e.file).await?
    };
    app.store
        .upsert_extension(&info.id, info.kind, &info.version)
        .await?;
    Ok(info)
}

/// The desktop app only reads the extensions when it starts.
fn note_restart(app: &App) {
    if matches!(yomimi_engine::lock_queue(&app.data), Ok(None)) {
        println!("Restart yomimi to use the change there too.");
    }
}

pub async fn sources(app: &App, action: Option<SourcesAction>) -> anyhow::Result<Outcome> {
    let all = || {
        let mut list = app.builtins.list();
        list.extend(app.registry.list());
        list
    };
    match action.unwrap_or(SourcesAction::List { json: false }) {
        SourcesAction::List { json: true } => print_json(&serde_json::to_value(all())?)?,
        SourcesAction::List { json: false } => {
            for s in all() {
                let kind = match s.kind {
                    _ if s.novel => "novels",
                    MediaKind::Manga => "manga",
                    MediaKind::Anime => "anime",
                };
                let state = match (&s.error, s.enabled) {
                    (Some(e), _) => format!(", broken: {e}"),
                    (None, false) => ", off".into(),
                    (None, true) => String::new(),
                };
                println!("{}  {} {} ({kind}{state})", s.id, s.name, s.version);
            }
        }
        SourcesAction::Repo { url } => {
            for e in repo(app, url.as_deref()).await? {
                println!("{}  {} {}", e.id, e.name, e.version);
            }
        }
        SourcesAction::Install { extension } => {
            let info = install(app, &extension).await?;
            println!("Installed {} {}.", info.name, info.version);
            note_restart(app);
        }
        SourcesAction::Remove { id } => {
            if yomimi_builtin::is_builtin(&id) {
                bail!("built-in sources can't be removed. Turn it off with `sources off`");
            }
            if !app.registry.list().iter().any(|e| e.id == id) {
                bail!("{id} isn't installed");
            }
            app.registry.uninstall(&id)?;
            app.store.remove_extension(&id).await?;
            println!("Removed {id}.");
            note_restart(app);
        }
        SourcesAction::On { id } => set_enabled(app, &all(), &id, true).await?,
        SourcesAction::Off { id } => set_enabled(app, &all(), &id, false).await?,
    }
    Ok(Outcome::Done)
}

async fn set_enabled(
    app: &App,
    all: &[ExtensionInfo],
    id: &str,
    enabled: bool,
) -> anyhow::Result<()> {
    if !all.iter().any(|e| e.id == id) {
        bail!("there's no source {id}. See `yomimi-cli sources`");
    }
    app.store.set_extension_enabled(id, enabled).await?;
    println!("Turned {id} {}.", if enabled { "on" } else { "off" });
    note_restart(app);
    Ok(())
}
