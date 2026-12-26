//! Looks for new chapters of followed titles and downloads them.

use std::collections::{BTreeMap, HashMap};

use futures::StreamExt;
use yomimi_core::{Chapter, num_str};
use yomimi_engine::download::{Batch, queue_chapters};
use yomimi_engine::follow::{self, Found, From};
use yomimi_store::Follow;

use crate::Outcome;
use crate::app::{App, count, interactive, yes};
use crate::args::Check;
use crate::queue::{self, Finished};

/// How many titles are asked for at once.
const AT_ONCE: usize = 3;

fn numbers(list: impl Iterator<Item = f64>) -> String {
    let all: Vec<String> = list.map(num_str).collect();
    if all.len() > 12 {
        format!(
            "{} … {}",
            all[..6].join(", "),
            all[all.len() - 3..].join(", ")
        )
    } else {
        all.join(", ")
    }
}

fn describe(app: &App, f: &Follow, found: &Found) {
    if let Some(p) = &found.problem {
        eprintln!("{}: {p}", f.entry.title);
    }
    if !found.new.is_empty() {
        println!(
            "{}: {} ({})",
            f.entry.title,
            count(found.new.len(), "new chapter"),
            numbers(found.new.iter().map(|n| n.chapter.number))
        );
    }
    if let (Some(b), false) = (&f.backup, found.waiting.is_empty()) {
        println!(
            "{}: {} only on {} so far, waiting {} for the main source",
            f.entry.title,
            numbers(found.waiting.iter().copied()),
            app.source_name(&b.source_id),
            count(f.backup_days as usize, "day")
        );
    }
}

pub async fn check(app: &App, args: Check) -> anyhow::Result<Outcome> {
    app.check_online()?;
    let follows = match &args.target {
        Some(t) => vec![app.follow(t).await?],
        None => app.store.follows().await?,
    };
    if follows.is_empty() {
        println!("You don't follow anything yet. Add a title with `yomimi-cli search`.");
        return Ok(Outcome::Done);
    }
    let from = args.from.map_or(From::Start, From::Chapter);
    let results: Vec<(Follow, anyhow::Result<Found>)> = futures::stream::iter(follows)
        .map(|f| async move {
            let found = follow::find(&app.store, |id| app.source(id), &f, from, !args.dry_run);
            let found = found.await;
            (f, found)
        })
        .buffered(AT_ONCE)
        .collect()
        .await;

    let mut unreachable = 0;
    let mut wanted = vec![];
    let mut nothing_new = true;
    for (f, found) in results {
        let found = match found {
            Ok(found) => found,
            Err(e) => {
                eprintln!("{}: {e:#}", f.entry.title);
                unreachable += 1;
                continue;
            }
        };
        describe(app, &f, &found);
        if found.new.is_empty() {
            continue;
        }
        nothing_new = false;
        if args.dry_run {
            continue;
        }
        let named = args.target.is_some();
        let download = if args.download {
            if !(named || f.auto) {
                println!("  not downloaded: name the title to download it");
            }
            named || f.auto
        } else {
            interactive() && yes("  Download?")?
        };
        if download {
            wanted.push((f, found));
        }
    }
    if nothing_new && unreachable == 0 {
        println!("No new chapters.");
    }

    let mut outcome = Outcome::Done;
    if !wanted.is_empty() {
        let mut queued = HashMap::new();
        for (f, found) in wanted {
            queued.extend(
                queue(app, &f, found)
                    .await?
                    .into_iter()
                    .map(|id| (id, f.clone())),
            );
        }
        let mut finished = queue::drain(app).await?;
        if !finished.stopped {
            use_backups(app, &queued, &mut finished).await?;
        }
        finished.print();
        outcome = finished.outcome();
    }
    if outcome == Outcome::Done && unreachable > 0 {
        outcome = Outcome::Partly;
    }
    Ok(outcome)
}

async fn queue_from(
    app: &App,
    f: &Follow,
    source_id: &str,
    chapters: &[Chapter],
) -> anyhow::Result<Vec<String>> {
    let batch = Batch {
        media_id: None,
        source_id,
        series: &f.entry.title,
        chapters,
        novel: app.source(source_id)?.is_novel(),
        options: queue::options(app),
    };
    queue_chapters(&app.store, &app.downloads, batch).await
}

async fn queue(app: &App, f: &Follow, found: Found) -> anyhow::Result<Vec<String>> {
    let mut by_source: BTreeMap<String, Vec<Chapter>> = BTreeMap::new();
    for n in found.new {
        by_source.entry(n.source_id).or_default().push(n.chapter);
    }
    let mut ids = vec![];
    for (source_id, chapters) in by_source {
        ids.extend(queue_from(app, f, &source_id, &chapters).await?);
        for c in chapters {
            app.store
                .mark_follow_chapter(&f.source_id, &f.entry.id, c.number, true)
                .await?;
        }
    }
    Ok(ids)
}

/// Downloads chapters that failed from the backup source instead, when it has them.
async fn use_backups(
    app: &App,
    queued: &HashMap<String, Follow>,
    finished: &mut Finished,
) -> anyhow::Result<()> {
    let mut again = false;
    let mut lists: HashMap<(String, String), Vec<Chapter>> = HashMap::new();
    for job in std::mem::take(&mut finished.failed) {
        let backup = queued
            .get(&job.download.id)
            .filter(|f| f.source_id == job.source_id && queue::replaceable(&job))
            .and_then(|f| Some((f, f.backup.as_ref()?)));
        let Some((f, b)) = backup else {
            finished.failed.push(job);
            continue;
        };
        let key = (b.source_id.clone(), b.entry_id.clone());
        if !lists.contains_key(&key) {
            let list = match app.source(&b.source_id) {
                Ok(s) => s.chapters(&b.entry_id).await,
                Err(e) => Err(e),
            };
            let list = list.unwrap_or_else(|e| {
                eprintln!("{}: backup source: {e:#}", f.entry.title);
                vec![]
            });
            lists.insert(key.clone(), list);
        }
        let Some(chapter) = lists[&key].iter().find(|c| c.number == job.items[0].number) else {
            finished.failed.push(job);
            continue;
        };
        println!(
            "  trying {} for {} {}",
            app.source_name(&b.source_id),
            f.entry.title,
            job.download.label
        );
        // It saves to the same file, so the failed download makes room for it.
        queue::forget(app, &job).await?;
        queue_from(app, f, &b.source_id, std::slice::from_ref(chapter)).await?;
        again = true;
    }
    if again {
        let more = queue::drain(app).await?;
        finished.done += more.done;
        finished.failed.extend(more.failed);
        finished.stopped |= more.stopped;
        finished.elsewhere |= more.elsewhere;
    }
    Ok(())
}
