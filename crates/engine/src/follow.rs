//! Finds the new chapters of a followed title, on its source and its backup source.

use std::sync::Arc;

use yomimi_core::{Chapter, MangaSource, dedupe_chapters};
use yomimi_store::{Follow, FollowChapter, Store, now};

const DAY: i64 = 86_400;

/// A chapter to download, and the source to take it from.
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub source_id: String,
    pub chapter: Chapter,
}

#[derive(Debug, Default)]
pub struct Found {
    /// In reading order.
    pub new: Vec<New>,
    /// Chapters that only the backup has, while the main source still has time.
    pub waiting: Vec<f64>,
    /// A source that couldn't be asked, when the other one could.
    pub problem: Option<String>,
}

/// Where to look for new chapters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum From {
    /// After where following the title started.
    Start,
    /// From this chapter on, including it.
    Chapter(f64),
}

impl From {
    fn includes(self, f: &Follow, n: f64) -> bool {
        match self {
            From::Start => n > f.start,
            From::Chapter(first) => n >= first,
        }
    }
}

/// Splits chapters into the ones to download now and the ones to wait for.
fn sort_out(
    f: &Follow,
    main: &[Chapter],
    backup: &[Chapter],
    known: &[FollowChapter],
    from: From,
    now: i64,
) -> (Vec<New>, Vec<f64>) {
    let seen = |n: f64| known.iter().find(|k| k.number == n);
    let wanted = |n: f64| from.includes(f, n) && !seen(n).is_some_and(|k| k.queued);
    let mut new: Vec<New> = dedupe_chapters(main, None)
        .into_iter()
        .filter(|c| wanted(c.number))
        .map(|chapter| New {
            source_id: f.source_id.clone(),
            chapter,
        })
        .collect();
    let mut waiting = vec![];
    if let Some(b) = &f.backup {
        for chapter in dedupe_chapters(backup, None) {
            let n = chapter.number;
            // Chapters without a number can't be matched between sources.
            if n == 0.0 || !wanted(n) || main.iter().any(|c| c.number == n) {
                continue;
            }
            let since = seen(n).map_or(now, |k| k.first_seen);
            if now - since >= i64::from(f.backup_days) * DAY {
                new.push(New {
                    source_id: b.source_id.clone(),
                    chapter,
                });
            } else {
                waiting.push(n);
            }
        }
    }
    new.sort_by(|a, b| a.chapter.number.total_cmp(&b.chapter.number));
    waiting.sort_by(f64::total_cmp);
    (new, waiting)
}

