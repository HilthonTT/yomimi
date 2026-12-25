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
    assert_eq!(
        (acc.username.as_str(), acc.premium, acc.expires.as_deref()),
        ("kaito", true, Some("2027-01-01"))
    );
    let id = d.add_magnet(MAGNET).await.unwrap();
    let t = d.info(&id).await.unwrap();
    assert!(t.ready());
    assert_eq!(
        t.files.iter().map(|f| f.link.is_some()).collect::<Vec<_>>(),
        vec![true, true]
    );
    assert_eq!(d.link(&t, "3").await.unwrap(), "https://cdn.example/BBB");
    d.delete(&id).await.unwrap();
    assert!(d.add_magnet("https://example.com/a.torrent").await.is_err());

    let bad = Debrid::with_base("realdebrid", "WRONG", Some(&base)).unwrap();
    assert!(
        bad.account()
            .await
            .unwrap_err()
            .to_string()
            .contains("rejected")
    );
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
    assert_eq!(
        (t.status.as_str(), t.progress, t.files.len()),
        ("downloading", 0.4, 1)
    );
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
    assert!(
        d.account()
            .await
            .unwrap_err()
            .to_string()
            .contains("rejected")
    );
    let id = d.add_magnet(MAGNET).await.unwrap();
    let t = d.info(&id).await.unwrap();
    assert!(t.ready());
    assert_eq!(t.files[0].name, "Show/Show - 05.mkv");
    assert_eq!(
        d.link(&t, &t.files[0].id).await.unwrap(),
        "https://dl.alldebrid/XYZ.mkv"
    );
}

#[test]
fn needs_a_key() {
    assert!(Debrid::new("torbox", " ").is_err());
    assert!(Debrid::new("nope", "k").is_err());
}

async fn rd(app: Router) -> Debrid {
    Debrid::with_base("realdebrid", "KEY", Some(&serve(app).await)).unwrap()
}

fn rd_info(body: Value) -> Router {
    Router::new().route(
        "/torrents/info/{id}",
        get(move || async move { axum::Json(body) }),
    )
}

#[tokio::test]
async fn realdebrid_selects_videos_without_samples() {
    let picked = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let (p1, p2) = (picked.clone(), picked.clone());
    let app = Router::new()
        .route(
            "/torrents/info/{id}",
            get(move || async move {
                let done = p1.lock().unwrap().is_some();
                axum::Json(if done {
                    json!({
                        "id": "RD2", "filename": "Show", "status": "downloaded", "progress": 100,
                        "files": [
                            { "id": 1, "path": "/Show - 01.mkv", "bytes": 100, "selected": 1 },
                            { "id": 2, "path": "/Show - 01 Sample.mkv", "bytes": 5, "selected": 0 },
                            { "id": 3, "path": "/readme.txt", "bytes": 1, "selected": 0 }
                        ],
                        "links": ["https://real-debrid.com/d/AAA"]
                    })
                } else {
                    json!({
                        "id": "RD2", "filename": "Show", "status": "waiting_files_selection", "progress": 0,
                        "files": [
                            { "id": 1, "path": "/Show - 01.mkv", "bytes": 100, "selected": 0 },
                            { "id": 2, "path": "/Show - 01 Sample.mkv", "bytes": 5, "selected": 0 },
                            { "id": 3, "path": "/readme.txt", "bytes": 1, "selected": 0 }
                        ],
                        "links": []
                    })
                })
            }),
        )
        .route(
            "/torrents/selectFiles/{id}",
            post(move |Form(f): Form<Vec<(String, String)>>| async move {
                *p2.lock().unwrap() = Some(f[0].1.clone());
                StatusCode::NO_CONTENT
            }),
        );
    let t = rd(app).await.info("RD2").await.unwrap();
    assert_eq!(picked.lock().unwrap().as_deref(), Some("1"));
    assert!(t.ready());
    assert_eq!(t.files.len(), 1);
    assert_eq!(
        t.files[0].link.as_deref(),
        Some("https://real-debrid.com/d/AAA")
    );
}

#[tokio::test]
async fn realdebrid_archived_torrent_is_an_error() {
    let d = rd(rd_info(json!({
        "id": "RD3", "status": "downloaded", "progress": 100,
        "files": [
            { "id": 1, "path": "/a.mkv", "bytes": 1, "selected": 1 },
            { "id": 2, "path": "/b.mkv", "bytes": 1, "selected": 1 }
        ],
        "links": ["https://real-debrid.com/d/RAR"]
    })))
    .await;
    let t = d.info("RD3").await.unwrap();
    assert!(!t.ready());
    assert!(t.error.unwrap().contains("archive"));
    assert!(t.files.iter().all(|f| f.link.is_none()));
}

