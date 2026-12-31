//! Manga page proxy: fetches with the source's headers, caches on disk with an LRU cap.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

use anyhow::{Context, bail};
use yomimi_core::PageUrl;

#[derive(Clone)]
pub enum PageSource {
    Remote(Arc<Vec<PageUrl>>),
    Cbz(PathBuf),
    CbzFolder(PathBuf, String),
    Dir(Arc<Vec<PathBuf>>),
}

pub struct PageCache {
    dir: PathBuf,
    limit: RwLock<u64>,
    http: reqwest::Client,
    chapters: RwLock<HashMap<String, (PageSource, usize)>>,
}

pub fn chapter_key(source: &str, chapter: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut h);
    chapter.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Sites that block a request often answer with a web page and a success status. Cached, it
/// would show as a broken image until it was evicted.
fn check_image(bytes: &[u8]) -> anyhow::Result<()> {
    if bytes.is_empty() {
        bail!("the site sent an empty page. Try again later");
    }
    if crate::cbz::looks_like_text(bytes) {
        bail!(
            "the site sent a web page instead of the image. It may be blocking requests; try again later"
        );
    }
    Ok(())
}

impl PageCache {
    pub(crate) fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn new(dir: PathBuf, limit_bytes: u64, http: reqwest::Client) -> Self {
        Self {
            dir,
            limit: RwLock::new(limit_bytes),
            http,
            chapters: Default::default(),
        }
    }

    pub fn set_limit(&self, bytes: u64) {
        *self.limit.write().unwrap() = bytes;
    }

    pub fn register(&self, key: &str, source: PageSource, pages: usize) {
        self.chapters
            .write()
            .unwrap()
            .insert(key.to_string(), (source, pages));
    }

    pub fn pages(&self, key: &str) -> Option<usize> {
        self.chapters.read().unwrap().get(key).map(|(_, n)| *n)
    }

    fn cache_path(&self, key: &str, index: usize) -> PathBuf {
        self.dir.join(key).join(index.to_string())
    }

    /// Returns the image bytes for one page.
    pub async fn get(&self, key: &str, index: usize) -> anyhow::Result<Vec<u8>> {
        let source = self
            .chapters
            .read()
            .unwrap()
            .get(key)
            .map(|(s, _)| s.clone());
        let source = source.context("unknown chapter; open it again")?;
        match source {
            PageSource::Cbz(path) => {
                tokio::task::spawn_blocking(move || crate::cbz::read_page(&path, index)).await?
            }
            PageSource::CbzFolder(path, folder) => {
                tokio::task::spawn_blocking(move || {
                    crate::cbz::read_folder_page(&path, &folder, index)
                })
                .await?
            }
            PageSource::Dir(pages) => {
                Ok(tokio::fs::read(pages.get(index).context("page out of range")?).await?)
            }
            PageSource::Remote(pages) => {
                let page = pages.get(index).context("page out of range")?.clone();
                let path = self.cache_path(key, index);
                if let Ok(bytes) = tokio::fs::read(&path).await
                    && check_image(&bytes).is_ok()
                {
                    let _ = std::fs::File::options()
                        .write(true)
                        .open(&path)
                        .and_then(|f| f.set_modified(SystemTime::now()));
                    return Ok(bytes);
                }
                let bytes = self.fetch(&page).await?;
                check_image(&bytes)?;
                // The page can still be read when it can't be kept, on a full disk for example.
                if let Err(e) = save_page(&path, &bytes).await {
                    tracing::warn!("couldn't cache a page: {e}");
                }
                Ok(bytes)
            }
        }
    }

    fn request(&self, page: &PageUrl) -> anyhow::Result<reqwest::RequestBuilder> {
        let url = url::Url::parse(&page.url).context("invalid page URL")?;
        if !matches!(url.scheme(), "http" | "https") {
            bail!("page URL must be http(s)");
        }
        let mut req = self.http.get(url).timeout(Duration::from_secs(30));
        for (k, v) in &page.headers {
            req = req.header(k, v);
        }
        Ok(req)
    }

