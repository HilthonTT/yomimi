use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use futures::{StreamExt, TryStreamExt};
use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::{
    DownloadSettings, Grouping, JobItem, MangaSource, OutputFormat, PageUrl, num_str,
};
use yomimi_media::book::{Book, BookChapter};
use yomimi_media::cbz::{self, ComicInfo};
use yomimi_media::epub::TextChapter;
use yomimi_media::novel;
use yomimi_media::pages::PageCache;
use yomimi_store::DownloadJob;

use crate::AppState;
use crate::spool::{self, Spool};

pub use yomimi_core::safe_name;

/// Torrents that offline mode paused, to resume when it's turned off, even after a restart.
const HELD_TORRENTS_KEY: &str = "offline_held_torrents";
pub const POST_COMMAND_KEY: &str = "post_download_command";
const POST_COMMAND_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Jobs {
    running: Mutex<HashMap<String, (u64, Arc<AtomicBool>)>>,
    generation: AtomicU64,
    last_emit: Mutex<Option<Instant>>,
}

impl Jobs {
    fn start(&self, id: &str) -> (u64, Arc<AtomicBool>) {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
        let flag = Arc::new(AtomicBool::new(false));
        self.running
            .lock()
            .unwrap()
            .insert(id.to_string(), (generation, flag.clone()));
        (generation, flag)
    }

    fn finish(&self, id: &str, generation: u64) {
        let mut running = self.running.lock().unwrap();
        if running.get(id).is_some_and(|(g, _)| *g == generation) {
            running.remove(id);
        }
    }

    fn count(&self) -> usize {
        self.running.lock().unwrap().len()
    }

    pub fn cancel(&self, id: &str) -> bool {
        match self.running.lock().unwrap().get(id) {
            Some((_, flag)) => {
                flag.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.running.lock().unwrap().contains_key(id)
    }

    fn emit_throttled(&self, app: &AppHandle) {
        let mut last = self.last_emit.lock().unwrap();
        if last.is_none_or(|t| t.elapsed() >= Duration::from_millis(400)) {
            *last = Some(Instant::now());
            let _ = app.emit("downloads-changed", ());
        }
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        match state.store.downloads().await {
            Ok(all) => {
                let unfinished = all
                    .into_iter()
                    .filter(|d| d.state != "done")
                    .map(|d| d.id)
                    .collect();
                let downloads = state.paths.downloads.clone();
                let _ = tokio::task::spawn_blocking(move || spool::sweep(&downloads, &unfinished))
                    .await;
            }
            Err(e) => tracing::warn!("couldn't check for leftover pages: {e:#}"),
        }
        let mut ticks = 0u32;
        loop {
            let again = hold_torrents(&state).await.unwrap_or_else(|e| {
                tracing::warn!("couldn't pause or resume torrents for offline mode: {e:#}");
                false
            });
            let settings = state.settings().await;
            // In offline mode, the queue waits.
            let limit = if settings.offline_mode {
                0
            } else {
                settings.downloads.clamped().chapter_concurrency as usize
            };
            let mut started = false;
            while state.jobs.count() < limit {
                match state.store.next_queued().await {
                    Ok(Some(job)) => {
                        started = true;
                        let (generation, cancel) = state.jobs.start(&job.download.id);
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            run(app, job, generation, cancel).await
                        });
                    }
                    Ok(None) => break,
                    Err(e) => {
                        tracing::error!("download queue error: {e:#}");
                        break;
                    }
                }
            }
            if started {
                let _ = app.emit("downloads-changed", ());
            }
            ticks += 1;
            if ticks.is_multiple_of(20) {
                let pages = &state.hub.pages;
                if let Err(e) = pages.evict() {
                    tracing::warn!("page cache eviction failed: {e:#}");
                }
            }
            let wait = Duration::from_secs(if again { 2 } else { 30 });
            let _ = tokio::time::timeout(wait, state.downloads_wake.notified()).await;
        }
    });
}