/// Asks the sources of a title for new chapters. With `remember`, the time the main source has to
/// catch up with the backup starts running.
pub async fn find(
    store: &Store,
    source: impl Fn(&str) -> anyhow::Result<Arc<dyn MangaSource>>,
    f: &Follow,
    from: From,
    remember: bool,
) -> anyhow::Result<Found> {
    let ask = async |source_id: &str, entry_id: &str| source(source_id)?.chapters(entry_id).await;
    let main = ask(&f.source_id, &f.entry.id).await;
    let backup = match &f.backup {
        Some(b) => Some(ask(&b.source_id, &b.entry_id).await),
        None => None,
    };
    let (main, backup, problem) = match (main, backup) {
        (Ok(m), None) => (m, vec![], None),
        (Ok(m), Some(Ok(b))) => (m, b, None),
        (Ok(m), Some(Err(e))) => (m, vec![], Some(format!("backup source: {e:#}"))),
        (Err(e), Some(Ok(b))) => (vec![], b, Some(format!("main source: {e:#}"))),
        (Err(e), _) => return Err(e),
    };
    let known = store.follow_chapters(&f.source_id, &f.entry.id).await?;
    let (new, waiting) = sort_out(f, &main, &backup, &known, from, now());
    if remember {
        let newest = main.iter().map(|c| c.number).reduce(f64::max);
        if let Some(n) = newest {
            store.bookmark_latest(&f.source_id, &f.entry.id, n).await?;
        }
        for n in &waiting {
            store
                .mark_follow_chapter(&f.source_id, &f.entry.id, *n, false)
                .await?;
        }
    }
    Ok(Found {
        new,
        waiting,
        problem,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::{PageUrl, SourceEntry};
    use yomimi_store::Backup;

    struct Site(&'static str, Option<Vec<f64>>);

    #[async_trait::async_trait]
    impl MangaSource for Site {
        fn id(&self) -> &str {
            self.0
        }
        async fn search(&self, _: &str) -> anyhow::Result<Vec<SourceEntry>> {
            Ok(vec![])
        }
        async fn chapters(&self, _: &str) -> anyhow::Result<Vec<Chapter>> {
            let numbers = self
                .1
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("{} is down", self.0))?;
            Ok(numbers.iter().map(|n| chapter(*n)).collect())
        }
        async fn pages(&self, _: &str) -> anyhow::Result<Vec<PageUrl>> {
            Ok(vec![])
        }
    }

    fn chapter(number: f64) -> Chapter {
        Chapter {
            id: number.to_string(),
            number,
            title: None,
            volume: None,
            group: None,
            date: None,
            language: None,
        }
    }

    fn follow() -> Follow {
        Follow {
            source_id: "main".into(),
            entry: SourceEntry {
                id: "1".into(),
                title: "T".into(),
                cover: None,
            },
            start: 2.0,
            auto: true,
            backup: Some(Backup {
                source_id: "backup".into(),
                entry_id: "1".into(),
                title: "T".into(),
            }),
            backup_days: 2,
            latest: None,
        }
    }

    fn numbers(new: &[New]) -> Vec<(&str, f64)> {
        new.iter()
            .map(|n| (n.source_id.as_str(), n.chapter.number))
            .collect()
    }

    #[test]
    fn the_backup_waits_for_the_main_source() {
        let f = follow();
        let main = [1.0, 2.0, 3.0, 4.0].map(chapter);
        let backup = [3.0, 5.0, 6.0, 0.0].map(chapter);
        let known = |number, queued, first_seen| FollowChapter {
            number,
            queued,
            first_seen,
        };
        let now = 10 * DAY;
        let (new, waiting) = sort_out(&f, &main, &backup, &[], From::Start, now);
        assert_eq!(numbers(&new), [("main", 3.0), ("main", 4.0)]);
        assert_eq!(waiting, [5.0, 6.0]);

        let seen = [
            known(3.0, true, 0),
            known(5.0, false, now - 2 * DAY),
            known(6.0, false, now - DAY),
        ];
        let (new, waiting) = sort_out(&f, &main, &backup, &seen, From::Start, now);
        assert_eq!(numbers(&new), [("main", 4.0), ("backup", 5.0)]);
        assert_eq!(waiting, [6.0]);

        let (new, _) = sort_out(&f, &main, &[], &seen, From::Chapter(2.0), now);
        assert_eq!(numbers(&new), [("main", 2.0), ("main", 4.0)]);
    }

    #[tokio::test]
    async fn a_source_that_is_down_is_reported() {
        let store = Store::in_memory().await.unwrap();
        let mut f = follow();
        store.save_follow(&f).await.unwrap();
        let main_down = |id: &str| -> anyhow::Result<Arc<dyn MangaSource>> {
            Ok(Arc::new(match id {
                "main" => Site("main", None),
                _ => Site("backup", Some(vec![3.0])),
            }))
        };
        let found = find(&store, main_down, &f, From::Start, false)
            .await
            .unwrap();
        assert!(found.new.is_empty() && found.waiting == [3.0]);
        assert!(found.problem.unwrap().contains("main is down"));
        assert!(
            store.follow_chapters("main", "1").await.unwrap().is_empty(),
            "a dry run doesn't start the wait"
        );
        find(&store, main_down, &f, From::Start, true)
            .await
            .unwrap();
        assert_eq!(store.follow_chapters("main", "1").await.unwrap().len(), 1);
        f.backup = None;
        assert!(
            find(&store, main_down, &f, From::Start, true)
                .await
                .is_err()
        );
    }
}
