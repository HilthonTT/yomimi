mod dispatch;
mod opds;
mod party;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::convert::Infallible;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Listener, Manager};
use tokio::sync::{broadcast, watch};
use yomimi_core::RemoteStatus;

pub use party::Party;

use crate::AppState;

const COOKIE: &str = "yomimi_remote";
const SECRET: &str = "remote-password";
const FORWARDED: &[&str] = &[
    "toast",
    "library-changed",
    "local-changed",
    "auth-changed",
    "downloads-changed",
    "scan-progress",
    "airing-changed",
    "auto-download-changed",
    "client-changed",
    "debrid-changed",
    "debrid-progress",
    "party-state",
    "sync-changed",
];

tokio::task_local! {
    static REMOTE_CALL: ();
}

pub fn is_remote_call() -> bool {
    REMOTE_CALL.try_with(|_| ()).is_ok()
}

struct Running {
    port: u16,
    stop: watch::Sender<bool>,
}

pub struct Remote {
    running: Mutex<Option<Running>>,
    applying: tokio::sync::Mutex<()>,
    sessions: Mutex<HashSet<String>>,
    failures: Mutex<(u32, Option<Instant>)>,
    error: Mutex<Option<String>>,
    events: broadcast::Sender<(String, String)>,
    pub party: Party,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            running: Mutex::new(None),
            applying: tokio::sync::Mutex::new(()),
            sessions: Mutex::new(HashSet::new()),
            failures: Mutex::new((0, None)),
            error: Mutex::new(None),
            events: broadcast::channel(256).0,
            party: Party::default(),
        }
    }
}

pub fn lan_addresses(port: u16) -> Vec<String> {
    let mut out = vec![];
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
        && sock.connect("192.0.2.1:80").is_ok()
        && let Ok(addr) = sock.local_addr()
        && !addr.ip().is_loopback()
    {
        out.push(format!("http://{}:{port}", addr.ip()));
    }
    out.push(format!("http://localhost:{port}"));
    out
}

pub async fn status(app: &AppHandle) -> RemoteStatus {
    let state = app.state::<AppState>();
    let port = state.remote.running.lock().unwrap().as_ref().map(|r| r.port);
    let has_password = crate::token::load_secret(&state.paths.data, SECRET).await.is_some();
    RemoteStatus {
        running: port.is_some(),
        port: port.unwrap_or(state.settings().await.remote.port),
        urls: port.map(lan_addresses).unwrap_or_default(),
        has_password,
        error: state.remote.error.lock().unwrap().clone(),
    }
}

pub async fn set_password(app: &AppHandle, password: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    if password.chars().count() < 6 {
        anyhow::bail!("Use at least 6 characters.");
    }
    crate::token::save_secret(&state.paths.data, SECRET, password).await?;
    state.remote.sessions.lock().unwrap().clear();
    apply(app).await;
    Ok(())
}

pub fn forward_events(app: &AppHandle) {
    for name in FORWARDED {
        let app2 = app.clone();
        app.listen_any(*name, move |event| {
            let _ = app2.state::<AppState>().remote.events.send((name.to_string(), event.payload().to_string()));
        });
    }
}