/// Pauses running torrents in offline mode and resumes the same ones afterwards. True when some
/// need another try soon.
async fn hold_torrents(state: &AppState) -> anyhow::Result<bool> {
    let saved = state
        .store
        .get_value(HELD_TORRENTS_KEY)
        .await?
        .unwrap_or_default();
    let before: Vec<String> = serde_json::from_str(&saved).unwrap_or_default();
    let mut held = before.clone();
    let again = if state.settings().await.offline_mode {
        // An episode that's being watched keeps loading until it's closed.
        state
            .hub
            .torrents
            .hold(&mut held, |id| state.torrent_in_use(id))
            .await
    } else {
        state.hub.torrents.release(&mut held).await;
        !held.is_empty()
    };
    if held != before {
        state
            .store
            .set_value(HELD_TORRENTS_KEY, &serde_json::to_string(&held)?)
            .await?;
    }
    Ok(again)
}

async fn run(app: AppHandle, job: DownloadJob, generation: u64, cancel: Arc<AtomicBool>) {
    let state = app.state::<AppState>();
    let id = job.download.id.clone();
    let res = download(&app, &state, &job, &cancel).await;
    let wrote = matches!(res, Ok(true));
    let outcome = match res {
        Ok(_) => state.store.finish_job(&id, "done", None).await,
        Err(_) if cancel.load(Ordering::Relaxed) => Ok(()),
        Err(e) => {
            tracing::warn!("download {id} failed: {e:#}");
            state
                .store
                .finish_job(&id, "failed", Some(&format!("{e:#}")))
                .await
        }
    };
    if let Err(e) = outcome {
        tracing::error!("download {id}: couldn't save its state: {e:#}");
    }
    // Failed and paused downloads keep their pages, to continue from there.
    if let Ok(None) = state
        .store
        .download(&id)
        .await
        .map(|d| d.filter(|d| d.state != "done"))
    {
        Spool::new(&state.paths.downloads, &id).clear();
    }
    state.jobs.finish(&id, generation);
    state.downloads_wake.notify_one();
    let _ = app.emit("downloads-changed", ());
    if wrote {
        after_download(&app, &job).await;
    }
}

async fn after_download(app: &AppHandle, job: &DownloadJob) {
    let state = app.state::<AppState>();
    let line = match state.store.get_value(POST_COMMAND_KEY).await {
        Ok(Some(c)) if !c.trim().is_empty() => c,
        Ok(_) => return,
        Err(e) => {
            tracing::warn!("couldn't read the post-download command: {e:#}");
            return;
        }
    };
    let d = &job.download;
    let path = PathBuf::from(&d.path);
    let chapters: Vec<String> = job.items.iter().map(|i| num_str(i.number)).collect();
    let mut c = post_command(&line);
    c.env("YOMIMI_FILE", &path)
        .env("YOMIMI_FOLDER", path.parent().unwrap_or(&path))
        .env("YOMIMI_SERIES", d.series.as_deref().unwrap_or(&d.title))
        .env("YOMIMI_FORMAT", d.format.as_str())
        .env("YOMIMI_CHAPTERS", chapters.join(","))
        .env("YOMIMI_SOURCE", &job.source_id)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let problem = match tokio::time::timeout(POST_COMMAND_TIMEOUT, c.output()).await {
        Err(_) => Some("timed out after 10 minutes".to_string()),
        Ok(Err(e)) => Some(format!("couldn't start: {e}")),
        Ok(Ok(out)) if !out.status.success() => {
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim();
            Some(if last.is_empty() {
                format!("exited with {}", out.status)
            } else {
                format!("exited with {}: {last}", out.status)
            })
        }
        Ok(Ok(_)) => None,
    };
    if let Some(p) = problem {
        tracing::warn!("post-download command for {} {p}", d.path);
        let _ = app.emit("toast", format!("Post-download command {p}"));
    }
}

fn post_command(line: &str) -> tokio::process::Command {
    #[cfg(windows)]
    {
        let mut c = yomimi_media::transcode::command(Path::new("cmd"));
        c.arg("/D").arg("/C").raw_arg(line);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = yomimi_media::transcode::command(Path::new("sh"));
        c.arg("-c").arg(line);
        c
    }
}