#[tokio::test]
async fn realdebrid_error_status() {
    let d = rd(rd_info(
        json!({ "id": "RD4", "status": "magnet_error", "files": [], "links": [] }),
    ))
    .await;
    let t = d.info("RD4").await.unwrap();
    assert_eq!(
        (t.status.as_str(), t.error.as_deref()),
        ("error", Some("couldn't read the magnet link"))
    );
}

#[tokio::test]
async fn realdebrid_error_codes() {
    let app = Router::new()
        .route(
            "/torrents/addMagnet",
            post(|| async {
                (
                    StatusCode::FORBIDDEN,
                    axum::Json(json!({ "error": "infringing_file", "error_code": 35 })),
                )
            }),
        )
        .route(
            "/user",
            get(|| async {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    axum::Json(json!({ "error": "something_new", "error_code": 99 })),
                )
            }),
        );
    let d = rd(app).await;
    assert!(
        d.add_magnet(MAGNET)
            .await
            .unwrap_err()
            .to_string()
            .contains("blocked as infringing")
    );
    assert_eq!(
        d.account().await.unwrap_err().to_string(),
        "Real-Debrid: something_new"
    );
}

#[tokio::test]
async fn realdebrid_retries_when_rate_limited() {
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let c = calls.clone();
    let app = Router::new()
        .route(
            "/user",
            get(move || async move {
                if c.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    return (
                        StatusCode::TOO_MANY_REQUESTS,
                        [("retry-after", "0")],
                        axum::Json(json!({})),
                    )
                        .into_response();
                }
                axum::Json(json!({ "username": "kaito", "type": "free" })).into_response()
            }),
        )
        .route(
            "/torrents/info/{id}",
            get(|| async {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    [("retry-after", "0")],
                    axum::Json(json!({ "error": "too_many_requests" })),
                )
            }),
        );
    let d = rd(app).await;
    assert_eq!(d.account().await.unwrap().username, "kaito");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert!(
        d.info("RD5")
            .await
            .unwrap_err()
            .to_string()
            .contains("too many requests")
    );
}

