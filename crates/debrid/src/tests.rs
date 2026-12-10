use axum::Router;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use serde_json::{Value, json};

use crate::Debrid;

const MAGNET: &str = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn ok_key(h: &HeaderMap) -> bool {
    h.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer KEY")
}

fn realdebrid() -> Router {
    Router::new()
        .route(
            "/user",
            get(|h: HeaderMap| async move {
                if !ok_key(&h) {
                    return (StatusCode::UNAUTHORIZED, axum::Json(json!({ "error": "bad_token", "error_code": 8 }))).into_response();
                }
                axum::Json(json!({ "username": "kaito", "type": "premium", "expiration": "2027-01-01T00:00:00.000Z" })).into_response()
            }),
        )
        .route(
            "/torrents/addMagnet",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                assert_eq!(f[0].1, MAGNET);
                (StatusCode::CREATED, axum::Json(json!({ "id": "RD1", "uri": "x" })))
            }),
        )
        .route(
            "/torrents/info/{id}",
            get(|Path(id): Path<String>| async move {
                assert_eq!(id, "RD1");
                axum::Json(json!({
                    "id": "RD1", "filename": "Show S01", "bytes": 300, "progress": 100, "status": "downloaded", "speed": 0,
                    "files": [
                        { "id": 1, "path": "/Show - 01.mkv", "bytes": 100, "selected": 1 },
                        { "id": 2, "path": "/readme.txt", "bytes": 1, "selected": 0 },
                        { "id": 3, "path": "/Show - 02.mkv", "bytes": 100, "selected": 1 }
                    ],
                    "links": ["https://real-debrid.com/d/AAA", "https://real-debrid.com/d/BBB"]
                }))
            }),
        )
        .route(
            "/unrestrict/link",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                axum::Json(json!({ "download": format!("https://cdn.example/{}", f[0].1.rsplit('/').next().unwrap()) }))
            }),
        )
        .route("/torrents/delete/{id}", delete(|| async { StatusCode::NO_CONTENT }))
}

#[tokio::test]
async fn realdebrid_flow() {
    let base = serve(realdebrid()).await;
    let d = Debrid::with_base("realdebrid", "KEY", Some(&base)).unwrap();
    let acc = d.account().await.unwrap();
    assert_eq!((acc.username.as_str(), acc.premium, acc.expires.as_deref()), ("kaito", true, Some("2027-01-01")));
    let id = d.add_magnet(MAGNET).await.unwrap();
    let t = d.info(&id).await.unwrap();
    assert!(t.ready());
    assert_eq!(t.files.iter().map(|f| f.link.is_some()).collect::<Vec<_>>(), vec![true, false, true]);
    assert_eq!(d.link(&t, "3").await.unwrap(), "https://cdn.example/BBB");
    d.delete(&id).await.unwrap();
    assert!(d.add_magnet("https://example.com/a.torrent").await.is_err());

    let bad = Debrid::with_base("realdebrid", "WRONG", Some(&base)).unwrap();
    assert!(bad.account().await.unwrap_err().to_string().contains("rejected"));
}

fn torbox() -> Router {
    Router::new()
        .route("/torrents/createtorrent", post(|body: String| async move {
            assert!(body.contains(MAGNET));
            axum::Json(json!({ "success": true, "data": { "torrent_id": 77, "hash": "abc" } }))
        }))
        .route(
            "/torrents/mylist",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                assert!(q.iter().any(|(k, v)| k == "id" && v == "77"));
                axum::Json(json!({ "success": true, "data": {
                    "id": 77, "name": "Show", "size": 200, "progress": 0.4, "download_speed": 5, "download_state": "downloading",
                    "download_finished": false, "download_present": false,
                    "files": [{ "id": 0, "name": "Show/Show - 05.mkv", "size": 200 }]
                } }))
            }),
        )
        .route(
            "/torrents/requestdl",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
                assert_eq!((get("token"), get("torrent_id"), get("file_id")), ("KEY".into(), "77".into(), "0".into()));
                axum::Json(json!({ "success": true, "data": "https://store.torbox/77/0" }))
            }),
        )
        .route("/torrents/controltorrent", post(|axum::Json(v): axum::Json<Value>| async move {
            assert_eq!(v, json!({ "torrent_id": 77, "operation": "delete" }));
            axum::Json(json!({ "success": true, "data": null }))
        }))
}

#[tokio::test]
async fn torbox_flow() {
    let base = serve(torbox()).await;
    let d = Debrid::with_base("torbox", "KEY", Some(&base)).unwrap();
    let id = d.add_magnet(MAGNET).await.unwrap();
    assert_eq!(id, "77");
    let t = d.info(&id).await.unwrap();
    assert_eq!((t.status.as_str(), t.progress, t.files.len()), ("downloading", 0.4, 1));
    assert_eq!(d.link(&t, "0").await.unwrap(), "https://store.torbox/77/0");
    d.delete(&id).await.unwrap();
}

fn alldebrid() -> Router {
    Router::new()
        .route(
            "/v4/user",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                assert!(q.contains(&("agent".into(), "yomimi".into())));
                axum::Json(json!({ "status": "error", "error": { "code": "AUTH_BAD_APIKEY", "message": "bad key" } }))
            }),
        )
        .route("/v4/magnet/upload", post(|| async { axum::Json(json!({ "status": "success", "data": { "magnets": [{ "id": 9, "ready": true }] } })) }))
        .route(
            "/v4.1/magnet/status",
            get(|| async {
                axum::Json(json!({ "status": "success", "data": { "magnets": {
                    "id": 9, "filename": "Show", "size": 100, "status": "Ready", "statusCode": 4, "downloaded": 100, "downloadSpeed": 0
                } } }))
            }),
        )
        .route(
            "/v4/magnet/files",
            post(|| async {
                axum::Json(json!({ "status": "success", "data": { "magnets": [{ "id": "9", "files": [
                    { "n": "Show", "e": [ { "n": "Show - 05.mkv", "s": 100, "l": "https://alldebrid.com/f/XYZ" } ] }
                ] }] } }))
            }),
        )
        .route(
            "/v4/link/unlock",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                assert!(q.contains(&("link".into(), "https://alldebrid.com/f/XYZ".into())));
                axum::Json(json!({ "status": "success", "data": { "link": "https://dl.alldebrid/XYZ.mkv" } }))
            }),
        )
}

#[tokio::test]
async fn alldebrid_flow() {
    let base = serve(alldebrid()).await;
    let d = Debrid::with_base("alldebrid", "KEY", Some(&base)).unwrap();
    assert!(d.account().await.unwrap_err().to_string().contains("rejected"));
    let id = d.add_magnet(MAGNET).await.unwrap();
    let t = d.info(&id).await.unwrap();
    assert!(t.ready());
    assert_eq!(t.files[0].name, "Show/Show - 05.mkv");
    assert_eq!(d.link(&t, &t.files[0].id).await.unwrap(), "https://dl.alldebrid/XYZ.mkv");
}

#[test]
fn needs_a_key() {
    assert!(Debrid::new("torbox", " ").is_err());
    assert!(Debrid::new("nope", "k").is_err());
}