pub fn chapter_title(item: &JobItem) -> String {
    let num = num_str(item.number);
    match &item.title {
        Some(t) if !t.trim().is_empty() => format!("Chapter {num}: {}", t.trim()),
        _ => format!("Chapter {num}"),
    }
}

fn stopped(cancel: &AtomicBool) -> anyhow::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("stopped");
    }
    Ok(())
}

async fn still_wanted(state: &AppState, id: &str, cancel: &AtomicBool) -> anyhow::Result<()> {
    let active = state
        .store
        .download(id)
        .await?
        .is_some_and(|d| d.state == "active");
    if !active {
        cancel.store(true, Ordering::Relaxed);
    }
    stopped(cancel)
}

async fn backoff(attempt: u32) {
    tokio::time::sleep(Duration::from_millis(500u64 << attempt.min(6))).await;
}

/// Asks the source for something about a chapter, again when it fails.
async fn ask<T, F>(
    item: &JobItem,
    retries: u8,
    cancel: &AtomicBool,
    request: impl Fn() -> F,
) -> anyhow::Result<T>
where
    F: Future<Output = anyhow::Result<T>>,
{
    let mut attempt = 0;
    loop {
        stopped(cancel)?;
        match request().await {
            Ok(v) => return Ok(v),
            Err(e) if attempt >= retries as u32 => {
                return Err(e.context(format!("chapter {}", num_str(item.number))));
            }
            Err(e) => tracing::debug!("the source failed, retrying: {e:#}"),
        }
        backoff(attempt).await;
        attempt += 1;
    }
}

async fn chapter_pages(
    source: &dyn MangaSource,
    item: &JobItem,
    retries: u8,
    cancel: &AtomicBool,
) -> anyhow::Result<Vec<PageUrl>> {
    let pages = ask(item, retries, cancel, || source.pages(&item.chapter_id)).await?;
    if pages.is_empty() {
        bail!(
            "the source returned no pages for chapter {}",
            num_str(item.number)
        );
    }
    Ok(pages)
}

/// Saves a chapter of a novel: its text as the first file of the folder, then its images, each at
/// its number plus one. An image that can't be fetched is left out, as it is in the reader.
async fn save_text(
    pages: &PageCache,
    source: &dyn MangaSource,
    item: &JobItem,
    options: &DownloadSettings,
    cancel: &AtomicBool,
    part: &Path,
) -> anyhow::Result<()> {
    let text = ask(item, options.retries, cancel, || {
        source.text(&item.chapter_id)
    })
    .await?;
    let (xhtml, images) =
        tokio::task::spawn_blocking(move || novel::web_to_xhtml(&text.html, text.url.as_deref()))
            .await?;
    if images.is_empty() && !novel::has_text(&xhtml) {
        bail!(
            "the source returned no text for chapter {}",
            num_str(item.number)
        );
    }
    tokio::fs::write(Spool::page(part, 0), xhtml)
        .await
        .context("couldn't save the text to the download folder")?;
    let images = source.text_images(images).await;
    futures::stream::iter(
        images
            .into_iter()
            .enumerate()
            .filter_map(|(n, p)| Some((n, p?))),
    )
    .map(|(n, p)| async move {
        match fetch_page(pages, &p, options.retries, cancel).await {
            Ok(bytes) => tokio::fs::write(Spool::page(part, n + 1), bytes)
                .await
                .context("couldn't save an image to the download folder"),
            Err(e) => {
                stopped(cancel)?;
                tracing::warn!(
                    "chapter {}: leaving out image {}: {e:#}",
                    num_str(item.number),
                    n + 1
                );
                Ok(())
            }
        }
    })
    .buffered(options.page_concurrency as usize)
    .try_collect()
    .await
}

/// The files `save_text` made, ready to go in a book.
fn text_chapter(chapter: BookChapter<PathBuf>) -> anyhow::Result<TextChapter> {
    let mut files = chapter.pages.into_iter();
    let text = files.next().context("the saved text is missing")?;
    let number = |p: &Path| {
        p.file_name()?
            .to_str()?
            .parse::<usize>()
            .ok()?
            .checked_sub(1)
    };
    let images = files.filter_map(|p| Some((number(&p)?, p))).collect();
    Ok(TextChapter {
        title: chapter.title,
        text,
        images,
    })
}

