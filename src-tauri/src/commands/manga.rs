use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use yomimi_core::{
    Chapter, ChapterList, DownloadedChapter, Grouping, LibraryEntry, OutputFormat, ReaderChapter,
    ReaderPrefs, SourceEntry, SourceLink,
};
use yomimi_media::book::{bundle_dir, bundle_folder};
use yomimi_media::pages::{PageSource, chapter_key};
use yomimi_store::DownloadJob;

use crate::AppState;
use crate::error::{Error, Result, err};
use crate::worker::chapter_title;

#[tauri::command(rename_all = "snake_case")]
pub async fn source_search(
    state: State<'_, AppState>,
    source_id: String,
    query: String,
) -> Result<Vec<SourceEntry>> {
    let ext = state.online_source(&source_id).await?;
    Ok(ext.search(&query).await?)
}

/// The chapters a source has. When it can't be asked, the downloaded chapters of `media_id`.
#[tauri::command(rename_all = "snake_case")]
pub async fn source_chapters(
    state: State<'_, AppState>,
    media_id: Option<i64>,
    source_id: String,
    entry_id: String,
) -> Result<ChapterList> {
    let source = state.manga_source(&source_id)?;
    let found = match state.check_online().await {
        Ok(()) => source.chapters(&entry_id).await,
        Err(e) => Err(e),
    };
    let problem = match found {
        Ok(chapters) => {
            return Ok(ChapterList {
                chapters,
                problem: None,
            });
        }
        Err(e) => Error::from(e),
    };
    let Some(m) = media_id else {
        return Err(problem);
    };
    let mut jobs = state.store.finished_jobs(m).await?;
    jobs.retain(|j| Path::new(&j.download.path).exists());
    let chapters = readable_chapters(&jobs, &source_id, source.is_novel());
    if chapters.is_empty() {
        return Err(problem);
    }
    Ok(ChapterList {
        chapters,
        problem: Some(problem.0),
    })
}

