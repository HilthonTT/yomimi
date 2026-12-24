use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use yomimi_core::{Chapter, Grouping, LibraryEntry, OutputFormat, ReaderChapter, ReaderPrefs, SourceEntry, SourceLink};
use yomimi_media::book::bundle_folder;
use yomimi_media::pages::{PageSource, chapter_key};
use yomimi_store::DownloadJob;

use crate::AppState;
use crate::error::{Result, err};
use crate::worker::chapter_title;

#[tauri::command(rename_all = "snake_case")]
pub async fn source_search(state: State<'_, AppState>, source_id: String, query: String) -> Result<Vec<SourceEntry>> {
    let ext = state.manga_source(&source_id)?;
    Ok(ext.search(&query).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn source_chapters(state: State<'_, AppState>, source_id: String, entry_id: String) -> Result<Vec<Chapter>> {
    let ext = state.manga_source(&source_id)?;
    Ok(ext.chapters(&entry_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn source_links(state: State<'_, AppState>, media_id: i64) -> Result<Vec<SourceLink>> {
    Ok(state.store.source_links(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn link_source(state: State<'_, AppState>, link: SourceLink) -> Result<()> {
    Ok(state.store.set_source_link(&link).await?)
}

/// Prepares a chapter for the reader: from a downloaded CBZ when there is one,
/// otherwise through the page proxy.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_chapter(
    state: State<'_, AppState>,
    media_id: Option<i64>,
    source_id: String,
    chapter_id: String,
    chapter: f64,
) -> Result<ReaderChapter> {
    let key = chapter_key(&source_id, &chapter_id);
    if source_id == "local" {
        if !state.store.is_local_file(&chapter_id).await? {
            return err("This chapter isn't in your local library any more. Rescan your library and open it again.");
        }
        let path = std::path::PathBuf::from(&chapter_id);
        if !path.exists() {
            return err("This chapter's file was moved or deleted. Rescan your library to update it.");
        }
        let (source, pages) = if path.is_dir() {
            let list = tokio::task::spawn_blocking(move || yomimi_media::cbz::dir_pages(&path)).await??;
            let n = list.len();
            (PageSource::Dir(Arc::new(list)), n)
        } else {
            let p = path.clone();
            let n = tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p)).await??;
            (PageSource::Cbz(path), n)
        };
        if pages == 0 {
            return err("No images found in this chapter.");
        }
        state.hub.pages.register(&key, source, pages);
        return Ok(ReaderChapter { key, base: state.hub.base().into(), pages, offline: true });
    }
    if let Some(m) = media_id
        && let Some((job, index)) = state.store.downloaded_item(m, chapter).await?
        && let Some((source, pages)) = offline_pages(&job, index).await?
    {
        state.hub.pages.register(&key, source, pages);
        return Ok(ReaderChapter { key, base: state.hub.base().into(), pages, offline: true });
    }
    if state.settings().await.offline_mode {
        return err("This chapter isn't downloaded and offline mode is on.");
    }
    let ext = state.manga_source(&source_id)?;
    let pages = ext.pages(&chapter_id).await?;
    if pages.is_empty() {
        return err("The source returned no pages for this chapter.");
    }
    let n = pages.len();
    state.hub.pages.register(&key, PageSource::Remote(Arc::new(pages)), n);
    Ok(ReaderChapter { key, base: state.hub.base().into(), pages: n, offline: false })
}

/// Saves the page; reaching the last page marks the chapter read.
#[tauri::command(rename_all = "snake_case")]
pub async fn reader_progress(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    chapter: f64,
    page: f64,
    pages: usize,
) -> Result<Option<LibraryEntry>> {
    if state.incognito().await {
        return Ok(state.store.entry(media_id).await?);
    }
    let page = page.max(0.0);
    super::history::record(&state, media_id, chapter, Some(page), Some(pages as f64)).await;
    let whole = page.floor() as usize;
    let entry = state.store.entry(media_id).await?;
    let progress = entry.as_ref().map(|e| e.progress).unwrap_or(0.0);
    if pages > 0 && whole + 1 >= pages {
        if chapter > progress {
            let media = super::anime::summary(&state, media_id).await?;
            let e = state.store.set_progress(&media, chapter, None).await?;
            let _ = app.emit("library-changed", ());
            return Ok(Some(e));
        }
        return Ok(entry);
    }
    if chapter > progress {
        match entry {
            Some(_) => state.store.set_position(media_id, Some(page)).await?,
            None => {
                let media = super::anime::summary(&state, media_id).await?;
                state.store.set_progress(&media, progress, Some(page)).await?;
                let _ = app.emit("library-changed", ());
            }
        }
    }
    Ok(state.store.entry(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reader_prefs(state: State<'_, AppState>, media_id: Option<i64>) -> Result<ReaderPrefs> {
    let saved = match media_id {
        Some(m) => state.store.reader_prefs(m).await?,
        None => None,
    };
    Ok(saved.unwrap_or(state.settings().await.default_reader))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_reader_prefs(state: State<'_, AppState>, media_id: Option<i64>, prefs: ReaderPrefs) -> Result<()> {
    match media_id {
        Some(m) => state.store.set_reader_prefs(m, &prefs).await?,
        None => {
            let mut s = state.settings.write().await;
            s.default_reader = prefs;
            state.store.save_settings(&s).await?;
        }
    }
    Ok(())
}

async fn offline_pages(job: &DownloadJob, index: usize) -> Result<Option<(PageSource, usize)>> {
    let path = PathBuf::from(&job.download.path);
    let multi = job.items.len() > 1;
    let folder = bundle_folder(index, &chapter_title(&job.items[index]));
    let found = match job.download.format {
        OutputFormat::Cbz if path.is_file() => {
            let p = path.clone();
            if multi {
                let f = folder.clone();
                let n = tokio::task::spawn_blocking(move || yomimi_media::cbz::folder_page_count(&p, &f)).await??;
                Some((PageSource::CbzFolder(path, folder), n))
            } else {
                let n = tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p)).await??;
                Some((PageSource::Cbz(path), n))
            }
        }
        OutputFormat::Raw if path.is_dir() => {
            let dir = if multi { path.join(folder) } else { path };
            let list = tokio::task::spawn_blocking(move || yomimi_media::cbz::dir_pages(&dir)).await?.unwrap_or_default();
            let n = list.len();
            Some((PageSource::Dir(Arc::new(list)), n))
        }
        _ => None,
    };
    Ok(found.filter(|(_, n)| *n > 0))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn download_chapters(
    state: State<'_, AppState>,
    media_id: i64,
    source_id: String,
    chapters: Vec<Chapter>,
) -> Result<usize> {
    let media = super::anime::summary(&state, media_id).await?;
    let mut options = state.settings().await.downloads;
    // Novels can have hundreds of short chapters, so they go in one book.
    if options.grouping == Grouping::Chapter && state.manga_source(&source_id).is_ok_and(|s| s.is_novel()) {
        options.grouping = Grouping::Bundle;
    }
    // The library tracks downloads by chapter number, so one version of each chapter is enough.
    let chapters = yomimi_core::dedupe_chapters(&chapters, None);
    let n = super::downloader::queue_chapters(&state, Some(media_id), &source_id, &media.title.display(), &chapters, options).await?;
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn downloaded_chapters(state: State<'_, AppState>, media_id: i64) -> Result<Vec<f64>> {
    Ok(state.store.downloaded_numbers(media_id).await?)
}
