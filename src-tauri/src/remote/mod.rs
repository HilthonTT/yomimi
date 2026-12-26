mod dispatch;
mod opds;
mod party;
pub(crate) mod tls;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Path, Request, State};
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
    "covers-changed",
    "chapters-changed",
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
    "settings-changed",
];

tokio::task_local! {
    static REMOTE_CALL: ();
}

pub fn is_remote_call() -> bool {
    REMOTE_CALL.try_with(|_| ()).is_ok()
}

struct Running {
    port: u16,
    https: bool,
    stop: watch::Sender<bool>,
}

pub struct Remote {
    running: Mutex<Option<Running>>,
    applying: tokio::sync::Mutex<()>,
    sessions: Mutex<HashSet<String>>,
    failures: Mutex<Failures>,
    /// SHA-256 of the last password that was checked against the stored hash, so OPDS apps
    /// that send it with every request don't pay for Argon2 each time.
    verified: Mutex<Option<[u8; 32]>>,
    error: Mutex<Option<String>>,
    /// SHA-256 fingerprint of the HTTPS certificate while HTTPS is on.
    fingerprint: Mutex<Option<String>>,
    /// Bumped by "sign out all devices", so open event streams can end.
    sign_outs: watch::Sender<u64>,
    events: broadcast::Sender<(String, String)>,
    pub party: Party,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            running: Mutex::new(None),
            applying: tokio::sync::Mutex::new(()),
            sessions: Mutex::new(HashSet::new()),
            failures: Mutex::new(Failures::default()),
            verified: Mutex::new(None),
            error: Mutex::new(None),
            fingerprint: Mutex::new(None),
            sign_outs: watch::channel(0).0,
            events: broadcast::channel(256).0,
            party: Party::default(),
        }
    }
}

fn lan_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    (!ip.is_loopback()).then_some(ip)
}

pub fn lan_addresses(port: u16, https: bool) -> Vec<String> {
    let scheme = if https { "https" } else { "http" };
    let mut out = vec![];
    if let Some(ip) = lan_ip() {
        out.push(format!("{scheme}://{ip}:{port}"));
    }
    out.push(format!("{scheme}://localhost:{port}"));
    out
}

/// The names and addresses the HTTPS certificate is made for.
fn cert_hosts() -> Vec<String> {
    let mut hosts = vec!["localhost".to_string(), "127.0.0.1".to_string()];
    hosts.extend(lan_ip().map(|ip| ip.to_string()));
    hosts
}

pub async fn status(app: &AppHandle) -> RemoteStatus {
    let state = app.state::<AppState>();
    let running = state
        .remote
        .running
        .lock()
        .unwrap()
        .as_ref()
        .map(|r| (r.port, r.https));
    let has_password = crate::token::load_secret(&state.paths.data, SECRET)
        .await
        .is_some();
    let cfg = state.settings().await.remote;
    RemoteStatus {
        running: running.is_some(),
        port: running.map_or(cfg.port, |r| r.0),
        urls: running
            .map(|(port, https)| lan_addresses(port, https))
            .unwrap_or_default(),
        has_password,
        error: state.remote.error.lock().unwrap().clone(),
        https: running.map_or(cfg.https, |r| r.1),
        fingerprint: state.remote.fingerprint.lock().unwrap().clone(),
        devices: state.remote.sessions.lock().unwrap().len(),
    }
}

pub async fn set_password(app: &AppHandle, password: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    if password.chars().count() < 6 {
        anyhow::bail!("Use at least 6 characters.");
    }
    let hashed = hash_password(password.to_string()).await?;
    crate::token::save_secret(&state.paths.data, SECRET, &hashed).await?;
    sign_out_all(app);
    apply(app).await;
    Ok(())
}

/// Uses the password from the environment, when there is one, and starts the server.
pub async fn start(app: &AppHandle) {
    if let Ok(password) = std::env::var(yomimi_engine::env::REMOTE_PASSWORD)
        && !password.is_empty()
    {
        let data = &app.state::<AppState>().paths.data;
        let stored = crate::token::load_secret(data, SECRET)
            .await
            .unwrap_or_default();
        if verify_password(stored, password.clone()).await != (true, false)
            && let Err(e) = set_password(app, &password).await
        {
            tracing::error!("couldn't use YOMIMI_REMOTE_PASSWORD: {e:#}");
        }
    }
    apply(app).await;
}