    pub async fn fetch(&self, page: &PageUrl) -> anyhow::Result<Vec<u8>> {
        let req = self.request(page)?;
        let mut last = None;
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(500 * attempt)).await;
            }
            match req
                .try_clone()
                .context("request not clonable")?
                .send()
                .await
                .and_then(|r| r.error_for_status())
            {
                Ok(res) => return Ok(res.bytes().await?.to_vec()),
                Err(e) => last = Some(e),
            }
        }
        Err(last
            .map(Into::into)
            .unwrap_or_else(|| anyhow::anyhow!("fetch failed")))
    }

    pub async fn fetch_once(&self, page: &PageUrl) -> anyhow::Result<Vec<u8>> {
        let res = self.request(page)?.send().await?.error_for_status()?;
        Ok(res.bytes().await?.to_vec())
    }

    /// Deletes least-recently-used pages until the cache fits its limit.
    pub fn evict(&self) -> anyhow::Result<u64> {
        let limit = *self.limit.read().unwrap();
        let mut files = vec![];
        let mut total = 0u64;
        let Ok(dirs) = std::fs::read_dir(&self.dir) else {
            return Ok(0);
        };
        for d in dirs.flatten() {
            let Ok(entries) = std::fs::read_dir(d.path()) else {
                continue;
            };
            for f in entries.flatten() {
                let Ok(meta) = f.metadata() else { continue };
                total += meta.len();
                files.push((
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    meta.len(),
                    f.path(),
                ));
            }
        }
        if total <= limit {
            return Ok(total);
        }
        files.sort_by_key(|f| f.0);
        for (_, len, path) in files {
            if total <= limit {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
                if let Some(parent) = path.parent() {
                    let _ = std::fs::remove_dir(parent);
                }
            }
        }
        Ok(total)
    }

    /// Bytes currently used by cached pages.
    pub fn size(&self) -> u64 {
        let Ok(dirs) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        dirs.flatten()
            .filter_map(|d| std::fs::read_dir(d.path()).ok())
            .flat_map(|e| e.flatten())
            .filter_map(|f| f.metadata().ok())
            .map(|m| m.len())
            .sum()
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        Ok(())
    }
}

async fn save_page(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let tmp = path.with_extension(format!("{}.part", uuid::Uuid::new_v4().simple()));
    let saved = match tokio::fs::write(&tmp, bytes).await {
        Ok(()) => tokio::fs::rename(&tmp, path).await,
        e => e,
    };
    if saved.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn block_pages_are_not_cached_as_images() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let app = axum::Router::new().route(
            "/{page}",
            axum::routing::get(move || async move {
                match counter.fetch_add(1, Ordering::SeqCst) {
                    0 => b"<!doctype html><title>Checking your browser</title>".to_vec(),
                    1 => vec![],
                    _ => b"\xFF\xD8\xFFimage".to_vec(),
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let dir = std::env::temp_dir().join(format!("yomimi-pages-block-{}", std::process::id()));
        let cache = PageCache::new(dir, 1 << 20, reqwest::Client::new());
        let page = |n: usize| PageUrl {
            url: format!("http://{addr}/{n}"),
            headers: Default::default(),
        };
        cache.register("k", PageSource::Remote(Arc::new(vec![page(0), page(1)])), 2);
        assert!(
            cache.get("k", 0).await.is_err(),
            "a web page isn't an image"
        );
        assert!(
            cache.get("k", 0).await.is_err(),
            "neither is an empty reply"
        );
        assert_eq!(cache.get("k", 0).await.unwrap(), b"\xFF\xD8\xFFimage");
        assert_eq!(cache.get("k", 0).await.unwrap(), b"\xFF\xD8\xFFimage");
        assert_eq!(
            hits.load(Ordering::SeqCst),
            3,
            "the good page is served from the cache"
        );

        // Saved by a version that didn't check: fetched again.
        std::fs::write(cache.cache_path("k", 1), "<html>blocked</html>").unwrap();
        assert_eq!(cache.get("k", 1).await.unwrap(), b"\xFF\xD8\xFFimage");
        cache.clear().unwrap();
    }

    #[test]
    fn eviction_respects_limit() {
        let dir = std::env::temp_dir().join(format!("yomimi-pages-{}", std::process::id()));
        let cache = PageCache::new(dir.clone(), 250, reqwest::Client::new());
        for i in 0..5 {
            let p = cache.cache_path("abc", i);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, [0u8; 100]).unwrap();
            let t = SystemTime::now() - Duration::from_secs(100 - i as u64);
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(t)
                .unwrap();
        }
        assert_eq!(cache.evict().unwrap(), 200);
        assert!(!cache.cache_path("abc", 0).exists());
        assert!(cache.cache_path("abc", 4).exists());
        cache.clear().unwrap();
    }
}
