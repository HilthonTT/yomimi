use std::collections::BTreeMap;
use std::path::{Path as FsPath, PathBuf};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use base64::Engine;
use tauri::{AppHandle, Manager};
use yomimi_core::{LocalFile, MediaKind};

use crate::AppState;

const NAV: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
const ACQ: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";
const PSE: &str = "http://vaemendis.net/opds-pse/stream";

pub fn routes() -> Router<AppHandle> {
    Router::new()
        .route("/opds", get(root))
        .route("/opds/", get(root))
        .route("/opds/library", get(library))
        .route("/opds/series/{key}", get(series))
        .route("/opds/downloads", get(downloads))
        .route("/opds/file/{id}/{name}", get(file))
        .route("/opds/page/{id}/{page}", get(page))
}

pub async fn auth(State(app): State<AppHandle>, req: Request, next: Next) -> Response {
    let state = app.state::<AppState>();
    if super::session_cookie(req.headers())
        .is_some_and(|c| state.remote.sessions.lock().unwrap().contains(&c))
    {
        return next.run(req).await;
    }
    if let Some(password) = basic_password(req.headers()) {
        let ip = req
            .extensions()
            .get::<axum::extract::ConnectInfo<super::tls::Peer>>()
            .map_or(std::net::IpAddr::from([0, 0, 0, 0]), |c| c.0.0.ip());
        if super::check_password(&app, ip, &password).await.is_ok() {
            return next.run(req).await;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        [(
            header::WWW_AUTHENTICATE,
            "Basic realm=\"yomimi\", charset=\"UTF-8\"",
        )],
        "Sign in with your remote access password.",
    )
        .into_response()
}

fn basic_password(h: &HeaderMap) -> Option<String> {
    let v = h.get(header::AUTHORIZATION)?.to_str().ok()?;
    let encoded = v
        .strip_prefix("Basic ")
        .or_else(|| v.strip_prefix("basic "))?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .ok()?;
    let text = String::from_utf8(decoded).ok()?;
    text.split_once(':').map(|(_, p)| p.to_string())
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn encode_id(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

pub fn decode_id(s: &str) -> Option<String> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect();
    String::from_utf8(bytes?).ok()
}

pub fn rfc3339(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

pub fn mime_for(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "cbz" => "application/vnd.comicbook+zip",
        "zip" => "application/zip",
        "epub" => "application/epub+zip",
        "pdf" => "application/pdf",
        "cbr" => "application/vnd.comicbook-rar",
        _ => "application/octet-stream",
    }
}

fn file_name(path: &str) -> String {
    FsPath::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into())
}

fn url_segment(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub struct Entry {
    pub id: String,
    pub title: String,
    pub updated: i64,
    pub summary: Option<String>,
    pub links: Vec<String>,
}

impl Entry {
    fn xml(&self) -> String {
        let summary = self
            .summary
            .as_ref()
            .map(|s| format!("<content type=\"text\">{}</content>", escape(s)))
            .unwrap_or_default();
        format!(
            "<entry><title>{}</title><id>{}</id><updated>{}</updated>{summary}{}</entry>",
            escape(&self.title),
            escape(&self.id),
            rfc3339(self.updated),
            self.links.join("")
        )
    }
}

pub fn link(rel: &str, kind: &str, href: &str) -> String {
    format!(
        "<link rel=\"{}\" type=\"{}\" href=\"{}\"/>",
        escape(rel),
        escape(kind),
        escape(href)
    )
}

pub fn feed(id: &str, title: &str, self_href: &str, kind: &str, entries: &[Entry]) -> String {
    let now = yomimi_store::now();
    let body: String = entries.iter().map(Entry::xml).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:opds=\"http://opds-spec.org/2010/catalog\" xmlns:pse=\"http://vaemendis.net/opds-pse/ns\"><id>{}</id><title>{}</title><updated>{}</updated><author><name>yomimi</name></author>{}{}{}</feed>",
        escape(id),
        escape(title),
        rfc3339(now),
        link("self", kind, self_href),
        link("start", NAV, "/opds"),
        body
    )
}

fn respond(kind: &str, xml: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        xml,
    )
        .into_response()
}

fn fail(code: StatusCode, msg: &str) -> Response {
    (code, msg.to_string()).into_response()
}

async fn root() -> Response {
    let now = yomimi_store::now();
    let entries = [
        Entry {
            id: "urn:yomimi:library".into(),
            title: "Local library".into(),
            updated: now,
            summary: Some("Manga, comics and novels from your local folders".into()),
            links: vec![link("subsection", NAV, "/opds/library")],
        },
        Entry {
            id: "urn:yomimi:downloads".into(),
            title: "Downloaded chapters".into(),
            updated: now,
            summary: Some("Files saved by yomimi's manga downloader".into()),
            links: vec![link("subsection", ACQ, "/opds/downloads")],
        },
    ];
    respond(
        NAV,
        feed("urn:yomimi:root", "yomimi", "/opds", NAV, &entries),
    )
}