/// Ends every browser session. Reading apps that send the password with each request
/// (OPDS) keep working until the password changes.
pub fn sign_out_all(app: &AppHandle) {
    let state = app.state::<AppState>();
    // Held until the count goes up, so a password check can't cache a password between the two.
    let mut verified = state.remote.verified.lock().unwrap();
    *verified = None;
    state.remote.sessions.lock().unwrap().clear();
    state.remote.sign_outs.send_modify(|n| *n += 1);
}

pub fn forward_events(app: &AppHandle) {
    for name in FORWARDED {
        let app2 = app.clone();
        app.listen_any(*name, move |event| {
            let _ = app2
                .state::<AppState>()
                .remote
                .events
                .send((name.to_string(), event.payload().to_string()));
        });
    }
}

pub async fn apply(app: &AppHandle) {
    let state = app.state::<AppState>();
    let _applying = state.remote.applying.lock().await;
    let cfg = state.settings().await.remote;
    let has_password = crate::token::load_secret(&state.paths.data, SECRET)
        .await
        .is_some();
    let want = (cfg.enabled && has_password).then_some((cfg.port, cfg.https));
    let current = state
        .remote
        .running
        .lock()
        .unwrap()
        .as_ref()
        .map(|r| (r.port, r.https));
    if want == current {
        return;
    }
    let stopped_port = state.remote.running.lock().unwrap().take().map(|r| {
        let _ = r.stop.send(true);
        r.port
    });
    *state.remote.error.lock().unwrap() = None;
    *state.remote.fingerprint.lock().unwrap() = None;
    let Some((port, https)) = want else { return };
    let cert = if https {
        let (dir, hosts) = (state.paths.data.clone(), cert_hosts());
        match tokio::task::spawn_blocking(move || tls::load_or_create(&dir, &hosts)).await {
            Ok(Ok(c)) => Some(c),
            Ok(Err(e)) => {
                tracing::error!("remote access HTTPS: {e:#}");
                *state.remote.error.lock().unwrap() = Some(format!(
                    "Couldn't set up HTTPS: {e:#}. Turn HTTPS off to use remote access without it."
                ));
                return;
            }
            Err(e) => {
                *state.remote.error.lock().unwrap() = Some(format!("Couldn't set up HTTPS: {e}"));
                return;
            }
        }
    } else {
        None
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let wait = if stopped_port == Some(port) {
        Duration::from_secs(3)
    } else {
        Duration::ZERO
    };
    let listener = match bind(addr, wait).await {
        Ok(l) => l,
        Err(e) => {
            let text = match e.kind() {
                std::io::ErrorKind::AddrInUse => format!(
                    "Port {port} is already used by another program. Choose a different port above."
                ),
                std::io::ErrorKind::PermissionDenied => {
                    format!("yomimi isn't allowed to use port {port}. Choose a port above 1024.")
                }
                _ => format!("Couldn't use port {port}: {e}"),
            };
            *state.remote.error.lock().unwrap() = Some(text);
            return;
        }
    };
    let (tx, mut rx) = watch::channel(false);
    *state.remote.fingerprint.lock().unwrap() = cert.as_ref().map(|c| c.fingerprint.clone());
    *state.remote.running.lock().unwrap() = Some(Running {
        port,
        https,
        stop: tx,
    });
    let service = router(app.clone()).into_make_service_with_connect_info::<tls::Peer>();
    let stopped = async move {
        let _ = rx.wait_for(|stop| *stop).await;
    };
    tauri::async_runtime::spawn(async move {
        let res = match cert {
            Some(c) => match tls::TlsListener::new(listener, c.acceptor) {
                Ok(l) => {
                    axum::serve(l, service)
                        .with_graceful_shutdown(stopped)
                        .await
                }
                Err(e) => Err(e),
            },
            None => {
                axum::serve(listener, service)
                    .with_graceful_shutdown(stopped)
                    .await
            }
        };
        if let Err(e) = res {
            tracing::error!("remote server stopped: {e}");
        }
    });
    tracing::info!(
        "remote access on port {port}{}",
        if https { " (HTTPS)" } else { "" }
    );
}

/// Listens on `addr`. A server that was just told to stop frees its port a moment later, so
/// this keeps trying a port in use for up to `wait`.
async fn bind(addr: SocketAddr, wait: Duration) -> std::io::Result<tokio::net::TcpListener> {
    let started = Instant::now();
    loop {
        match tokio::net::TcpListener::bind(addr).await {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && started.elapsed() < wait => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            res => return res,
        }
    }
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
    let ok = session_cookie(req.headers()).is_some_and(|c| {
        app.state::<AppState>()
            .remote
            .sessions
            .lock()
            .unwrap()
            .contains(&c)
    });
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

const MAX_FAILURES: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(60);

/// Failed sign-ins per address. Each address is locked out on its own, so someone else on the
/// network can't lock the owner out by guessing.
#[derive(Default)]
pub(super) struct Failures(HashMap<IpAddr, (u32, Instant)>);

impl Failures {
    pub(super) fn locked(&self, ip: IpAddr) -> bool {
        self.0
            .get(&ip)
            .is_some_and(|(n, since)| *n >= MAX_FAILURES && since.elapsed() < LOCKOUT)
    }

    pub(super) fn failed(&mut self, ip: IpAddr) {
        self.0.retain(|_, (_, since)| since.elapsed() < LOCKOUT);
        let e = self.0.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
    }

    pub(super) fn succeeded(&mut self, ip: IpAddr) {
        self.0.remove(&ip);
    }
}

fn digest(s: &str) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(s.as_bytes()).into()
}

/// Compares two secrets in constant time. Both are hashed first, so the time taken doesn't
/// depend on their lengths either.
pub(super) fn same(a: &str, b: &str) -> bool {
    same_digest(&digest(a), &digest(b))
}

fn same_digest(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub(super) async fn hash_password(password: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::{PasswordHasher, SaltString, rand_core::OsRng};
        argon2::Argon2::default()
            .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|h| h.to_string())
            .map_err(|e| anyhow::anyhow!("couldn't hash the password: {e}"))
    })
    .await?
}