#[tokio::test]
async fn realdebrid_lists_every_page() {
    let app = Router::new().route(
        "/torrents",
        get(|Query(q): Query<std::collections::HashMap<String, String>>| async move {
            let n = if q["page"] == "1" { 100 } else { 3 };
            axum::Json(Value::Array((0..n).map(|i| json!({ "id": format!("T{i}"), "status": "downloaded", "links": ["https://real-debrid.com/d/AAA"] })).collect()))
        }),
    );
    let list = rd(app).await.list().await.unwrap();
    assert_eq!(list.len(), 103);
    assert!(list.iter().all(|t| t.status == "ready"), "{:?}", list[0]);

    let empty = Router::new().route("/torrents", get(|| async { StatusCode::NO_CONTENT }));
    assert!(rd(empty).await.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn realdebrid_add_keeps_id_when_info_fails() {
    let app = Router::new()
        .route(
            "/torrents/addMagnet",
            post(|| async { (StatusCode::CREATED, axum::Json(json!({ "id": "RD9" }))) }),
        )
        .route(
            "/torrents/info/{id}",
            get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
        );
    assert_eq!(rd(app).await.add_magnet(MAGNET).await.unwrap(), "RD9");
}

#[tokio::test]
async fn alldebrid_expiry_is_a_date() {
    let app = Router::new().route(
        "/v4/user",
        get(|| async {
            axum::Json(json!({ "status": "success", "data": { "user": { "username": "kaito", "isPremium": true, "premiumUntil": 1_798_761_600 } } }))
        }),
    );
    let d = Debrid::with_base("alldebrid", "KEY", Some(&serve(app).await)).unwrap();
    assert_eq!(
        d.account().await.unwrap().expires.as_deref(),
        Some("2027-01-01")
    );
}

#[tokio::test]
async fn torbox_retries_when_rate_limited() {
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let c = calls.clone();
    let app = Router::new().route(
        "/user/me",
        get(move || async move {
            if c.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 3 {
                return (
                    StatusCode::TOO_MANY_REQUESTS,
                    [("retry-after", "0")],
                    axum::Json(json!({ "success": false })),
                )
                    .into_response();
            }
            axum::Json(json!({ "success": true, "data": { "email": "k@example.com", "plan": 1 } }))
                .into_response()
        }),
    );
    let d = Debrid::with_base("torbox", "KEY", Some(&serve(app).await)).unwrap();
    assert!(
        d.account()
            .await
            .unwrap_err()
            .to_string()
            .contains("too many requests")
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
    assert_eq!(d.account().await.unwrap().username, "k@example.com");
}

#[test]
fn reads_info_hashes() {
    let hex = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(crate::info_hash(MAGNET).as_deref(), Some(hex));
    assert_eq!(
        crate::info_hash("magnet:?xt=urn:btih:AERUKZ4JVPG66AJDIVTYTK6N54ASGRLH&dn=x").as_deref(),
        Some(hex)
    );
    assert_eq!(
        crate::info_hash("magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567").as_deref(),
        Some(hex)
    );
    assert_eq!(crate::info_hash("https://example.com/a.torrent"), None);
}

#[tokio::test]
async fn premiumize_flow() {
    let app = Router::new()
        .route(
            "/account/info",
            get(|h: HeaderMap| async move {
                if !ok_key(&h) {
                    return axum::Json(json!({ "status": "error", "code": "authentication_failed", "message": "bad key" })).into_response();
                }
                axum::Json(json!({ "status": "success", "customer_id": "1234567", "premium_until": 1_798_761_600, "limit_used": 0.1 })).into_response()
            }),
        )
        .route(
            "/transfer/create",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                assert_eq!(f[0], ("src".to_string(), MAGNET.to_string()));
                axum::Json(json!({ "status": "success", "id": "T1", "name": "Show" }))
            }),
        )
        .route(
            "/transfer/list",
            get(|| async {
                axum::Json(json!({ "status": "success", "transfers": [
                    { "id": "T1", "name": "Show", "status": "finished", "progress": 1.0, "message": "", "folder_id": "F1", "file_id": null },
                    { "id": "T2", "name": "Other", "status": "running", "progress": 0.25, "message": "", "folder_id": null, "file_id": null },
                    { "id": "T3", "name": "Broken", "status": "error", "progress": 0.0, "message": "Torrent is not available", "folder_id": null, "file_id": null }
                ] }))
            }),
        )
        .route(
            "/folder/list",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                let id = q.iter().find(|(k, _)| k == "id").map(|(_, v)| v.clone()).unwrap_or_default();
                axum::Json(if id == "F1" {
                    json!({ "status": "success", "content": [
                        { "id": "S", "name": "Season 1", "type": "folder" },
                        { "id": "N", "name": "notes.txt", "type": "file", "size": 10, "link": "https://dl.pm/notes" }
                    ] })
                } else {
                    json!({ "status": "success", "content": [
                        { "id": "E1", "name": "Show - 01.mkv", "type": "file", "size": 100, "link": "https://dl.pm/e1" }
                    ] })
                })
            }),
        )
        .route(
            "/cache/check",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                assert!(f.iter().all(|(k, _)| k == "items[]"));
                axum::Json(json!({ "status": "success", "response": [true, false], "filename": ["Show", null], "filesize": ["100", 0] }))
            }),
        )
        .route("/transfer/delete", post(|| async { axum::Json(json!({ "status": "success" })) }));
    let d = Debrid::with_base("premiumize", "KEY", Some(&serve(app).await)).unwrap();
    let acc = d.account().await.unwrap();
    assert_eq!(
        (acc.username.as_str(), acc.expires.as_deref()),
        ("1234567", Some("2027-01-01"))
    );
    assert_eq!(d.add_magnet(MAGNET).await.unwrap(), "T1");
    let t = d.info("T1").await.unwrap();
    assert!(t.ready());
    assert_eq!(
        t.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        vec!["Season 1/Show - 01.mkv", "notes.txt"]
    );
    assert_eq!(d.link(&t, "E1").await.unwrap(), "https://dl.pm/e1");
    let list = d.list().await.unwrap();
    assert_eq!(list[1].status, "downloading");
    assert_eq!(list[2].error.as_deref(), Some("Torrent is not available"));
    let other = "magnet:?xt=urn:btih:ffffffffffffffffffffffffffffffffffffffff".to_string();
    let hits = d.cached(&[MAGNET.to_string(), other]).await.unwrap();
    assert!(d.checks_cache() && hits.contains(MAGNET) && hits.len() == 1);
    d.delete("T1").await.unwrap();

    let bad = Debrid::with_base("premiumize", "WRONG", Some(&serve(Router::new().route("/account/info", get(|| async {
        axum::Json(json!({ "status": "error", "code": "authentication_failed", "message": "bad key" }))
    }))).await)).unwrap();
    assert!(
        bad.account()
            .await
            .unwrap_err()
            .to_string()
            .contains("rejected")
    );
}