async fn library(State(app): State<AppHandle>) -> Response {
    let state = app.state::<AppState>();
    let files = match state.store.local_files(Some(MediaKind::Manga)).await {
        Ok(f) => f,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let mut groups: BTreeMap<String, Vec<LocalFile>> = BTreeMap::new();
    for f in files {
        groups.entry(f.series_key.clone()).or_default().push(f);
    }
    let mut entries = vec![];
    for (key, group) in groups {
        let media = match group[0].media_id {
            Some(id) => state.store.cached_media(id).await.ok().flatten(),
            None => None,
        };
        let title = media
            .as_ref()
            .map(|m| m.title.display())
            .unwrap_or_else(|| group[0].title.clone());
        let mut links = vec![link(
            "subsection",
            ACQ,
            &format!("/opds/series/{}", encode_id(&key)),
        )];
        if let Some(cover) = media.as_ref().and_then(|m| m.cover.clone()) {
            links.push(link("http://opds-spec.org/image", "image/jpeg", &cover));
            links.push(link(
                "http://opds-spec.org/image/thumbnail",
                "image/jpeg",
                &cover,
            ));
        }
        let n = group.len();
        entries.push(Entry {
            id: format!("urn:yomimi:series:{}", encode_id(&key)),
            title,
            updated: yomimi_store::now(),
            summary: Some(format!("{n} file{}", if n == 1 { "" } else { "s" })),
            links,
        });
    }
    entries.sort_by_key(|e| e.title.to_lowercase());
    respond(
        NAV,
        feed(
            "urn:yomimi:library",
            "Local library",
            "/opds/library",
            NAV,
            &entries,
        ),
    )
}

async fn acquisition(path: &str, title: String, number: Option<f64>, cover: Option<&str>) -> Entry {
    let p = PathBuf::from(path);
    let meta = tokio::fs::metadata(&p).await.ok();
    let updated = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or_else(yomimi_store::now);
    let id = encode_id(path);
    let name = file_name(path);
    let mime = mime_for(path);
    let mut links = vec![link(
        "http://opds-spec.org/acquisition",
        mime,
        &format!("/opds/file/{id}/{}", url_segment(&name)),
    )];
    if matches!(mime, "application/vnd.comicbook+zip" | "application/zip") {
        let p2 = p.clone();
        if let Ok(Ok(count)) =
            tokio::task::spawn_blocking(move || yomimi_media::cbz::page_count(&p2)).await
            && count > 0
        {
            links.push(format!(
                "<link rel=\"{PSE}\" type=\"image/jpeg\" pse:count=\"{count}\" href=\"/opds/page/{id}/{{pageNumber}}\"/>"
            ));
        }
    }
    if let Some(c) = cover {
        links.push(link(
            "http://opds-spec.org/image/thumbnail",
            "image/jpeg",
            c,
        ));
    }
    let size = meta.map(|m| m.len()).unwrap_or(0);
    let label = match number {
        Some(n) => format!("{title} · {}", yomimi_media::cbz::trim_num(n)),
        None => title,
    };
    Entry {
        id: format!("urn:yomimi:file:{id}"),
        title: label,
        updated,
        summary: Some(format!("{name} · {:.1} MB", size as f64 / 1_048_576.0)),
        links,
    }
}

async fn series(State(app): State<AppHandle>, Path(key): Path<String>) -> Response {
    let state = app.state::<AppState>();
    let Some(series_key) = decode_id(&key) else {
        return fail(StatusCode::NOT_FOUND, "Not found");
    };
    let files = match state
        .store
        .local_series_files(MediaKind::Manga, &series_key)
        .await
    {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => return fail(StatusCode::NOT_FOUND, "Not found"),
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let media = match files[0].media_id {
        Some(id) => state.store.cached_media(id).await.ok().flatten(),
        None => None,
    };
    let title = media
        .as_ref()
        .map(|m| m.title.display())
        .unwrap_or_else(|| files[0].title.clone());
    let cover = media.as_ref().and_then(|m| m.cover.clone());
    let mut entries = vec![];
    for f in files.iter().filter(|f| FsPath::new(&f.path).is_file()) {
        entries.push(
            acquisition(
                &f.path,
                title.clone(),
                f.unit.or(f.volume),
                cover.as_deref(),
            )
            .await,
        );
    }
    let href = format!("/opds/series/{key}");
    respond(
        ACQ,
        feed(
            &format!("urn:yomimi:series:{key}"),
            &title,
            &href,
            ACQ,
            &entries,
        ),
    )
}

async fn downloads(State(app): State<AppHandle>) -> Response {
    let state = app.state::<AppState>();
    let jobs = match state.store.downloads().await {
        Ok(j) => j,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let mut entries = vec![];
    for j in jobs
        .iter()
        .filter(|j| j.state == "done" && FsPath::new(&j.path).is_file())
    {
        let cover = match j.media_id {
            Some(id) => state
                .store
                .cached_media(id)
                .await
                .ok()
                .flatten()
                .and_then(|m| m.cover),
            None => None,
        };
        entries.push(acquisition(&j.path, j.title.clone(), None, cover.as_deref()).await);
    }
    respond(
        ACQ,
        feed(
            "urn:yomimi:downloads",
            "Downloaded chapters",
            "/opds/downloads",
            ACQ,
            &entries,
        ),
    )
}

async fn allowed(state: &AppState, path: &str) -> bool {
    if state.store.is_local_file(path).await.unwrap_or(false) {
        return true;
    }
    state
        .store
        .downloads()
        .await
        .is_ok_and(|jobs| jobs.iter().any(|j| j.state == "done" && j.path == path))
}

async fn resolve(app: &AppHandle, id: &str) -> Result<PathBuf, Response> {
    let state = app.state::<AppState>();
    let path = decode_id(id).ok_or_else(|| fail(StatusCode::NOT_FOUND, "Not found"))?;
    if !allowed(&state, &path).await {
        return Err(fail(StatusCode::NOT_FOUND, "Not found"));
    }
    let p = PathBuf::from(path);
    if !p.is_file() {
        return Err(fail(
            StatusCode::NOT_FOUND,
            "The file was moved or deleted.",
        ));
    }
    Ok(p)
}

async fn file(State(app): State<AppHandle>, Path((id, _name)): Path<(String, String)>) -> Response {
    let p = match resolve(&app, &id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let Ok(f) = tokio::fs::File::open(&p).await else {
        return fail(StatusCode::NOT_FOUND, "Not found");
    };
    let len = f.metadata().await.map(|m| m.len()).unwrap_or(0);
    let name = file_name(&p.to_string_lossy());
    let disposition = format!("attachment; filename*=UTF-8''{}", url_segment(&name));
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(f));
    (
        [
            (header::CONTENT_TYPE, mime_for(&name).to_string()),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        body,
    )
        .into_response()
}

async fn page(State(app): State<AppHandle>, Path((id, page)): Path<(String, usize)>) -> Response {
    let p = match resolve(&app, &id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    match tokio::task::spawn_blocking(move || yomimi_media::cbz::read_page(&p, page)).await {
        Ok(Ok(bytes)) => {
            let mime = yomimi_media::cbz::mime_for(yomimi_media::cbz::image_ext(&bytes));
            (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "max-age=3600"),
                ],
                bytes,
            )
                .into_response()
        }
        _ => fail(StatusCode::NOT_FOUND, "Page not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_ids() {
        for s in [
            "/home/a b/Ink & Ash - Ch. 001.cbz",
            "C:\\Manga\\漫画.epub",
            "",
        ] {
            assert_eq!(decode_id(&encode_id(s)).as_deref(), Some(s));
        }
        assert_eq!(decode_id("abc"), None);
        assert_eq!(decode_id("zz"), None);
    }

    #[test]
    fn formats_times_and_types() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_510_429_882), "2017-11-11T19:51:22Z");
        assert_eq!(mime_for("a/b.CBZ"), "application/vnd.comicbook+zip");
        assert_eq!(mime_for("x.epub"), "application/epub+zip");
        assert_eq!(mime_for("x"), "application/octet-stream");
    }

    #[test]
    fn reads_basic_auth() {
        let mut h = HeaderMap::new();
        h.insert(
            header::AUTHORIZATION,
            "Basic dXNlcjpwYXNzOndvcmQ=".parse().unwrap(),
        );
        assert_eq!(basic_password(&h).as_deref(), Some("pass:word"));
        h.insert(header::AUTHORIZATION, "Bearer x".parse().unwrap());
        assert_eq!(basic_password(&h), None);
    }

    #[test]
    fn builds_valid_feeds() {
        let e = Entry {
            id: "urn:x".into(),
            title: "Ink & Ash <1>".into(),
            updated: 0,
            summary: Some("a \"b\"".into()),
            links: vec![link(
                "http://opds-spec.org/acquisition",
                "application/epub+zip",
                "/opds/file/ab/x%20y.epub",
            )],
        };
        let xml = feed("urn:root", "Root", "/opds", NAV, &[e]);
        let doc = roxmltree::Document::parse(&xml).expect("feed must be valid XML");
        let entry = doc.descendants().find(|n| n.has_tag_name("entry")).unwrap();
        assert_eq!(
            entry
                .descendants()
                .find(|n| n.has_tag_name("title"))
                .unwrap()
                .text(),
            Some("Ink & Ash <1>")
        );
        assert!(xml.contains("kind=navigation"));
    }
}