pub async fn apply(app: &AppHandle) {
    let state = app.state::<AppState>();
    let _applying = state.remote.applying.lock().await;
    let cfg = state.settings().await.remote;
    let has_password = crate::token::load_secret(&state.paths.data, SECRET).await.is_some();
    let want = (cfg.enabled && has_password).then_some(cfg.port);
    let current = state.remote.running.lock().unwrap().as_ref().map(|r| r.port);
    if want == current {
        return;
    }
    if let Some(r) = state.remote.running.lock().unwrap().take() {
        let _ = r.stop.send(true);
    }
    *state.remote.error.lock().unwrap() = None;
    let Some(port) = want else { return };
    let listener = match tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await {
        Ok(l) => l,
        Err(e) => {
            let text = match e.kind() {
                std::io::ErrorKind::AddrInUse => format!("Port {port} is already used by another program. Choose a different port above."),
                std::io::ErrorKind::PermissionDenied => format!("yomimi isn't allowed to use port {port}. Choose a port above 1024."),
                _ => format!("Couldn't use port {port}: {e}"),
            };
            *state.remote.error.lock().unwrap() = Some(text);
            return;
        }
    };
    let (tx, mut rx) = watch::channel(false);
    *state.remote.running.lock().unwrap() = Some(Running { port, stop: tx });
    let router = router(app.clone());
    tauri::async_runtime::spawn(async move {
        let serve = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(async move {
            let _ = rx.wait_for(|stop| *stop).await;
        });
        if let Err(e) = serve.await {
            tracing::error!("remote server stopped: {e}");
        }
    });
    tracing::info!("remote access on port {port}");
}

fn router(app: AppHandle) -> Router {
    let hub = app.state::<AppState>().hub.clone();
    let private = Router::new()
        .route("/api/rpc/{cmd}", post(rpc))
        .route("/api/events", get(events))
        .route("/api/logout", post(logout))
        .nest_service("/media", yomimi_media::server::router(hub))
        .fallback(get(asset))
        .layer(middleware::from_fn_with_state(app.clone(), auth));
    let opds = opds::routes().layer(middleware::from_fn_with_state(app.clone(), opds::auth));
    Router::new()
        .merge(opds)
        .route("/login", get(|| async { Html(LOGIN) }))
        .route("/api/login", post(login))
        .route("/mark.svg", get(asset))
        .merge(private)
        .with_state(app)
}

fn session_cookie(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.to_string())
}

async fn auth(State(app): State<AppHandle>, req: Request, next: Next) -> Response {
    let ok = session_cookie(req.headers()).is_some_and(|c| app.state::<AppState>().remote.sessions.lock().unwrap().contains(&c));
    if ok {
        return next.run(req).await;
    }
    if req.uri().path().starts_with("/api/") || req.uri().path().starts_with("/media/") {
        return (StatusCode::UNAUTHORIZED, "Sign in again.").into_response();
    }
    Redirect::to("/login").into_response()
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn check_password(app: &AppHandle, password: &str) -> Result<(), Response> {
    let state = app.state::<AppState>();
    {
        let f = state.remote.failures.lock().unwrap();
        if f.0 >= 5 && f.1.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return Err((StatusCode::TOO_MANY_REQUESTS, "Too many attempts. Wait a minute.").into_response());
        }
    }
    let expected = crate::token::load_secret(&state.paths.data, SECRET).await.unwrap_or_default();
    if expected.is_empty() || !same(password, &expected) {
        {
            let mut f = state.remote.failures.lock().unwrap();
            if f.1.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                *f = (0, Some(Instant::now()));
            }
            f.0 += 1;
        }
        return Err((StatusCode::UNAUTHORIZED, "Wrong password.").into_response());
    }
    *state.remote.failures.lock().unwrap() = (0, None);
    Ok(())
}

async fn login(State(app): State<AppHandle>, axum::Json(body): axum::Json<LoginBody>) -> Response {
    if let Err(r) = check_password(&app, &body.password).await {
        tokio::time::sleep(Duration::from_millis(800)).await;
        return r;
    }
    let state = app.state::<AppState>();
    let token = uuid::Uuid::new_v4().simple().to_string();
    state.remote.sessions.lock().unwrap().insert(token.clone());
    let cookie = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=2592000");
    ([(header::SET_COOKIE, cookie)], "ok").into_response()
}

async fn logout(State(app): State<AppHandle>, headers: HeaderMap) -> Response {
    if let Some(c) = session_cookie(&headers) {
        app.state::<AppState>().remote.sessions.lock().unwrap().remove(&c);
    }
    ([(header::SET_COOKIE, format!("{COOKIE}=; Path=/; Max-Age=0"))], "ok").into_response()
}