#[tokio::test]
async fn debridlink_flow() {
    let app = Router::new()
        .route(
            "/account/infos",
            get(|h: HeaderMap| async move {
                if !ok_key(&h) {
                    return (StatusCode::UNAUTHORIZED, axum::Json(json!({ "success": false, "error": "badToken" }))).into_response();
                }
                axum::Json(json!({ "success": true, "value": { "username": "Amy", "accountType": 2, "premiumLeft": 0 } })).into_response()
            }),
        )
        .route(
            "/seedbox/add",
            post(|axum::Json(b): axum::Json<Value>| async move {
                assert_eq!(b["url"], MAGNET);
                axum::Json(json!({ "success": true, "value": { "id": "DL1", "name": "Show", "status": 1, "files": [] } }))
            }),
        )
        .route(
            "/seedbox/list",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                let torrent = |id: &str, status: i64, pct: f64| json!({
                    "id": id, "name": format!("Torrent {id}"), "status": status, "totalSize": 200, "downloadPercent": pct, "downloadSpeed": 1000,
                    "files": [
                        { "id": format!("{id}-1"), "name": "Show - 01.mkv", "size": 100, "downloadUrl": "https://dl.dl/1", "downloadPercent": pct },
                        { "id": format!("{id}-2"), "name": "Show - 02.mkv", "size": 100, "downloadUrl": "https://dl.dl/2", "downloadPercent": pct }
                    ]
                });
                if let Some((_, ids)) = q.iter().find(|(k, _)| k == "ids") {
                    return axum::Json(json!({ "success": true, "value": [torrent(ids, 100, 100.0)] }));
                }
                let page: i64 = q.iter().find(|(k, _)| k == "page").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
                axum::Json(if page == 0 {
                    json!({ "success": true, "value": [torrent("A", 4, 40.0)], "pagination": { "page": 0, "pages": 2, "next": 1, "previous": -1 } })
                } else {
                    json!({ "success": true, "value": [torrent("B", 8, 100.0)], "pagination": { "page": 1, "pages": 2, "next": -1, "previous": 0 } })
                })
            }),
        )
        .route(
            "/seedbox/{ids}/remove",
            delete(|Path(ids): Path<String>| async move { axum::Json(json!({ "success": true, "value": [ids] })) }),
        );
    let d = Debrid::with_base("debridlink", "KEY", Some(&serve(app).await)).unwrap();
    let acc = d.account().await.unwrap();
    assert_eq!(
        (acc.username.as_str(), acc.premium, acc.expires.as_deref()),
        ("Amy", true, None)
    );
    assert_eq!(d.add_magnet(MAGNET).await.unwrap(), "DL1");
    let t = d.info("DL1").await.unwrap();
    assert!(t.ready());
    assert_eq!(d.link(&t, "DL1-2").await.unwrap(), "https://dl.dl/2");
    let list = d.list().await.unwrap();
    assert_eq!(
        list.iter()
            .map(|t| (t.id.as_str(), t.status.as_str()))
            .collect::<Vec<_>>(),
        vec![("A", "downloading"), ("B", "ready")]
    );
    assert!(list[0].files.iter().all(|f| f.link.is_none()));
    assert!(!d.checks_cache());
    d.delete("DL1").await.unwrap();

    let bad = Debrid::with_base(
        "debridlink",
        "WRONG",
        Some(
            &serve(Router::new().route(
                "/account/infos",
                get(|| async {
                    (
                        StatusCode::UNAUTHORIZED,
                        axum::Json(json!({ "success": false, "error": "badToken" })),
                    )
                }),
            ))
            .await,
        ),
    )
    .unwrap();
    assert!(
        bad.account()
            .await
            .unwrap_err()
            .to_string()
            .contains("rejected")
    );
}

#[tokio::test]
async fn torbox_checks_cache_by_hash() {
    let app = Router::new().route(
        "/torrents/checkcached",
        get(|Query(q): Query<Vec<(String, String)>>| async move {
            let hashes = q
                .iter()
                .find(|(k, _)| k == "hash")
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            assert!(q.contains(&("format".into(), "list".into())));
            let cached: Vec<Value> = hashes
                .split(',')
                .filter(|h| h.starts_with("01"))
                .map(|h| json!({ "hash": h, "name": "x" }))
                .collect();
            axum::Json(json!({ "success": true, "data": cached }))
        }),
    );
    let d = Debrid::with_base("torbox", "KEY", Some(&serve(app).await)).unwrap();
    let other = "magnet:?xt=urn:btih:ffffffffffffffffffffffffffffffffffffffff".to_string();
    let hits = d
        .cached(&[MAGNET.to_string(), other, "not a magnet".into()])
        .await
        .unwrap();
    assert_eq!(
        hits.into_iter().collect::<Vec<_>>(),
        vec![MAGNET.to_string()]
    );
}
