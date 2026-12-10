//! Manga download queue: one chapter at a time, written as CBZ.

use std::path::PathBuf;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::MangaSource;
use yomimi_media::cbz::{self, ComicInfo};

use crate::AppState;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut ticks = 0u32;
        loop {
            match state.store.next_queued().await {
                Ok(Some((d, source, chapter))) => {
                    let _ = app.emit("downloads-changed", ());
                    let res = download(&app, &state, &d.id, &d.path, d.media_id, &d.title, d.chapter, &source, &chapter).await;
                    if let Err(e) = res {
                        tracing::warn!("download {} failed: {e:#}", d.id);
                        let _ = state.store.update_download(&d.id, "failed", 0, None, Some(&format!("{e:#}"))).await;
                    }
                    let _ = app.emit("downloads-changed", ());
                    continue;
                }
                Ok(None) => {}
                Err(e) => tracing::error!("download queue error: {e:#}"),
            }
            ticks += 1;
            if ticks.is_multiple_of(20) {
                let pages = &state.hub.pages;
                if let Err(e) = pages.evict() {
                    tracing::warn!("page cache eviction failed: {e:#}");
                }
            }
            let _ = tokio::time::timeout(Duration::from_secs(30), state.downloads_wake.notified()).await;
        }
    });
}

#[allow(clippy::too_many_arguments)]
async fn download(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    path: &str,
    media_id: Option<i64>,
    title: &str,
    chapter: f64,
    source: &str,
    chapter_id: &str,
) -> anyhow::Result<()> {
    let ext = state.sources.get(source)?;
    let pages = ext.pages(chapter_id).await?;
    let total = pages.len() as i64;
    let mut images = Vec::with_capacity(pages.len());
    for (i, p) in pages.iter().enumerate() {
        images.push(state.hub.pages.fetch(p).await?);
        state.store.update_download(id, "active", i as i64 + 1, Some(total), None).await?;
        if i % 5 == 4 {
            let _ = app.emit("downloads-changed", ());
        }
    }
    let details = match media_id {
        Some(m) => state.store.cached_details(m).await?,
        None => None,
    };
    let series = details.as_ref().map(|d| d.summary.title.display()).unwrap_or_else(|| title.to_string());
    let info = ComicInfo {
        series: &series,
        number: chapter,
        title: Some(title),
        summary: details.as_ref().and_then(|d| d.description.as_deref()),
        genres: details.as_ref().map(|d| d.genres.as_slice()).unwrap_or(&[]),
        year: details.as_ref().and_then(|d| d.summary.year),
        page_count: images.len(),
        web: None,
        manga_rtl: true,
    };
    let xml = info.to_xml();
    let path = PathBuf::from(path);
    tokio::task::spawn_blocking(move || cbz::write_cbz(&path, &images, &xml)).await??;
    state.store.update_download(id, "done", total, Some(total), None).await?;
    Ok(())
}

/// Turns a title into something safe for every filesystem.
pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    let ext = trimmed
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()));
    let mut out = match ext {
        Some(ext) if trimmed.chars().count() > 120 => {
            let stem: String = trimmed.chars().take(120 - ext.len() - 1).collect();
            format!("{}.{ext}", stem.trim_end().trim_end_matches('.').trim_end())
        }
        _ => {
            let cut: String = trimmed.chars().take(120).collect();
            cut.trim_end().trim_end_matches('.').trim_end().to_string()
        }
    };
    if out.is_empty() {
        out = "untitled".into();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn long_names_keep_their_extension() {
        let name = format!("{} - 01 (1080p).mkv", "A".repeat(150));
        let out = safe_name(&name);
        assert!(out.ends_with(".mkv"), "{out}");
        assert!(out.chars().count() <= 120);
    }

    #[test]
    fn truncated_names_do_not_end_in_space_or_dot() {
        let name = format!("{} tail", "a".repeat(119));
        let out = safe_name(&name);
        assert_eq!(out, "a".repeat(119));
        let out = safe_name(&format!("{}. tail", "b".repeat(118)));
        assert!(!out.ends_with('.') && !out.ends_with(' '), "{out:?}");
    }

    #[test]
    fn cleans_separators_and_dots() {
        assert_eq!(safe_name("a/b:c"), "a_b_c");
        assert_eq!(safe_name(".."), "untitled");
        assert_eq!(safe_name("Dr. Stone"), "Dr. Stone");
    }
}
