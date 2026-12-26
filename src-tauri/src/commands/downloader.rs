use std::collections::HashSet;

use tauri::{AppHandle, Emitter, State};
use yomimi_core::{
    BatchRequest, Chapter, DownloadPreview, DownloadSettings, ResolvedUrl, parse_ranges,
    select_chapters,
};
use yomimi_engine::download::{self, Batch};

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command(rename_all = "snake_case")]
pub async fn resolve_url(state: State<'_, AppState>, url: String) -> Result<ResolvedUrl> {
    let url = url.trim();
    if url.is_empty() {
        return err("Paste a link to a series or a chapter.");
    }
    state.check_online().await?;
    Ok(yomimi_engine::sources::resolve_url(&state.sources, &state.builtins, url).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn download_preview(
    state: State<'_, AppState>,
    source_id: String,
    entry_id: String,
) -> Result<DownloadPreview> {
    let source = state.online_source(&source_id).await?;
    let chapters = source.chapters(&entry_id).await?;
    if let Some(n) = super::bookmarks::newest(&chapters) {
        state.store.bookmark_seen(&source_id, &entry_id, n).await?;
    }
    let credit = state
        .builtins
        .get(&source_id)
        .ok()
        .map(|b| b.credit().to_string());
    Ok(DownloadPreview {
        source_name: state.source_name(&source_id),
        source_id,
        credit,
        novel: source.is_novel(),
        chapters,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn queue_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BatchRequest,
) -> Result<usize> {
    if request.series.trim().is_empty() {
        return err("The series needs a name.");
    }
    let source = state.online_source(&request.source_id).await?;
    let all = source.chapters(&request.entry_id).await?;
    let selected: Vec<Chapter> = if request.chapter_ids.is_empty() {
        let ranges = parse_ranges(request.range.as_deref().unwrap_or("all"))?;
        select_chapters(
            &all,
            &ranges,
            request.language.as_deref(),
            request.group.as_deref(),
        )
    } else {
        let wanted: HashSet<&str> = request.chapter_ids.iter().map(String::as_str).collect();
        all.iter()
            .filter(|c| wanted.contains(c.id.as_str()))
            .cloned()
            .collect()
    };
    if selected.is_empty() {
        return err("No chapters match your selection.");
    }
    let n = queue_chapters(
        &state,
        request.media_id,
        &request.source_id,
        &request.series,
        &selected,
        request.options,
    )
    .await?;
    let _ = app.emit("downloads-changed", ());
    Ok(n)
}

pub(crate) async fn queue_chapters(
    state: &AppState,
    media_id: Option<i64>,
    source_id: &str,
    series: &str,
    chapters: &[Chapter],
    options: DownloadSettings,
) -> Result<usize> {
    let batch = Batch {
        media_id,
        source_id,
        series,
        chapters,
        novel: state.manga_source(source_id).is_ok_and(|s| s.is_novel()),
        options,
    };
    let queued = download::queue_chapters(&state.store, &state.paths.downloads, batch).await?;
    state.downloads_wake.notify_one();
    Ok(queued.len())
}