/// The downloaded chapters the reader can open from disk, in order. `jobs` are newest first.
fn readable_chapters(jobs: &[DownloadJob], source_id: &str, novel: bool) -> Vec<Chapter> {
    let mut out: Vec<Chapter> = vec![];
    for job in jobs {
        let readable = match job.download.format {
            OutputFormat::Cbz | OutputFormat::Raw => !novel,
            OutputFormat::Epub => novel && job.source_id == source_id,
            OutputFormat::Pdf => false,
        };
        for i in job.items.iter().filter(|_| readable) {
            // Chapters without a number all have number 0.
            if !out
                .iter()
                .any(|c| c.number == i.number && (i.number != 0.0 || c.id == i.chapter_id))
            {
                out.push(Chapter {
                    id: i.chapter_id.clone(),
                    number: i.number,
                    title: i.title.clone(),
                    volume: i.volume.clone(),
                    group: i.group.clone(),
                    date: None,
                    language: i.language.clone(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.number.total_cmp(&b.number));
    out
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
            return err(
                "This chapter isn't in your local library any more. Rescan your library and open it again.",
            );
        }
        let path = std::path::PathBuf::from(&chapter_id);
        if !path.exists() {
            return err(
                "This chapter's file was moved or deleted. Rescan your library to update it.",
            );
        }
        let (source, pages) = if path.is_dir() {
            let list =
                tokio::task::spawn_blocking(move || yomimi_media::cbz::dir_pages(&path)).await??;
            let n = list.len();
            (PageSource::Dir(Arc::new(list)), n)
        } else {
            let p = path.clone();
            let n =
                tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p)).await??;
            (PageSource::Cbz(path), n)
        };
        if pages == 0 {
            return err("No images found in this chapter.");
        }
        state.hub.pages.register(&key, source, pages);
        return Ok(ReaderChapter {
            key,
            base: state.hub.base().into(),
            pages,
            offline: true,
        });
    }
    let downloads = match media_id {
        Some(m) => {
            state
                .store
                .downloaded_items(m, chapter, &source_id, &chapter_id)
                .await?
        }
        None => vec![],
    };
    for (job, index) in downloads {
        match offline_pages(&job, index).await {
            Ok(Some((source, pages))) => {
                state.hub.pages.register(&key, source, pages);
                return Ok(ReaderChapter {
                    key,
                    base: state.hub.base().into(),
                    pages,
                    offline: true,
                });
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(
                "couldn't read the downloaded chapter {}: {}",
                job.download.path,
                e.0
            ),
        }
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
    state
        .hub
        .pages
        .register(&key, PageSource::Remote(Arc::new(pages)), n);
    Ok(ReaderChapter {
        key,
        base: state.hub.base().into(),
        pages: n,
        offline: false,
    })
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
            Some(_) => state.store.set_position(media_id, chapter, page).await?,
            None => {
                let media = super::anime::summary(&state, media_id).await?;
                state
                    .store
                    .set_progress(&media, progress, Some((chapter, page)))
                    .await?;
                let _ = app.emit("library-changed", ());
            }
        }
    }
    Ok(state.store.entry(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reader_prefs(
    state: State<'_, AppState>,
    media_id: Option<i64>,
) -> Result<ReaderPrefs> {
    let saved = match media_id {
        Some(m) => state.store.reader_prefs(m).await?,
        None => None,
    };
    Ok(saved.unwrap_or(state.settings().await.default_reader))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_reader_prefs(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: Option<i64>,
    prefs: ReaderPrefs,
) -> Result<()> {
    match media_id {
        Some(m) => state.store.set_reader_prefs(m, &prefs).await?,
        None => {
            let mut s = state.settings.write().await;
            s.default_reader = prefs;
            state.store.save_settings(&s).await?;
            drop(s);
            let _ = app.emit("settings-changed", ());
        }
    }
    Ok(())
}

async fn offline_pages(job: &DownloadJob, index: usize) -> Result<Option<(PageSource, usize)>> {
    let path = PathBuf::from(&job.download.path);
    let multi = job.items.len() > 1;
    let title = chapter_title(&job.items[index]);
    let folder = bundle_folder(index, &title);
    let found = match job.download.format {
        OutputFormat::Cbz if path.is_file() => {
            let p = path.clone();
            if multi {
                let f = folder.clone();
                let n = tokio::task::spawn_blocking(move || {
                    yomimi_media::cbz::folder_page_count(&p, &f)
                })
                .await??;
                Some((PageSource::CbzFolder(path, folder), n))
            } else {
                let n = tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p))
                    .await??;
                Some((PageSource::Cbz(path), n))
            }
        }
        OutputFormat::Raw if path.is_dir() => {
            // Folders made before names were limited in bytes can have the longer name.
            let dir = match multi {
                true => Some(path.join(bundle_dir(index, &title)))
                    .filter(|d| d.is_dir())
                    .unwrap_or_else(|| path.join(folder)),
                false => path,
            };
            let list = tokio::task::spawn_blocking(move || yomimi_media::cbz::dir_pages(&dir))
                .await?
                .unwrap_or_default();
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
    if options.grouping == Grouping::Chapter
        && state.manga_source(&source_id).is_ok_and(|s| s.is_novel())
    {
        options.grouping = Grouping::Bundle;
    }
    // The library tracks downloads by chapter number, so one version of each chapter is enough.
    let chapters = yomimi_core::dedupe_chapters(&chapters, None);
    let n = super::downloader::queue_chapters(
        &state,
        Some(media_id),
        &source_id,
        &media.title.display(),
        &chapters,
        options,
    )
    .await?;
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn downloaded_chapters(
    state: State<'_, AppState>,
    media_id: i64,
) -> Result<Vec<DownloadedChapter>> {
    Ok(state.store.downloaded_chapters(media_id).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::{DownloadSettings, JobItem};
    use yomimi_store::{NewJob, Store};

    #[tokio::test]
    async fn lists_only_downloads_the_reader_can_open() {
        let store = Store::in_memory().await.unwrap();
        let item = |id: &str, number| JobItem {
            chapter_id: id.into(),
            number,
            title: None,
            group: None,
            volume: None,
            language: None,
        };
        let jobs = [
            (
                "a",
                "old",
                OutputFormat::Cbz,
                vec![item("o2", 2.0), item("o1", 1.0)],
            ),
            ("b", "site", OutputFormat::Raw, vec![item("s2", 2.0)]),
            ("c", "site", OutputFormat::Pdf, vec![item("s3", 3.0)]),
            ("d", "site", OutputFormat::Epub, vec![item("s4", 4.0)]),
            ("e", "old", OutputFormat::Epub, vec![item("o5", 5.0)]),
            ("f", "site", OutputFormat::Cbz, vec![item("s6", 6.0)]),
        ];
        for (id, source_id, format, items) in &jobs {
            let options = DownloadSettings {
                format: *format,
                ..Default::default()
            };
            store
                .queue_job(&NewJob {
                    id,
                    media_id: Some(1),
                    title: "T",
                    series: "T",
                    source_id,
                    path: id,
                    kind: Grouping::Bundle,
                    volume: None,
                    items,
                    options: &options,
                })
                .await
                .unwrap();
            if *id != "f" {
                store.next_queued().await.unwrap();
                store.finish_job(id, "done", None).await.unwrap();
            }
        }
        let jobs = store.finished_jobs(1).await.unwrap();
        let ids = |novel| {
            readable_chapters(&jobs, "site", novel)
                .into_iter()
                .map(|c| c.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(false),
            ["o1", "s2"],
            "the newest of each, from any source, without unfinished ones"
        );
        assert_eq!(
            ids(true),
            ["s4"],
            "the novel reader only opens this source's own"
        );
    }
}
