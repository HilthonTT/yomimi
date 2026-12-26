//! Finding, following and downloading titles.

use anyhow::{Context, bail};
use futures::StreamExt;
use yomimi_core::{MediaKind, SourceEntry, num_str, parse_ranges, select_chapters};
use yomimi_engine::download::{Batch, queue_chapters};
use yomimi_store::{Backup, Follow};

use crate::Outcome;
use crate::app::{App, ask, count, interactive, is_link, print_json};
use crate::args::{Add, Download, Edit, Search, Start};
use crate::queue;

/// Before every chapter, also ones without a number.
const EVERYTHING: f64 = -1.0;

pub async fn search(app: &App, args: Search) -> anyhow::Result<Outcome> {
    app.check_online()?;
    let ids: Vec<String> = match &args.source {
        Some(id) => {
            app.source(id)?;
            vec![id.clone()]
        }
        None => app
            .builtins
            .list()
            .into_iter()
            .chain(app.registry.list())
            .filter(|s| s.enabled && s.kind == MediaKind::Manga)
            .map(|s| s.id)
            .collect(),
    };
    if ids.is_empty() {
        bail!("every source is turned off. See `yomimi-cli sources`");
    }
    let asked = ids.len();
    let query = args.query.as_str();
    let answers: Vec<_> = futures::stream::iter(ids)
        .map(|id| async move {
            let found = match app.source(&id) {
                Ok(s) => s.search(query).await,
                Err(e) => Err(e),
            };
            (id, found)
        })
        .buffered(6)
        .collect()
        .await;
    let mut results: Vec<(String, SourceEntry)> = vec![];
    let mut failed = 0;
    for (id, found) in answers {
        match found {
            Ok(list) => {
                results.extend(list.into_iter().take(args.limit).map(|e| (id.clone(), e)));
            }
            Err(e) => {
                eprintln!("{}: {e:#}", app.source_name(&id));
                failed += 1;
            }
        }
    }
    if failed == asked {
        bail!("no source could be searched");
    }
    let outcome = if failed > 0 {
        Outcome::Partly
    } else {
        Outcome::Done
    };
    if args.json {
        let list: Vec<_> = results
            .iter()
            .map(|(id, e)| serde_json::json!({ "source_id": id, "id": e.id, "title": e.title, "cover": e.cover }))
            .collect();
        print_json(&list.into())?;
        return Ok(outcome);
    }
    if results.is_empty() {
        println!("Nothing found.");
        return Ok(outcome);
    }
    if args.add.is_none() {
        for (i, (id, e)) in results.iter().enumerate() {
            println!("{:>3}  {}  ({})", i + 1, e.title, app.source_name(id));
        }
    }
    let choice = match args.add {
        Some(n) => Some(n),
        None if interactive() => match ask("Follow which? (number, or Enter for none)")? {
            Some(a) if !a.is_empty() => Some(a.parse().context("that isn't a number")?),
            _ => None,
        },
        None => None,
    };
    if let Some(n) = choice {
        let (source_id, entry) = n
            .checked_sub(1)
            .and_then(|i| results.into_iter().nth(i))
            .with_context(|| format!("there's no result {n}"))?;
        follow(app, source_id, entry, args.start, None, 2, true).await?;
    }
    Ok(outcome)
}

async fn backup_from(app: &App, link: &str) -> anyhow::Result<Backup> {
    let r = app.resolve(link).await.context("backup source")?;
    Ok(Backup {
        source_id: r.source_id,
        entry_id: r.entry.id,
        title: r.entry.title,
    })
}

/// Chapters after the returned one count as new.
fn start_after(start: Start, newest: Option<f64>) -> f64 {
    match start.from {
        Some(n) => n.next_down(),
        None if start.all => EVERYTHING,
        None => newest.unwrap_or(EVERYTHING),
    }
}

async fn follow(
    app: &App,
    source_id: String,
    entry: SourceEntry,
    start: Start,
    backup: Option<Backup>,
    backup_days: u32,
    auto: bool,
) -> anyhow::Result<()> {
    let known = app.store.bookmarks().await?;
    if known
        .iter()
        .any(|b| b.source_id == source_id && b.entry.id == entry.id)
    {
        bail!(
            "{} is already in your list. Change it with `yomimi-cli edit`",
            entry.title
        );
    }
    let chapters = app
        .source(&source_id)?
        .chapters(&entry.id)
        .await
        .with_context(|| format!("couldn't get the chapters of {}", entry.title))?;
    let newest = chapters.iter().map(|c| c.number).reduce(f64::max);
    let f = Follow {
        start: start_after(start, newest),
        source_id,
        entry,
        auto,
        backup,
        backup_days,
        latest: newest,
    };
    app.store.save_follow(&f).await?;
    let new = chapters.iter().filter(|c| c.number > f.start).count();
    println!(
        "Following {} on {}{}.",
        f.entry.title,
        app.source_name(&f.source_id),
        newest.map_or(String::new(), |n| format!(
            ", now at chapter {}",
            num_str(n)
        ))
    );
    if new > 0 {
        println!("Download what's out already with `yomimi-cli check --download`.");
    }
    Ok(())
}

pub async fn add(app: &App, args: Add) -> anyhow::Result<Outcome> {
    let mut found = app.resolve(&args.link).await?;
    if let Some(t) = args.title {
        found.entry.title = t;
    }
    let backup = match &args.backup {
        Some(link) => Some(backup_from(app, link).await?),
        None => None,
    };
    follow(
        app,
        found.source_id,
        found.entry,
        args.start,
        backup,
        args.backup_days,
        !args.manual,
    )
    .await?;
    Ok(Outcome::Done)
}