async fn fetch_page(
    pages: &PageCache,
    page: &PageUrl,
    retries: u8,
    cancel: &AtomicBool,
) -> anyhow::Result<Vec<u8>> {
    let mut attempt = 0;
    loop {
        stopped(cancel)?;
        match pages.fetch_once(page).await {
            Ok(bytes)
                if yomimi_media::cbz::looks_like_text(&bytes) && attempt >= retries as u32 =>
            {
                bail!(
                    "the site sent a web page instead of the image. It may be blocking downloads; try again later"
                )
            }
            Ok(bytes) if !bytes.is_empty() && !yomimi_media::cbz::looks_like_text(&bytes) => {
                return Ok(bytes);
            }
            Ok(_) if attempt >= retries as u32 => {
                bail!("the site sent an empty page. Try again later")
            }
            Err(e) if attempt >= retries as u32 => return Err(e),
            _ => {}
        }
        backoff(attempt).await;
        attempt += 1;
    }
}

#[allow(clippy::too_many_arguments)]
async fn chapter_images(
    app: &AppHandle,
    state: &AppState,
    source: &dyn MangaSource,
    id: &str,
    i: usize,
    item: &JobItem,
    options: &DownloadSettings,
    cancel: &AtomicBool,
    part: &Path,
) -> anyhow::Result<()> {
    if source.is_novel() {
        return save_text(&state.hub.pages, source, item, options, cancel, part).await;
    }
    let retries = options.retries;
    let pages = chapter_pages(source, item, retries, cancel).await?;
    let total = pages.len() as i64;
    state
        .store
        .set_job_progress(id, i as i64, Some(item.number), 0, Some(total))
        .await?;
    let done = AtomicI64::new(0);
    futures::stream::iter(pages.into_iter().enumerate())
        .map(|(n, p)| async move {
            let save = async {
                let bytes = fetch_page(&state.hub.pages, &p, retries, cancel).await?;
                tokio::fs::write(Spool::page(part, n), bytes)
                    .await
                    .context("couldn't save the page to the download folder")
            };
            save.await
                .with_context(|| format!("chapter {}, page {}", num_str(item.number), n + 1))
        })
        .buffered(options.page_concurrency as usize)
        .try_for_each(|()| {
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            async move {
                if n == total || n % 3 == 0 {
                    state
                        .store
                        .set_job_progress(id, i as i64, Some(item.number), n, Some(total))
                        .await?;
                    state.jobs.emit_throttled(app);
                }
                Ok(())
            }
        })
        .await
}

async fn download(
    app: &AppHandle,
    state: &AppState,
    job: &DownloadJob,
    cancel: &AtomicBool,
) -> anyhow::Result<bool> {
    let d = &job.download;
    let path = PathBuf::from(&d.path);
    if job.options.skip_existing && path.exists() {
        return Ok(false);
    }
    let source = state.manga_source(&job.source_id)?;
    let options = job.options.clone().clamped();
    let spool = Spool::new(&state.paths.downloads, &d.id);
    let mut chapters = Vec::with_capacity(job.items.len());
    for (i, item) in job.items.iter().enumerate() {
        still_wanted(state, &d.id, cancel).await?;
        state
            .store
            .set_job_progress(&d.id, i as i64, Some(item.number), 0, None)
            .await?;
        state.jobs.emit_throttled(app);
        let pages = match spool.finished(i) {
            Some(pages) => pages,
            None => {
                let part = spool
                    .begin(i)
                    .context("couldn't create a folder for the pages")?;
                let mut res = chapter_images(
                    app,
                    state,
                    source.as_ref(),
                    &d.id,
                    i,
                    item,
                    &options,
                    cancel,
                    &part,
                )
                .await;
                if let Err(e) = &res
                    && !cancel.load(Ordering::Relaxed)
                {
                    tracing::debug!(
                        "chapter download failed, retrying with fresh page links: {e:#}"
                    );
                    // The page list may have changed, so start from an empty folder.
                    let _ = tokio::fs::remove_dir_all(&part).await;
                    tokio::fs::create_dir_all(&part).await?;
                    res = chapter_images(
                        app,
                        state,
                        source.as_ref(),
                        &d.id,
                        i,
                        item,
                        &options,
                        cancel,
                        &part,
                    )
                    .await;
                }
                if let Err(e) = res {
                    let _ = tokio::fs::remove_dir_all(&part).await;
                    return Err(e);
                }
                spool
                    .commit(&part, i)
                    .context("couldn't keep the chapter's pages")?;
                spool.finished(i).with_context(|| {
                    format!(
                        "chapter {}: the saved pages are missing",
                        num_str(item.number)
                    )
                })?
            }
        };
        chapters.push(BookChapter {
            title: chapter_title(item),
            pages,
        });
    }
    still_wanted(state, &d.id, cancel).await?;
    write(state, job, chapters, source.is_novel()).await?;
    Ok(true)
}

