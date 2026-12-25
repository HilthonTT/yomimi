use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;
use yomimi_core::{BookInfo, BookPosition, BookTocEntry, OutputFormat, PageUrl};
use yomimi_media::novel::{self, BookIndex};
use yomimi_media::pages::{PageSource, chapter_key};
use yomimi_store::DownloadJob;

use crate::AppState;
use crate::error::{Result, err};

fn key_for(path: &str) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn position_key(path: &str) -> String {
    format!("book-position:{path}")
}

async fn book(state: &AppState, key: &str) -> Result<(PathBuf, Arc<BookIndex>)> {
    match state.novels.lock().unwrap().get(key) {
        Some(b) => Ok(b.clone()),
        None => err("This book isn't open any more. Open it again from your library."),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_book(state: State<'_, AppState>, path: String) -> Result<BookInfo> {
    if !state.store.is_local_file(&path).await? {
        return err("yomimi can only open books from your local library folders.");
    }
    let file = PathBuf::from(&path);
    if !file.exists() {
        return err("The file was moved or deleted. Rescan your library.");
    }
    let f = file.clone();
    let (index, fixed_layout) = tokio::task::spawn_blocking(move || {
        Ok::<_, anyhow::Error>((novel::open_book(&f)?, novel::is_fixed_layout(&f)))
    })
    .await??;
    let key = key_for(&path);
    state
        .hub
        .books
        .write()
        .unwrap()
        .insert(key.clone(), file.clone());
    let index = Arc::new(index);
    state
        .novels
        .lock()
        .unwrap()
        .insert(key.clone(), (file, index.clone()));
    let position = state
        .store
        .get_value(&position_key(&path))
        .await?
        .and_then(|v| serde_json::from_str::<BookPosition>(&v).ok())
        .filter(|p| p.chapter < index.spine.len());
    let base = state.hub.base();
    Ok(BookInfo {
        cover: index
            .cover
            .as_ref()
            .map(|c| format!("{base}/book/{key}/{c}")),
        key,
        title: index.title.clone(),
        author: index.author.clone(),
        language: index.language.clone(),
        toc: index
            .toc
            .iter()
            .map(|t| BookTocEntry {
                title: t.title.clone(),
                chapter: t.chapter,
                depth: t.depth,
                anchor: t.anchor.clone(),
            })
            .collect(),
        chapters: index.spine.len(),
        fixed_layout,
        position,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn book_chapter(state: State<'_, AppState>, key: String, index: usize) -> Result<String> {
    let (path, book) = book(&state, &key).await?;
    let resources = format!("{}/book/{key}/", state.hub.base());
    Ok(
        tokio::task::spawn_blocking(move || novel::chapter_html(&path, &book, index, &resources))
            .await??,
    )
}

/// A chapter from the EPUB it was downloaded in, if that's still there.
async fn downloaded_text(
    state: &AppState,
    job: DownloadJob,
    index: usize,
) -> anyhow::Result<Option<String>> {
    let path = PathBuf::from(&job.download.path);
    if job.download.format != OutputFormat::Epub || !path.is_file() {
        return Ok(None);
    }
    let key = key_for(&job.download.path);
    let resources = format!("{}/book/{key}/", state.hub.base());
    let (file, chapters) = (path.clone(), job.items.len());
    let html = tokio::task::spawn_blocking(move || {
        let book = novel::open_book(&file)?;
        // Chapters of a downloaded novel are the items of the book, in order.
        if book.spine.len() != chapters || novel::is_fixed_layout(&file) {
            return Ok(None);
        }
        novel::chapter_html(&file, &book, index, &resources).map(Some)
    })
    .await??;
    if html.is_some() {
        state.hub.books.write().unwrap().insert(key, path);
    }
    Ok(html)
}

/// The text of a chapter from a novel source, from its download when there is one.
#[tauri::command(rename_all = "snake_case")]
pub async fn chapter_text(
    state: State<'_, AppState>,
    media_id: Option<i64>,
    source_id: String,
    chapter_id: String,
    chapter: f64,
) -> Result<String> {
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
        // Translations differ between sources, so only this one's text will do.
        if job.source_id != source_id || job.items[index].chapter_id != chapter_id {
            continue;
        }
        match downloaded_text(&state, job, index).await {
            Ok(Some(html)) => return Ok(html),
            Ok(None) => {}
            Err(e) => tracing::warn!("couldn't read the downloaded chapter: {e:#}"),
        }
    }
    if state.settings().await.offline_mode {
        return err("This chapter isn't downloaded and offline mode is on.");
    }
    let source = state.manga_source(&source_id)?;
    let text = source.text(&chapter_id).await?;
    let mark = "yomimi-image:";
    let (html, images) = tokio::task::spawn_blocking(move || {
        novel::sanitize_web(&text.html, text.url.as_deref(), mark)
    })
    .await?;
    // The addresses are part of the key, so images changed on the site aren't served from the cache.
    let key = chapter_key(&source_id, &format!("{chapter_id}\n{}", images.join("\n")));
    let count = images.len();
    let pages = source
        .text_images(images)
        .await
        .into_iter()
        .map(|p| {
            p.unwrap_or_else(|| PageUrl {
                url: String::new(),
                headers: Default::default(),
            })
        })
        .collect();
    if count > 0 {
        state
            .hub
            .pages
            .register(&key, PageSource::Remote(Arc::new(pages)), count);
    }
    Ok(html.replace(
        &format!("src=\"{mark}"),
        &format!("src=\"{}/page/{key}/", state.hub.base()),
    ))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_book_position(
    state: State<'_, AppState>,
    path: String,
    chapter: usize,
    offset: f64,
) -> Result<()> {
    if state.incognito().await || !state.store.is_local_file(&path).await? {
        return Ok(());
    }
    let p = BookPosition {
        chapter,
        offset: offset.clamp(0.0, 1.0),
    };
    state
        .store
        .set_value(&position_key(&path), &serde_json::to_string(&p)?)
        .await?;
    Ok(())
}
