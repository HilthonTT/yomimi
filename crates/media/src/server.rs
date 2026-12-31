//! Local HTTP server for the webview: video, subtitles, fonts and manga pages.
//! Bound to 127.0.0.1 on a random port, every route behind a per-run token.

use std::io::SeekFrom;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use tower_http::cors::CorsLayer;

use crate::hub::MediaHub;

struct AppError(anyhow::Error);

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let msg = format!("{:#}", self.0);
        let code =
            if msg.contains("not found") || msg.contains("unknown") || msg.contains("out of range")
            {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::BAD_GATEWAY
            };
        (code, msg).into_response()
    }
}

type Res = Result<Response, AppError>;

/// Starts the server and returns its base URL.
pub async fn start(hub: Arc<MediaHub>) -> anyhow::Result<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let base = format!("http://127.0.0.1:{port}/{}", hub.token);
    hub.set_base(base.clone());

    let app = router(hub).layer(CorsLayer::permissive());
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("media server stopped: {e}");
        }
    });
    Ok(base)
}

pub fn router(hub: Arc<MediaHub>) -> Router {
    let routes = Router::new()
        .route("/raw/{torrent}/{file}", get(raw))
        .route("/play/{session}", get(play))
        .route("/seek/{session}", get(seek))
        .route("/subs/{session}", get(subtitles))
        .route("/fonts/{session}/{name}", get(font))
        .route("/page/{key}/{index}", get(page))
        .route("/book/{key}/{*path}", get(book))
        .route("/background", get(background))
        .route("/custom-cover/{name}", get(custom_cover))
        .route("/cover", get(cover));
    Router::new()
        .nest(&format!("/{}", hub.token), routes)
        .with_state(hub)
}

fn parse_range(h: &HeaderMap, len: u64) -> Option<(u64, u64)> {
    let v = h
        .get(header::RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes=")?;
    let (a, b) = v.split(',').next()?.split_once('-')?;
    let (start, end) = match (a.trim(), b.trim()) {
        ("", suffix) => {
            let n: u64 = suffix.parse().ok()?;
            (len.saturating_sub(n), len.checked_sub(1)?)
        }
        (s, "") => (s.parse().ok()?, len.checked_sub(1)?),
        (s, e) => (
            s.parse().ok()?,
            e.parse::<u64>().ok()?.min(len.checked_sub(1)?),
        ),
    };
    (start <= end && start < len).then_some((start, end))
}

async fn raw(
    State(hub): State<Arc<MediaHub>>,
    Path((id, file)): Path<(usize, usize)>,
    headers: HeaderMap,
) -> Res {
    let len = {
        let h = hub.torrents.get(id)?;
        h.with_metadata(|m| m.file_infos.get(file).map(|f| f.len))?
            .ok_or_else(|| anyhow::anyhow!("file not found"))?
    };
    let mut stream = hub.torrents.stream(id, file).await?;
    let mime = HeaderValue::from_static("application/octet-stream");
    let Some((start, end)) = parse_range(&headers, len) else {
        if headers.contains_key(header::RANGE) {
            return Ok((
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{len}"))],
            )
                .into_response());
        }
        let body = Body::from_stream(ReaderStream::with_capacity(stream, 256 * 1024));
        return Ok(Response::builder()
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, len)
            .body(body)?);
    };
    stream.seek(SeekFrom::Start(start)).await?;
    let body = Body::from_stream(ReaderStream::with_capacity(
        stream.take(end - start + 1),
        256 * 1024,
    ));
    Ok(Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, end - start + 1)
        .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
        .body(body)?)
}

#[derive(Deserialize)]
struct PlayQuery {
    /// Who is watching, so people sharing a session don't stop each other's stream.
    client: Option<String>,
    #[serde(default)]
    t: f64,
    #[serde(default)]
    audio: usize,
}

async fn play(
    State(hub): State<Arc<MediaHub>>,
    Path(id): Path<String>,
    Query(q): Query<PlayQuery>,
) -> Res {
    let stream = hub.play(&id, q.client.as_deref(), q.t, q.audio).await?;
    Ok(Response::builder()
        .header(header::CONTENT_TYPE, "video/mp4")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(stream))?)
}

async fn seek(
    State(hub): State<Arc<MediaHub>>,
    Path(id): Path<String>,
    Query(q): Query<PlayQuery>,
) -> Res {
    let start = hub.seek_start(&id, q.t).await?;
    Ok(axum::Json(serde_json::json!({ "start": start })).into_response())
}

