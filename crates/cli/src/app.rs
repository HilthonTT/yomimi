use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, bail};
use yomimi_builtin::Builtins;
use yomimi_core::{MangaSource, ResolvedUrl, Settings};
use yomimi_media::pages::PageCache;
use yomimi_sources::Registry;
use yomimi_store::{Follow, Store};

/// The desktop app's folder name, from tauri.conf.json.
const IDENTIFIER: &str = "app.yomimi.desktop";

pub struct App {
    pub store: Store,
    pub data: PathBuf,
    pub downloads: PathBuf,
    pub settings: Settings,
    pub registry: Registry,
    pub builtins: Builtins,
    pub pages: PageCache,
}

impl App {
    pub async fn open(data_dir: Option<PathBuf>) -> anyhow::Result<Self> {
        let (data, cache) = match data_dir {
            Some(d) => (d.clone(), d.join("cache")),
            None => (
                dirs::data_dir()
                    .context("couldn't find your data folder. Choose one with --data-dir")?
                    .join(IDENTIFIER),
                dirs::cache_dir()
                    .context("couldn't find your cache folder. Choose a folder with --data-dir")?
                    .join(IDENTIFIER),
            ),
        };
        std::fs::create_dir_all(&data)
            .with_context(|| format!("couldn't create {}", data.display()))?;
        let store = Store::open(&data.join("yomimi.db"))
            .await
            .context("couldn't open the library")?;
        let mut settings = store.settings().await?;
        yomimi_engine::env::apply(&mut settings);
        let downloads = match &settings.download_dir {
            Some(d) => PathBuf::from(d),
            None => data.join("downloads"),
        };
        let http = yomimi_engine::dns::client(&settings.dns)?;
        let (registry, builtins) =
            yomimi_engine::sources::open(&store, &data, &settings, &http).await?;
        let pages = PageCache::new(
            cache.join("pages"),
            settings.page_cache_mb * 1024 * 1024,
            http,
        );
        Ok(Self {
            store,
            data,
            downloads,
            settings,
            registry,
            builtins,
            pages,
        })
    }

    pub fn check_online(&self) -> anyhow::Result<()> {
        if self.settings.offline_mode {
            bail!(
                "offline mode is on. Turn it off in the app, or with `yomimi-cli config set offline_mode false`"
            );
        }
        Ok(())
    }

    pub fn source(&self, id: &str) -> anyhow::Result<Arc<dyn MangaSource>> {
        yomimi_engine::sources::manga_source(&self.registry, &self.builtins, id)
    }

    pub fn source_name(&self, id: &str) -> String {
        self.builtins
            .list()
            .into_iter()
            .chain(self.registry.list())
            .find(|s| s.id == id)
            .map_or_else(|| id.to_string(), |s| s.name)
    }

    pub async fn resolve(&self, link: &str) -> anyhow::Result<ResolvedUrl> {
        self.check_online()?;
        yomimi_engine::sources::resolve_url(&self.registry, &self.builtins, link).await
    }

    pub async fn follow(&self, target: &str) -> anyhow::Result<Follow> {
        let all = self.store.follows().await?;
        let i = pick(&all, target)?;
        Ok(all.into_iter().nth(i).expect("picked from this list"))
    }
}

pub fn is_link(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// Finds a title by its number in the list, its name, or a part of its name.
fn pick(all: &[Follow], target: &str) -> anyhow::Result<usize> {
    let target = target.trim();
    if let Some(n) = target.strip_prefix('#') {
        return n
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=all.len()).contains(n))
            .map(|n| n - 1)
            .with_context(|| format!("there's no title {target}. See `yomimi-cli list`"));
    }
    let wanted = target.to_lowercase();
    let named = |test: &dyn Fn(&str) -> bool| -> Vec<usize> {
        (0..all.len())
            .filter(|i| test(&all[*i].entry.title.to_lowercase()))
            .collect()
    };
    let mut found = named(&|t| t == wanted);
    if found.is_empty() && !wanted.is_empty() {
        found = named(&|t| t.contains(&wanted));
    }
    match found[..] {
        [i] => Ok(i),
        [] => bail!("you don't follow {target:?}. See `yomimi-cli list`"),
        _ => {
            let names: Vec<String> = found
                .iter()
                .map(|i| format!("#{} {}", i + 1, all[*i].entry.title))
                .collect();
            bail!("{target:?} could be: {}", names.join(", "))
        }
    }
}

pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// Asks a question. `None` at the end of the input.
pub fn ask(question: &str) -> anyhow::Result<Option<String>> {
    print!("{question} ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    Ok((std::io::stdin().read_line(&mut line)? > 0).then(|| line.trim().to_string()))
}

pub fn yes(question: &str) -> anyhow::Result<bool> {
    let answer = ask(&format!("{question} [y/N]"))?.unwrap_or_default();
    Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
}

pub fn print_json(v: &serde_json::Value) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::SourceEntry;

    #[test]
    fn picks_titles() {
        let all: Vec<Follow> = ["Blue Box", "Blue Lock", "Lock"]
            .iter()
            .map(|t| Follow {
                source_id: "s".into(),
                entry: SourceEntry {
                    id: t.to_string(),
                    title: t.to_string(),
                    cover: None,
                },
                start: 0.0,
                auto: true,
                backup: None,
                backup_days: 2,
                latest: None,
            })
            .collect();
        assert_eq!(pick(&all, "#2").unwrap(), 1);
        assert_eq!(pick(&all, "box").unwrap(), 0);
        assert_eq!(pick(&all, "LOCK").unwrap(), 2, "a whole name wins");
        let e = pick(&all, "blue").unwrap_err().to_string();
        assert!(e.contains("#1 Blue Box, #2 Blue Lock"), "{e}");
        for bad in ["#0", "#4", "#x", "", "nope"] {
            assert!(pick(&all, bad).is_err(), "{bad}");
        }
    }
}
