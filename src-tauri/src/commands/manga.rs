use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use yomimi_core::{Chapter, LibraryEntry, MangaSource, ReaderChapter, ReaderPrefs, SourceEntry, SourceLink};
use yomimi_media::pages::{PageSource, chapter_key};

use crate::AppState;
use crate::error::{Result, err};
use crate::worker::safe_name;

#[tauri::command(rename_all = "snake_case")]
pub async fn source_search(state: State<'_, AppState>, source_id: String, query: String) -> Result<Vec<SourceEntry>> {
    let ext = state.sources.get(&source_id)?;
    Ok(MangaSource::search(ext.as_ref(), &query).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn source_chapters(state: State<'_, AppState>, source_id: String, entry_id: String) -> Result<Vec<Chapter>> {
    let ext = state.sources.get(&source_id)?;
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
        let path = std::path::PathBuf::from(&chapter_id);
        if !path.exists() {
            return err("The file was moved or deleted. Rescan your library.");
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
        && let Some(d) = state.store.downloaded_chapter(m, chapter).await?
    {
        let path = std::path::PathBuf::from(&d.path);
        if path.exists() {
            let p = path.clone();
            let pages = tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p)).await??;
            state.hub.pages.register(&key, PageSource::Cbz(path), pages);
            return Ok(ReaderChapter { key, base: state.hub.base().into(), pages, offline: true });
        }
    }
    if state.settings().await.offline_mode {
        return err("This chapter isn't downloaded and offline mode is on.");
    }
    let ext = state.sources.get(&source_id)?;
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

#[tauri::command(rename_all = "snake_case")]
pub async fn download_chapters(
    state: State<'_, AppState>,
    media_id: i64,
    source_id: String,
    chapters: Vec<Chapter>,
) -> Result<usize> {
    let media = super::anime::summary(&state, media_id).await?;
    let series = safe_name(&media.title.display());
    let dir = state.paths.manga_dir().join(&series);
    let mut n = 0;
    for c in chapters {
        let num = yomimi_media::cbz::trim_num(c.number);
        let title = match &c.title {
            Some(t) if !t.is_empty() => format!("Chapter {num}: {t}"),
            _ => format!("Chapter {num}"),
        };
        let path = dir.join(format!("{series} - Ch {num:0>4}.cbz"));
        let id = uuid::Uuid::new_v4().to_string();
        state
            .store
            .queue_download(&id, Some(media_id), &title, c.number, &source_id, &c.id, &path.to_string_lossy())
            .await?;
        n += 1;
    }
    state.downloads_wake.notify_one();
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn downloaded_chapters(state: State<'_, AppState>, media_id: i64) -> Result<Vec<f64>> {
    Ok(state
        .store
        .downloads()
        .await?
        .into_iter()
        .filter(|d| d.media_id == Some(media_id) && d.state == "done")
        .map(|d| d.chapter)
        .collect())
}