fn rewrite(app: &AppHandle, json: String) -> String {
    let hub = &app.state::<AppState>().hub;
    let base = hub.base();
    if base.is_empty() { json } else { json.replace(base, &format!("/media/{}", hub.token)) }
}

async fn rpc(State(app): State<AppHandle>, Path(cmd): Path<String>, body: Option<axum::Json<Value>>) -> Response {
    let args = body.map(|b| b.0).unwrap_or(Value::Object(Default::default()));
    let res = REMOTE_CALL.scope((), dispatch::dispatch(&app, &cmd, args)).await;
    match res {
        Ok(v) => {
            let text = rewrite(&app, serde_json::to_string(&v).unwrap_or_else(|_| "null".into()));
            ([(header::CONTENT_TYPE, "application/json")], text).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, axum::Json(e)).into_response(),
    }
}

async fn events(State(app): State<AppHandle>) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    let rx = app.state::<AppState>().remote.events.subscribe();
    let stop = app.state::<AppState>().remote.running.lock().unwrap().as_ref().map(|r| r.stop.subscribe());
    let stream = futures::stream::unfold((rx, stop, app), |(mut rx, mut stop, app)| async move {
        let stop_rx = stop.as_mut()?;
        loop {
            let next = tokio::select! {
                next = rx.recv() => next,
                _ = stop_rx.wait_for(|stop| *stop) => return None,
            };
            match next {
                Ok((name, payload)) => {
                    let data = format!("{{\"event\":{},\"payload\":{}}}", serde_json::to_string(&name).unwrap_or_default(), rewrite(&app, payload));
                    return Some((Ok(Event::default().data(data)), (rx, stop, app)));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn asset(State(app): State<AppHandle>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/').to_string();
    let resolver = app.asset_resolver();
    let found = if path.is_empty() { None } else { resolver.get(path.clone()) };
    let (asset, is_index) = match found {
        Some(a) => (Some(a), false),
        None if !path.contains('.') => (resolver.get("index.html".into()), true),
        None => (None, false),
    };
    let Some(asset) = asset else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let cache = if is_index || path.ends_with(".html") { "no-cache" } else { "public, max-age=3600" };
    Response::builder()
        .header(header::CONTENT_TYPE, asset.mime_type)
        .header(header::CACHE_CONTROL, cache)
        .body(Body::from(asset.bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

const LOGIN: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>yomimi</title>
<link rel="icon" href="/mark.svg">
<style>
  body { margin: 0; min-height: 100vh; display: grid; place-items: center; background: #0b0b0c; color: #ededef; font: 15px/1.5 system-ui, sans-serif; }
  form { width: min(320px, 86vw); display: flex; flex-direction: column; gap: 14px; text-align: center; }
  img { width: 56px; margin: 0 auto 6px; }
  h1 { margin: 0; font-size: 20px; font-weight: 600; }
  p { margin: 0; color: #8b8d98; font-size: 13px; }
  input { height: 42px; border-radius: 12px; border: 1px solid #2e2e33; background: #18181b; color: inherit; padding: 0 14px; font: inherit; }
  input:focus { outline: none; border-color: #6e56cf; }
  button { height: 42px; border: 0; border-radius: 999px; background: #6e56cf; color: white; font: inherit; font-weight: 600; cursor: pointer; }
  #err { color: #ff6369; min-height: 1.5em; }
</style>
</head>
<body>
<form id="f">
  <img src="/mark.svg" alt="">
  <h1>yomimi</h1>
  <p>Enter the remote access password set in the desktop app.</p>
  <input id="pw" type="password" placeholder="Password" autocomplete="current-password" autofocus>
  <button>Sign in</button>
  <p id="err"></p>
</form>
<script>
  document.getElementById("f").addEventListener("submit", async (e) => {
    e.preventDefault();
    const res = await fetch("/api/login", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ password: document.getElementById("pw").value }) });
    if (res.ok) location.href = "/";
    else document.getElementById("err").textContent = await res.text();
  });
</script>
</body>
</html>
"#;
