//! Looks for new chapters of the manga being read and of bookmarks, for the New chapters view.

use std::collections::HashSet;
use std::time::Duration;

use futures::StreamExt;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use yomimi_core::{ChapterCheck, ChapterFeed, ListStatus, MediaKind, SourceEntry};
use yomimi_store::now;

use crate::AppState;

const NEXT_KEY: &str = "chapters_next_check";
const LAST_KEY: &str = "chapters_checked_at";
/// How many titles are asked for at once.
const AT_ONCE: usize = 3;
const HOUR: i64 = 3600;

struct Target {
    source_id: String,
    entry: SourceEntry,
    media_id: Option<i64>,
    name: String,
    /// The last chapter read, or seen for a bookmark.
    read: f64,
}

/// Manga being read, on the source its details page opens with, and every bookmark.
async fn targets(state: &AppState) -> anyhow::Result<Vec<Target>> {
    let mut out = vec![];
    for e in state.store.library(Some(MediaKind::Manga)).await? {
        if !matches!(e.status, ListStatus::Current | ListStatus::Repeating) {
            continue;
        }
        let links = state.store.source_links(e.media.id).await?;
        if let Some(l) = links
            .into_iter()
            .find(|l| state.manga_source(&l.source_id).is_ok())
        {
            out.push(Target {
                source_id: l.source_id,
                entry: SourceEntry {
                    id: l.entry_id,
                    title: l.entry_title,
                    cover: None,
                },
                media_id: Some(e.media.id),
                name: e.media.title.display(),
                read: e.progress,
            });
        }
    }
    let known: HashSet<(String, String)> = out
        .iter()
        .map(|t| (t.source_id.clone(), t.entry.id.clone()))
        .collect();
    for b in state.store.bookmarks().await? {
        if state.manga_source(&b.source_id).is_ok()
            && !known.contains(&(b.source_id.clone(), b.entry.id.clone()))
        {
            out.push(Target {
                source_id: b.source_id,
                name: b.entry.title.clone(),
                entry: b.entry,
                media_id: None,
                read: b.seen.unwrap_or(0.0),
            });
        }
    }
    Ok(out)
}

/// When to check next. Tries again sooner when nothing answered, most likely for lack of internet.
fn next_check(now: i64, every_hours: u32, reached: bool) -> i64 {
    let every = i64::from(every_hours.max(1)) * HOUR;
    now + if reached { every } else { every.min(HOUR) }
}

fn due(next: Option<i64>, now: i64, every_hours: u32) -> bool {
    // Further off than the interval means the setting or the clock was changed.
    next.is_none_or(|t| now >= t || t - now > i64::from(every_hours.max(1)) * HOUR)
}

fn body(new: &[f64]) -> String {
    match new {
        [n] => format!("Chapter {} is out", yomimi_media::cbz::trim_num(*n)),
        _ => format!("{} new chapters", new.len()),
    }
}

pub async fn check(app: &AppHandle) -> anyhow::Result<ChapterCheck> {
    let state = app.state::<AppState>();
    let state = &*state;
    let Ok(_guard) = state.chapter_check.try_lock() else {
        anyhow::bail!("Already looking for new chapters.")
    };
    let settings = state.settings().await;
    if settings.offline_mode {
        anyhow::bail!(
            "Offline mode is on. Turn it off in Settings → Data to look for new chapters."
        );
    }
    let targets = targets(state).await?;
    let total = targets.len();
    let mut result = ChapterCheck::default();
    let mut news = vec![];
    let mut found = futures::stream::iter(targets)
        .map(|t| async move {
            let chapters = match state.manga_source(&t.source_id) {
                Ok(source) => source.chapters(&t.entry.id).await,
                Err(e) => Err(e),
            };
            (t, chapters)
        })
        .buffer_unordered(AT_ONCE);
    while let Some((t, chapters)) = found.next().await {
        let chapters = match chapters {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    "checking {} on {} for new chapters failed: {e:#}",
                    t.entry.title,
                    t.source_id
                );
                result.failed += 1;
                continue;
            }
        };
        if let Some(n) = crate::commands::bookmarks::newest(&chapters) {
            state
                .store
                .bookmark_latest(&t.source_id, &t.entry.id, n)
                .await?;
        }
        let mut new = state
            .store
            .record_chapters(&t.source_id, &t.entry, t.media_id, &chapters, now())
            .await?;
        // Read elsewhere already.
        new.retain(|n| *n > t.read);
        if !new.is_empty() {
            result.updated += 1;
            news.push((t.name, new));
        }
    }
    let reached = total == 0 || result.failed < total;
    state
        .store
        .set_value(
            NEXT_KEY,
            &next_check(now(), settings.chapter_check_hours, reached).to_string(),
        )
        .await?;
    if reached {
        state.store.set_value(LAST_KEY, &now().to_string()).await?;
    }
    let _ = app.emit("chapters-changed", ());
    if settings.notifications.new_chapters {
        for (name, new) in news.iter().take(5) {
            if let Err(e) = app
                .notification()
                .builder()
                .title(name)
                .body(body(new))
                .show()
            {
                tracing::warn!("notification failed: {e:#}");
            }
        }
    }
    Ok(result)
}

async fn time(state: &AppState, key: &str) -> anyhow::Result<Option<i64>> {
    Ok(state
        .store
        .get_value(key)
        .await?
        .and_then(|v| v.parse().ok()))
}

pub async fn feed(state: &AppState) -> anyhow::Result<ChapterFeed> {
    let mut updates = state.store.chapter_updates().await?;
    for u in &mut updates {
        u.source_name = state.source_name(&u.source_id);
    }
    Ok(ChapterFeed {
        updates,
        checked_at: time(state, LAST_KEY).await?,
    })
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // After the checks that run as the app opens.
        tokio::time::sleep(Duration::from_secs(90)).await;
        loop {
            let state = app.state::<AppState>();
            let settings = state.settings().await;
            let every = settings.chapter_check_hours;
            if every > 0
                && !settings.offline_mode
                && due(
                    time(&state, NEXT_KEY).await.unwrap_or_default(),
                    now(),
                    every,
                )
                && let Err(e) = check(&app).await
            {
                tracing::warn!("looking for new chapters failed: {e:#}");
            }
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_on_schedule_and_sooner_after_a_failure() {
        assert!(due(None, 0, 12));
        let next = next_check(0, 12, true);
        assert!(!due(Some(next), next - 1, 12));
        assert!(due(Some(next), next, 12));
        assert!(
            due(Some(next), 0, 6),
            "a shorter interval applies straight away"
        );
        assert_eq!(next_check(0, 12, false), HOUR);
        assert_eq!(body(&[12.5]), "Chapter 12.5 is out");
        assert_eq!(body(&[1.0, 2.0]), "2 new chapters");
    }
}