pub async fn list(app: &App, json: bool) -> anyhow::Result<Outcome> {
    let all = app.store.follows().await?;
    if json {
        print_json(&serde_json::to_value(&all)?)?;
        return Ok(Outcome::Done);
    }
    if all.is_empty() {
        println!("You don't follow anything yet. Add a title with `yomimi-cli search`.");
    }
    for (i, f) in all.iter().enumerate() {
        let mut notes = vec![app.source_name(&f.source_id)];
        if let Some(n) = f.latest {
            notes.push(format!("chapter {}", num_str(n)));
        }
        if let Some(b) = &f.backup {
            notes.push(format!("backup {}", app.source_name(&b.source_id)));
        }
        if !f.auto {
            notes.push("manual".into());
        }
        println!("#{:<3} {}  ({})", i + 1, f.entry.title, notes.join(", "));
    }
    Ok(Outcome::Done)
}

/// A followed title, or the one a link points to, with the chapter of a chapter link.
async fn find(app: &App, target: &str) -> anyhow::Result<(String, SourceEntry, Option<String>)> {
    if is_link(target) {
        let r = app.resolve(target).await?;
        return Ok((r.source_id, r.entry, r.chapter_id));
    }
    let f = app.follow(target).await?;
    Ok((f.source_id, f.entry, None))
}

pub async fn chapters(app: &App, target: &str, json: bool) -> anyhow::Result<Outcome> {
    app.check_online()?;
    let (source_id, entry, _) = find(app, target).await?;
    let mut list = app.source(&source_id)?.chapters(&entry.id).await?;
    list.sort_by(|a, b| a.number.total_cmp(&b.number));
    if json {
        print_json(&serde_json::to_value(&list)?)?;
        return Ok(Outcome::Done);
    }
    for c in &list {
        let extra: Vec<&str> = [&c.title, &c.group, &c.language]
            .into_iter()
            .filter_map(|v| v.as_deref())
            .filter(|v| !v.trim().is_empty())
            .collect();
        println!("{:>7}  {}", num_str(c.number), extra.join(" · "));
    }
    println!("{} of {}", count(list.len(), "chapter"), entry.title);
    Ok(Outcome::Done)
}

pub async fn edit(app: &App, args: Edit) -> anyhow::Result<Outcome> {
    let mut f = app.follow(&args.target).await?;
    if args.start.all || args.start.from.is_some() {
        f.start = start_after(args.start, None);
    }
    if let Some(link) = &args.backup {
        f.backup = Some(backup_from(app, link).await?);
    }
    if args.no_backup {
        f.backup = None;
    }
    if let Some(days) = args.backup_days {
        f.backup_days = days;
    }
    if args.auto || args.manual {
        f.auto = args.auto;
    }
    app.store.save_follow(&f).await?;
    println!("Saved {}.", f.entry.title);
    Ok(Outcome::Done)
}

pub async fn remove(app: &App, target: &str) -> anyhow::Result<Outcome> {
    let f = app.follow(target).await?;
    app.store.remove_bookmark(&f.source_id, &f.entry.id).await?;
    println!("Stopped following {}. Its files are kept.", f.entry.title);
    Ok(Outcome::Done)
}

pub async fn download(app: &App, args: Download) -> anyhow::Result<Outcome> {
    app.check_online()?;
    let (source_id, entry, chapter) = find(app, &args.target).await?;
    let source = app.source(&source_id)?;
    let all = source.chapters(&entry.id).await?;
    let selected = match (&args.chapters, &chapter) {
        (Some(range), _) => select_chapters(
            &all,
            &parse_ranges(range)?,
            args.language.as_deref(),
            args.group.as_deref(),
        ),
        (None, Some(id)) => all.into_iter().filter(|c| c.id == *id).collect(),
        (None, None) => bail!("say which chapters, like --chapters 1-10 or --chapters all"),
    };
    if selected.is_empty() {
        bail!("no chapters match");
    }
    let mut options = queue::options(app);
    if let Some(f) = args.format {
        options.format = f.into();
    }
    if let Some(g) = args.group_by {
        options.grouping = g.into();
    }
    println!("{}: {}", entry.title, count(selected.len(), "chapter"));
    let batch = Batch {
        media_id: None,
        source_id: &source_id,
        series: &entry.title,
        chapters: &selected,
        novel: source.is_novel(),
        options,
    };
    queue_chapters(&app.store, &app.downloads, batch).await?;
    let finished = queue::drain(app).await?;
    finished.print();
    Ok(finished.outcome())
}

pub async fn status(app: &App) -> anyhow::Result<Outcome> {
    let jobs = app.store.downloads().await?;
    let state = |s: &str| jobs.iter().filter(|d| d.state == s).count();
    println!("Data:       {}", app.data.display());
    println!("Downloads:  {}", app.downloads.join("manga").display());
    println!("Format:     {}", app.settings.downloads.format.label());
    println!("Following:  {}", app.store.follows().await?.len());
    println!("Queued:     {}", state("queued") + state("active"));
    println!("Failed:     {}", state("failed"));
    println!(
        "Kindle:     {}",
        if app.settings.kindle.enabled {
            app.settings.kindle.to.as_str()
        } else {
            "off"
        }
    );
    Ok(Outcome::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_following_starts() {
        let from = |n| Start {
            from: Some(n),
            all: false,
        };
        assert!(5.0 > start_after(from(5.0), Some(9.0)));
        assert!(4.9 < start_after(from(5.0), Some(9.0)));
        assert!(0.0 > start_after(from(0.0), None));
        assert_eq!(start_after(Start::default(), Some(9.0)), 9.0);
        let all = Start {
            from: None,
            all: true,
        };
        assert!(0.0 > start_after(all, Some(9.0)));
    }
}
