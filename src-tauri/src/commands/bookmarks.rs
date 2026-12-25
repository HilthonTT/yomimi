use futures::StreamExt;
use tauri::{AppHandle, State};
use yomimi_core::{Bookmark, Chapter, ChapterCheck, ChapterFeed, SourceEntry};

use crate::AppState;
use crate::error::Result;

pub(crate) fn newest(chapters: &[Chapter]) -> Option<f64> {
    chapters
        .iter()
        .map(|c| c.number)
        .filter(|n| n.is_finite())
        .reduce(f64::max)
}

async fn named(state: &AppState) -> anyhow::Result<Vec<Bookmark>> {
    let mut list = state.store.bookmarks().await?;
    for b in &mut list {
        b.source_name = state.source_name(&b.source_id);
    }
    Ok(list)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn bookmarks(state: State<'_, AppState>) -> Result<Vec<Bookmark>> {
    Ok(named(&state).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_bookmark(
    state: State<'_, AppState>,
    source_id: String,
    entry: SourceEntry,
    latest: Option<f64>,
) -> Result<()> {
    state.store.add_bookmark(&source_id, &entry, latest).await?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_bookmark(
    state: State<'_, AppState>,
    source_id: String,
    entry_id: String,
) -> Result<()> {
    state.store.remove_bookmark(&source_id, &entry_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn chapter_feed(state: State<'_, AppState>) -> Result<ChapterFeed> {
    Ok(crate::chapters::feed(&state).await?)
}

/// Looks for new chapters now and waits for the result.
#[tauri::command]
pub async fn check_chapters(app: AppHandle) -> Result<ChapterCheck> {
    Ok(crate::chapters::check(&app).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_bookmarks(state: State<'_, AppState>) -> Result<Vec<Bookmark>> {
    state.check_online().await?;
    let list = state.store.bookmarks().await?;
    let state = &*state;
    let found: Vec<(Bookmark, anyhow::Result<Option<f64>>)> = futures::stream::iter(list)
        .map(|b| async move {
            let latest = match state.manga_source(&b.source_id) {
                Ok(source) => source.chapters(&b.entry.id).await.map(|c| newest(&c)),
                Err(e) => Err(e),
            };
            (b, latest)
        })
        .buffer_unordered(4)
        .collect()
        .await;
    for (b, latest) in found {
        match latest {
            Ok(Some(n)) => {
                state
                    .store
                    .bookmark_latest(&b.source_id, &b.entry.id, n)
                    .await?
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(
                "checking {} on {} failed: {e:#}",
                b.entry.title,
                b.source_id
            ),
        }
    }
    Ok(named(state).await?)
}