async fn write(
    state: &AppState,
    job: &DownloadJob,
    chapters: Vec<BookChapter<PathBuf>>,
    novel: bool,
) -> anyhow::Result<()> {
    let d = &job.download;
    let details = match d.media_id {
        Some(m) => state.store.cached_details(m).await?,
        None => None,
    };
    let series = d.series.clone().unwrap_or_else(|| d.title.clone());
    let mut groups: Vec<&str> = job
        .items
        .iter()
        .filter_map(|i| i.group.as_deref())
        .collect();
    groups.sort();
    groups.dedup();
    let translator = (!groups.is_empty()).then(|| groups.join(", "));
    let rtl = job.options.direction == yomimi_core::ReadingDirection::Rtl;
    let single = job.items.len() == 1;
    let first = &job.items[0];
    let web = (single && job.source_id == yomimi_builtin::mangadex::ID)
        .then(|| format!("https://mangadex.org/chapter/{}", first.chapter_id));
    let page_count = chapters.iter().map(|c| c.pages.len()).sum();
    let title = match d.kind {
        Grouping::Chapter => first.title.clone(),
        _ => None,
    };
    let info = ComicInfo {
        series: &series,
        number: first.number,
        title: title.as_deref(),
        summary: details.as_ref().and_then(|d| d.description.as_deref()),
        genres: details.as_ref().map(|d| d.genres.as_slice()).unwrap_or(&[]),
        year: details.as_ref().and_then(|d| d.summary.year),
        page_count,
        web: web.as_deref(),
        manga_rtl: rtl,
        translator: translator.as_deref(),
        volume: job
            .volume
            .as_deref()
            .or(first.volume.as_deref())
            .filter(|_| d.kind != Grouping::Bundle),
    };
    let xml = info.to_xml();
    let path = PathBuf::from(&d.path);
    let book_title = path
        .file_stem()
        .filter(|_| d.format != OutputFormat::Raw)
        .or(path.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| series.clone());
    if novel {
        let language = first.language.clone().unwrap_or_else(|| "und".into());
        return tokio::task::spawn_blocking(move || {
            let chapters = chapters
                .into_iter()
                .map(text_chapter)
                .collect::<anyhow::Result<Vec<_>>>()?;
            yomimi_media::epub::write_text_epub(&path, &book_title, &language, &chapters)
        })
        .await?;
    }
    let language = first.language.clone().unwrap_or_else(|| "en".into());
    let format = d.format;
    tokio::task::spawn_blocking(move || {
        let book = Book {
            title: &book_title,
            language: &language,
            rtl,
            chapters: &chapters,
        };
        match format {
            OutputFormat::Cbz if single => cbz::write_cbz(&path, &chapters[0].pages, &xml),
            OutputFormat::Cbz => cbz::write_cbz_bundle(&path, &chapters, &xml),
            OutputFormat::Epub => yomimi_media::epub::write_epub(&path, &book),
            OutputFormat::Pdf => yomimi_media::pdf::write_pdf(&path, &book),
            OutputFormat::Raw => yomimi_media::raw::write_raw(&path, &chapters, !single),
        }
    })
    .await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::{Chapter, ChapterText, SourceEntry};

    /// Its first answer is an error. The chapter has an image that works, one that doesn't exist
    /// and one that isn't allowed.
    struct Site {
        base: String,
        asked: AtomicU64,
    }

    #[async_trait::async_trait]
    impl MangaSource for Site {
        fn id(&self) -> &str {
            "site"
        }
        async fn search(&self, _: &str) -> anyhow::Result<Vec<SourceEntry>> {
            Ok(vec![])
        }
        async fn chapters(&self, _: &str) -> anyhow::Result<Vec<Chapter>> {
            Ok(vec![])
        }
        async fn pages(&self, _: &str) -> anyhow::Result<Vec<PageUrl>> {
            bail!("text only")
        }
        fn is_novel(&self) -> bool {
            true
        }
        async fn text(&self, id: &str) -> anyhow::Result<ChapterText> {
            if self.asked.fetch_add(1, Ordering::Relaxed) == 0 {
                bail!("busy");
            }
            let html = if id == "empty" {
                "<div> <br></div>"
            } else {
                "<p>Hello<img src=/blocked.png><img src=/gone.png><img src=/a.png></p>"
            };
            Ok(ChapterText {
                html: html.into(),
                url: Some(self.base.clone()),
            })
        }
        async fn text_images(&self, urls: Vec<String>) -> Vec<Option<PageUrl>> {
            urls.into_iter()
                .map(|url| {
                    (!url.contains("blocked")).then(|| PageUrl {
                        url,
                        headers: Default::default(),
                    })
                })
                .collect()
        }
    }

    async fn image_server() -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0; 2048];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let found = buf[..n].starts_with(b"GET /a.png");
                let status = if found { "200 OK" } else { "404 Not Found" };
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 4\r\nConnection: close\r\n\r\n\u{1}PNG").as_bytes()).await;
            }
        });
        base
    }

    #[tokio::test]
    async fn saves_novel_chapters_as_a_book() {
        let dir =
            std::env::temp_dir().join(format!("yomimi-worker-{}", uuid::Uuid::new_v4().simple()));
        let site = Site {
            base: image_server().await,
            asked: AtomicU64::new(0),
        };
        let cache = PageCache::new(dir.join("cache"), 0, reqwest::Client::new());
        let options = DownloadSettings {
            retries: 1,
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let mut item = JobItem {
            chapter_id: "1".into(),
            number: 1.0,
            title: None,
            group: None,
            volume: None,
            language: None,
        };
        let spool = Spool::new(&dir, "job");
        let part = spool.begin(0).unwrap();
        save_text(&cache, &site, &item, &options, &cancel, &part)
            .await
            .unwrap();
        spool.commit(&part, 0).unwrap();

        let chapter = text_chapter(BookChapter {
            title: chapter_title(&item),
            pages: spool.finished(0).unwrap(),
        })
        .unwrap();
        assert_eq!(
            chapter.images.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            [2],
            "only the image that works, with its own number"
        );
        let path = dir.join("book.epub");
        yomimi_media::epub::write_text_epub(&path, "T", "en", &[chapter]).unwrap();
        let book = novel::open_book(&path).unwrap();
        let html = novel::chapter_html(&path, &book, 0, "/").unwrap();
        assert!(
            html.contains("<p>Hello<img ") && html.matches("<img").count() == 1,
            "{html}"
        );

        item.chapter_id = "empty".into();
        let e = save_text(&cache, &site, &item, &options, &cancel, &part)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("no text for chapter 1"), "{e:#}");
        cancel.store(true, Ordering::Relaxed);
        assert!(
            save_text(&cache, &site, &item, &options, &cancel, &part)
                .await
                .is_err()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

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

    #[test]
    fn chapter_titles() {
        let mut item = JobItem {
            chapter_id: "x".into(),
            number: 3.5,
            title: None,
            group: None,
            volume: None,
            language: None,
        };
        assert_eq!(chapter_title(&item), "Chapter 3.5");
        item.title = Some(" Hi ".into());
        assert_eq!(chapter_title(&item), "Chapter 3.5: Hi");
    }
}