/// Checks `password` against what's stored: an Argon2 hash, or the plain text older versions
/// saved. Returns whether it matched and whether the stored value should be upgraded.
pub(super) async fn verify_password(stored: String, password: String) -> (bool, bool) {
    if !stored.starts_with("$argon2") {
        return (!stored.is_empty() && same(&password, &stored), true);
    }
    let ok = tokio::task::spawn_blocking(move || {
        use argon2::password_hash::{PasswordHash, PasswordVerifier};
        PasswordHash::new(&stored).is_ok_and(|h| {
            argon2::Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
    })
    .await
    .unwrap_or(false);
    (ok, false)
}

async fn check_password(app: &AppHandle, ip: IpAddr, password: &str) -> Result<(), Response> {
    let state = app.state::<AppState>();
    if state.remote.failures.lock().unwrap().locked(ip) {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts. Wait a minute.",
        )
            .into_response());
    }
    let given = digest(password);
    loop {
        if state
            .remote
            .verified
            .lock()
            .unwrap()
            .is_some_and(|d| same_digest(&d, &given))
        {
            break;
        }
        // Counted before the slow check, so many guesses sent at once can't all get past the
        // lockout. A success clears it.
        {
            let mut failures = state.remote.failures.lock().unwrap();
            if failures.locked(ip) {
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    "Too many attempts. Wait a minute.",
                )
                    .into_response());
            }
            failures.failed(ip);
        }
        let generation = *state.remote.sign_outs.borrow();
        let stored = crate::token::load_secret(&state.paths.data, SECRET)
            .await
            .unwrap_or_default();
        let (ok, upgrade) = verify_password(stored, password.to_string()).await;
        if !ok {
            return Err((StatusCode::UNAUTHORIZED, "Wrong password.").into_response());
        }
        if *state.remote.sign_outs.borrow() != generation {
            // The password may have changed while it was checked: check against the new one.
            continue;
        }
        if upgrade {
            match hash_password(password.to_string()).await {
                Ok(h) => {
                    if let Err(e) = crate::token::save_secret(&state.paths.data, SECRET, &h).await {
                        tracing::warn!("couldn't upgrade the remote access password: {e:#}");
                    }
                }
                Err(e) => tracing::warn!("{e:#}"),
            }
        }
        let mut verified = state.remote.verified.lock().unwrap();
        if *state.remote.sign_outs.borrow() != generation {
            continue;
        }
        *verified = Some(given);
        break;
    }
    state.remote.failures.lock().unwrap().succeeded(ip);
    Ok(())
}

