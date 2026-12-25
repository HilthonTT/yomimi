//! Serves the video and its subtitles to the device while something is cast.
//!
//! The app's own media server only listens on this computer. This one listens on the network
//! the device is on, answers that device alone, and has nothing but what is on the TV.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::{Source, vtt};

/// What the device may fetch now.
#[derive(Clone, Debug, Default)]
pub struct Stream {
    /// Counts the times a video was loaded, so a late request for the last one can't stop this one.
    pub load: u32,
    pub session: String,
    /// Where the video starts, in seconds.
    pub start: f64,
    pub audio: usize,
    pub track: Option<u64>,
    pub delay: f64,
    /// Until when the device has subtitles, once it fetched them.
    pub sent: Option<f64>,
}

struct Shared {
    source: Arc<dyn Source>,
    stream: Mutex<Stream>,
    device: IpAddr,
}

pub struct Server {
    shared: Arc<Shared>,
    base: String,
    task: tokio::task::AbortHandle,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    pub async fn start(
        source: Arc<dyn Source>,
        local: IpAddr,
        device: IpAddr,
    ) -> anyhow::Result<Self> {
        let listener = tokio::net::TcpListener::bind((local, 0)).await?;
        let token = uuid::Uuid::new_v4().simple().to_string();
        let base = format!("http://{}/{token}", listener.local_addr()?);
        let shared = Arc::new(Shared {
            source,
            stream: Mutex::default(),
            device,
        });
        let routes = Router::new()
            .route("/{load}/video.mp4", get(video))
            .route("/{load}/subs/{part}", get(subtitles));
        let app = Router::new()
            .nest(&format!("/{token}"), routes)
            .layer(middleware::from_fn_with_state(shared.clone(), guard))
            .with_state(shared.clone());
        let service = app.into_make_service_with_connect_info::<SocketAddr>();
        let task = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, service).await {
                tracing::error!("cast server stopped: {e}");
            }
        });
        Ok(Self {
            shared,
            base,
            task: task.abort_handle(),
        })
    }

    pub fn update<T>(&self, f: impl FnOnce(&mut Stream) -> T) -> T {
        f(&mut self.shared.stream.lock().unwrap())
    }

    pub fn video_url(&self, load: u32) -> String {
        format!("{}/{load}/video.mp4", self.base)
    }

    pub fn subtitles_url(&self, load: u32, part: u32) -> String {
        format!("{}/{load}/subs/{part}.vtt", self.base)
    }
}

async fn guard(
    State(s): State<Arc<Shared>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    if peer.ip().to_canonical() != s.device.to_canonical() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = if req.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(req).await
    };
    // The player only shows subtitles when the video and they allow other origins.
    for (name, value) in [
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "Content-Type, Accept-Encoding, Range",
        ),
        (header::ACCESS_CONTROL_ALLOW_METHODS, "GET, HEAD, OPTIONS"),
    ] {
        res.headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    res
}

impl Shared {
    fn current(&self, load: u32) -> Option<Stream> {
        Some(self.stream.lock().unwrap().clone()).filter(|s| s.load == load)
    }
}

async fn video(State(s): State<Arc<Shared>>, Path(load): Path<u32>, method: Method) -> Response {
    let Some(now) = s.current(load) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let headers = [
        (header::CONTENT_TYPE, "video/mp4"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    // Opening the stream ends the one before it, so don't for a request that wants no video.
    if method == Method::HEAD {
        return headers.into_response();
    }
    match s.source.video(&now.session, now.start, now.audio).await {
        Ok(stream) => (headers, Body::from_stream(stream)).into_response(),
        Err(e) => {
            tracing::warn!("cast video: {e:#}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

async fn subtitles(
    State(s): State<Arc<Shared>>,
    Path((load, _part)): Path<(u32, String)>,
) -> Response {
    let Some(now) = s.current(load) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (events, complete) = now
        .track
        .and_then(|t| s.source.subtitles(&now.session, t))
        .unwrap_or_default();
    let body = vtt::from_ass(&events, now.start - now.delay);
    let until = if complete {
        f64::INFINITY
    } else {
        vtt::last_end(&events)
    };
    let mut stream = s.stream.lock().unwrap();
    if stream.load == load && stream.track == now.track {
        stream.sent = Some(until);
    }
    drop(stream);
    (
        [
            (header::CONTENT_TYPE, "text/vtt; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}
