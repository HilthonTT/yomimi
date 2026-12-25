use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use yomimi_core::TorrentClient;

use crate::{Client, magnet_hash};

const MAGNET: &str = "magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567&dn=Show+-+05";

type Log = Arc<Mutex<Vec<String>>>;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn authed(h: &HeaderMap) -> bool {
    h.get("cookie")
        .and_then(|c| c.to_str().ok())
        .is_some_and(|c| c.contains("SID=good"))
}

fn qbit(log: Log) -> Router {
    Router::new()
        .route(
            "/api/v2/auth/login",
            post(|State(log): State<Log>, Form(f): Form<Vec<(String, String)>>| async move {
                log.lock().unwrap().push("login".into());
                let ok = f.iter().any(|(k, v)| k == "password" && v == "secret");
                if ok { ([("set-cookie", "SID=good; path=/")], "Ok.").into_response() } else { "Fails.".into_response() }
            }),
        )
        .route(
            "/api/v2/app/version",
            get(|h: HeaderMap| async move { if authed(&h) { "v5.0.1".into_response() } else { StatusCode::FORBIDDEN.into_response() } }),
        )
        .route("/api/v2/torrents/createCategory", post(|| async { StatusCode::CONFLICT }))
        .route(
            "/api/v2/torrents/add",
            post(|State(log): State<Log>, h: HeaderMap, body: String| async move {
                if !authed(&h) {
                    return StatusCode::FORBIDDEN.into_response();
                }
                let ok = body.contains(MAGNET) && body.contains("yomimi") && body.contains("/media/anime");
                log.lock().unwrap().push(format!("add:{ok}"));
                "Ok.".into_response()
            }),
        )
        .route(
            "/api/v2/torrents/info",
            get(|h: HeaderMap| async move {
                if !authed(&h) {
                    return StatusCode::FORBIDDEN.into_response();
                }
                axum::Json(json!([
                    { "hash": "aa", "name": "Show - 05", "progress": 0.5, "state": "stalledDL", "dlspeed": 1000, "upspeed": 0, "size": 100, "eta": 60, "save_path": "/media/anime", "content_path": "/media/anime/Show - 05.mkv" },
                    { "hash": "bb", "name": "Show - 04", "progress": 1.0, "state": "stoppedUP", "dlspeed": 0, "upspeed": 0, "size": 100, "eta": 8640000, "save_path": "/media/anime" }
                ]))
                .into_response()
            }),
        )
        .route("/api/v2/torrents/stop", post(|| async { StatusCode::NOT_FOUND }))
        .route(
            "/api/v2/torrents/pause",
            post(|State(log): State<Log>, Form(f): Form<Vec<(String, String)>>| async move {
                log.lock().unwrap().push(format!("pause:{}", f[0].1));
                "Ok."
            }),
        )
        .with_state(log)
}

#[tokio::test]
async fn qbittorrent_flow() {
    let log: Log = Default::default();
    let url = serve(qbit(log.clone())).await;
    let cfg = TorrentClient {
        kind: "qbittorrent".into(),
        url,
        username: "admin".into(),
        password: "secret".into(),
        ..Default::default()
    };
    let c = Client::new(&cfg).unwrap();
    assert_eq!(c.version().await.unwrap(), "qBittorrent v5.0.1");
    let hash = c.add(MAGNET, "yomimi", "/media/anime").await.unwrap();
    assert_eq!(
        hash.as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    let list = c.list("yomimi").await.unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        (
            list[0].state.as_str(),
            list[0].eta,
            list[0].save_path.as_str()
        ),
        ("downloading", Some(60), "/media/anime/Show - 05.mkv")
    );
    assert_eq!(
        (list[1].state.as_str(), list[1].eta, list[1].finished()),
        ("completed", None, true)
    );
    c.pause("aa").await.unwrap();
    let log = log.lock().unwrap().clone();
    assert_eq!(log, vec!["login", "add:true", "pause:aa"]);
}

#[tokio::test]
async fn qbittorrent_bad_password() {
    let url = serve(qbit(Default::default())).await;
    let cfg = TorrentClient {
        kind: "qbittorrent".into(),
        url,
        username: "admin".into(),
        password: "nope".into(),
        ..Default::default()
    };
    let err = Client::new(&cfg).unwrap().version().await.unwrap_err();
    assert!(err.to_string().contains("rejected"), "{err}");
}

async fn rpc(
    State(log): State<Log>,
    h: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> Response {
    if h.get("x-transmission-session-id")
        .and_then(|v| v.to_str().ok())
        != Some("s1")
    {
        return (StatusCode::CONFLICT, [("X-Transmission-Session-Id", "s1")]).into_response();
    }
    let method = body["method"].as_str().unwrap_or("").to_string();
    log.lock().unwrap().push(method.clone());
    let args = match method.as_str() {
        "session-get" => json!({ "version": "4.0.6" }),
        "torrent-add" => {
            assert_eq!(body["arguments"]["labels"], json!(["yomimi"]));
            json!({ "torrent-added": { "hashString": "cafe", "name": "Show" } })
        }
        "torrent-get" => json!({ "torrents": [
            { "hashString": "cafe", "name": "Show - 05.mkv", "percentDone": 1.0, "status": 6, "rateDownload": 0, "rateUpload": 5, "sizeWhenDone": 9, "eta": -1, "downloadDir": "/data/", "labels": ["yomimi"], "error": 0, "errorString": "" },
            { "hashString": "beef", "name": "Other", "percentDone": 0.2, "status": 4, "labels": [] }
        ] }),
        "torrent-remove" => {
            assert_eq!(body["arguments"]["delete-local-data"], json!(true));
            json!({})
        }
        _ => return axum::Json(json!({ "result": "method name not recognized" })).into_response(),
    };
    axum::Json(json!({ "result": "success", "arguments": args })).into_response()
}

#[tokio::test]
async fn transmission_flow() {
    let log: Log = Default::default();
    let url = serve(
        Router::new()
            .route("/transmission/rpc", post(rpc))
            .with_state(log.clone()),
    )
    .await;
    let cfg = TorrentClient {
        kind: "transmission".into(),
        url,
        ..Default::default()
    };
    let c = Client::new(&cfg).unwrap();
    assert_eq!(c.version().await.unwrap(), "Transmission 4.0.6");
    assert_eq!(
        c.add(MAGNET, "yomimi", "").await.unwrap().as_deref(),
        Some("cafe")
    );
    let list = c.list("yomimi").await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        (
            list[0].state.as_str(),
            list[0].save_path.as_str(),
            list[0].eta
        ),
        ("seeding", "/data/Show - 05.mkv", None)
    );
    c.remove("cafe", true).await.unwrap();
    assert!(c.pause("cafe").await.is_err());
    assert_eq!(
        log.lock().unwrap().clone(),
        vec![
            "session-get",
            "torrent-add",
            "torrent-get",
            "torrent-remove",
            "torrent-stop"
        ]
    );
}

#[test]
fn magnet_hashes() {
    assert_eq!(
        magnet_hash(MAGNET).as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    let base32 = "magnet:?xt=urn:btih:AERUKZ4JVPG66AJDIVTYTK6N54ASGRLH&dn=Show";
    assert_eq!(
        magnet_hash(base32).as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    assert_eq!(magnet_hash("magnet:?xt=urn:btih:SHORT"), None);
    assert_eq!(magnet_hash("https://example.com/a.torrent"), None);
}