async fn login(
    State(app): State<AppHandle>,
    ConnectInfo(tls::Peer(peer)): ConnectInfo<tls::Peer>,
    axum::Json(body): axum::Json<LoginBody>,
) -> Response {
    if let Err(r) = check_password(&app, peer.ip(), &body.password).await {
        tokio::time::sleep(Duration::from_millis(800)).await;
        return r;
    }
    let state = app.state::<AppState>();
    let token = uuid::Uuid::new_v4().simple().to_string();
    state.remote.sessions.lock().unwrap().insert(token.clone());
    let https = state
        .remote
        .running
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|r| r.https);
    let cookie = format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=2592000{}",
        if https { "; Secure" } else { "" }
    );
    ([(header::SET_COOKIE, cookie)], "ok").into_response()
}

async fn logout(State(app): State<AppHandle>, headers: HeaderMap) -> Response {
    if let Some(c) = session_cookie(&headers) {
        app.state::<AppState>()
            .remote
            .sessions
            .lock()
            .unwrap()
            .remove(&c);
    }
    (
        [(header::SET_COOKIE, format!("{COOKIE}=; Path=/; Max-Age=0"))],
        "ok",
    )
        .into_response()
}

/// Undoes `rewrite` for something a browser sends back, so this computer can use it too.
pub fn restore<T: serde::Serialize + serde::de::DeserializeOwned>(
    state: &AppState,
    value: T,
) -> anyhow::Result<T> {
    let base = state.hub.base();
    if base.is_empty() || !is_remote_call() {
        return Ok(value);
    }
    let json = serde_json::to_string(&value)?;
    Ok(serde_json::from_str(&json.replace(
        &format!("\"/media/{}/", state.hub.token),
        &format!("\"{base}/"),
    ))?)
}

fn rewrite(app: &AppHandle, json: String) -> String {
    let hub = &app.state::<AppState>().hub;
    let base = hub.base();
    if base.is_empty() {
        json
    } else {
        json.replace(base, &format!("/media/{}", hub.token))
    }
}

async fn rpc(
    State(app): State<AppHandle>,
    Path(cmd): Path<String>,
    body: Option<axum::Json<Value>>,
) -> Response {
    let args = body
        .map(|b| b.0)
        .unwrap_or(Value::Object(Default::default()));
    let res = REMOTE_CALL
        .scope((), dispatch::dispatch(&app, &cmd, args))
        .await;
    match res {
        Ok(v) => {
            let text = rewrite(
                &app,
                serde_json::to_string(&v).unwrap_or_else(|_| "null".into()),
            );
            ([(header::CONTENT_TYPE, "application/json")], text).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, axum::Json(e)).into_response(),
    }
}

async fn events(
    State(app): State<AppHandle>,
    headers: HeaderMap,
) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    let remote = &app.state::<AppState>().remote;
    let rx = remote.events.subscribe();
    let stop = remote
        .running
        .lock()
        .unwrap()
        .as_ref()
        .map(|r| r.stop.subscribe());
    let sign_outs = remote.sign_outs.subscribe();
    let session = session_cookie(&headers).unwrap_or_default();
    let state = (rx, stop, sign_outs, session, app);
    let stream = futures::stream::unfold(
        state,
        |(mut rx, mut stop, mut sign_outs, session, app)| async move {
            let stop_rx = stop.as_mut()?;
            loop {
                let next = tokio::select! {
                    next = rx.recv() => next,
                    _ = stop_rx.wait_for(|stop| *stop) => return None,
                    _ = sign_outs.changed() => {
                        if !app.state::<AppState>().remote.sessions.lock().unwrap().contains(&session) {
                            return None;
                        }
                        continue;
                    }
                };
                match next {
                    Ok((name, payload)) => {
                        let data = format!(
                            "{{\"event\":{},\"payload\":{}}}",
                            serde_json::to_string(&name).unwrap_or_default(),
                            rewrite(&app, payload)
                        );
                        return Some((
                            Ok(Event::default().data(data)),
                            (rx, stop, sign_outs, session, app),
                        ));
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        },
    );
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn asset(State(app): State<AppHandle>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/').to_string();
    let resolver = app.asset_resolver();
    let found = if path.is_empty() {
        None
    } else {
        resolver.get(path.clone())
    };
    let (asset, is_index) = match found {
        Some(a) => (Some(a), false),
        None if !path.contains('.') => (resolver.get("index.html".into()), true),
        None => (None, false),
    };
    let Some(asset) = asset else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let cache = if is_index || path.ends_with(".html") {
        "no-cache"
    } else {
        "public, max-age=3600"
    };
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