#[derive(Deserialize)]
struct SubsQuery {
    track: Option<u64>,
    #[serde(default)]
    cursor: usize,
}

async fn subtitles(
    State(hub): State<Arc<MediaHub>>,
    Path(id): Path<String>,
    Query(q): Query<SubsQuery>,
) -> Res {
    let s = hub.session(&id)?;
    Ok(axum::Json(s.subs.snapshot(q.track, q.cursor)).into_response())
}

async fn font(State(hub): State<Arc<MediaHub>>, Path((id, name)): Path<(String, String)>) -> Res {
    let s = hub.session(&id)?;
    let data = s
        .subs
        .font(&name)
        .ok_or_else(|| anyhow::anyhow!("font not found"))?;
    let mime = match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("otf") => "font/otf",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttc") => "font/collection",
        _ => "font/ttf",
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "max-age=86400"),
        ],
        data.as_ref().clone(),
    )
        .into_response())
}

async fn page(State(hub): State<Arc<MediaHub>>, Path((key, index)): Path<(String, usize)>) -> Res {
    let bytes = hub.pages.get(&key, index).await?;
    let mime = crate::cbz::mime_for(crate::cbz::image_ext(&bytes));
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "max-age=3600"),
        ],
        bytes,
    )
        .into_response())
}

async fn book(State(hub): State<Arc<MediaHub>>, Path((key, inner)): Path<(String, String)>) -> Res {
    let path = hub
        .books
        .read()
        .unwrap()
        .get(&key)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("book not open"))?;
    let (bytes, mime) =
        tokio::task::spawn_blocking(move || crate::novel::read_resource(&path, &inner)).await??;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "max-age=3600"),
        ],
        bytes,
    )
        .into_response())
}

async fn background(State(hub): State<Arc<MediaHub>>) -> Res {
    let path = hub
        .background
        .read()
        .unwrap()
        .clone()
        .ok_or_else(|| anyhow::anyhow!("background not found"))?;
    let bytes = tokio::fs::read(&path).await?;
    let mime = crate::cbz::mime_for(crate::cbz::image_ext(&bytes));
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response())
}

/// A plain file name, so a request can't leave the covers folder.
fn is_cover_name(name: &str) -> bool {
    !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
}

async fn custom_cover(State(hub): State<Arc<MediaHub>>, Path(name): Path<String>) -> Res {
    if !is_cover_name(&name) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let path = hub.covers.read().unwrap().join(name);
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let mime = crate::cbz::mime_for(crate::cbz::image_ext(&bytes));
    // A new cover gets a new name, so this one never changes.
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response())
}

/// Hosts whose covers the webview can't load directly: MangaDex answers browser
/// requests for covers with a bot challenge, so they're fetched from here instead.
const COVER_HOSTS: &[&str] = &["uploads.mangadex.org"];

#[derive(Deserialize)]
struct CoverQuery {
    u: String,
}

async fn cover(State(hub): State<Arc<MediaHub>>, Query(q): Query<CoverQuery>) -> Res {
    let url = url::Url::parse(&q.u)?;
    if url.scheme() != "https" || !url.host_str().is_some_and(|h| COVER_HOSTS.contains(&h)) {
        return Ok((StatusCode::FORBIDDEN, "cover host not allowed").into_response());
    }
    let res = hub
        .pages
        .http()
        .get(url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?;
    let bytes = res.bytes().await?;
    if crate::cbz::looks_like_text(&bytes) {
        return Err(anyhow::anyhow!("cover isn't an image").into());
    }
    let mime = crate::cbz::mime_for(crate::cbz::image_ext(&bytes));
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_names_stay_in_the_folder() {
        assert!(is_cover_name("12-1700000000000.webp"));
        for bad in [
            "../yomimi.db",
            "..",
            ".hidden",
            "a/b.png",
            "a\\b.png",
            "C:x.png",
        ] {
            assert!(!is_cover_name(bad), "{bad}");
        }
    }

    #[test]
    fn ranges() {
        let mut h = HeaderMap::new();
        let mut r = |v: &str| {
            h.insert(header::RANGE, v.parse().unwrap());
            parse_range(&h, 1000)
        };
        assert_eq!(r("bytes=0-"), Some((0, 999)));
        assert_eq!(r("bytes=100-199"), Some((100, 199)));
        assert_eq!(r("bytes=900-5000"), Some((900, 999)));
        assert_eq!(r("bytes=-100"), Some((900, 999)));
        assert_eq!(r("bytes=1000-"), None);
    }
}
