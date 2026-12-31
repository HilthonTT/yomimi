use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, patch, post};
use serde_json::{Value, json};
use yomimi_core::{LibraryEntry, ListStatus, MediaKind, MediaSummary, Title};

use crate::*;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn authed(h: &HeaderMap) -> bool {
    h.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer AT")
}

fn entry(kind: MediaKind, status: ListStatus, progress: f64, score: Option<f64>) -> LibraryEntry {
    LibraryEntry {
        media: MediaSummary {
            id: 154587,
            kind,
            title: Title::default(),
            cover: None,
            banner: None,
            color: None,
            episodes: None,
            chapters: None,
            status: None,
            format: None,
            score: None,
            year: None,
        },
        status,
        progress,
        position: None,
        position_unit: None,
        score,
        synced: true,
        updated_at: 0,
    }
}

#[test]
fn maps_status_and_rating() {
    assert_eq!(status_str(ListStatus::Repeating), "current");
    assert_eq!(status_str(ListStatus::Paused), "on_hold");
    assert_eq!(status_str(ListStatus::Planning), "planned");
    assert_eq!(rating_twenty(Some(8.5)), Some(17));
    assert_eq!(rating_twenty(Some(0.3)), Some(2));
    assert_eq!(rating_twenty(Some(0.0)), None);
    assert_eq!(rating_twenty(None), None);
}

#[tokio::test]
async fn logs_in_and_reads_the_account() {
    let app = Router::new()
        .route(
            "/oauth/token",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                let get = |k: &str| f.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
                assert!(!get("client_id").is_empty() && !get("client_secret").is_empty());
                match (get("grant_type").as_str(), get("password").as_str()) {
                    ("password", "right") => axum::Json(json!({ "access_token": "AT", "refresh_token": "RT", "expires_in": 2_592_000, "created_at": 1_700_000_000 })).into_response(),
                    ("refresh_token", _) => axum::Json(json!({ "access_token": "AT2", "refresh_token": "RT2", "expires_in": 100, "created_at": 1_700_000_000 })).into_response(),
                    _ => (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "invalid_grant" }))).into_response(),
                }
            }),
        )
        .route(
            "/edge/users",
            get(|h: HeaderMap, Query(q): Query<Vec<(String, String)>>| async move {
                if !authed(&h) {
                    return StatusCode::UNAUTHORIZED.into_response();
                }
                assert!(q.contains(&("filter[self]".into(), "true".into())));
                axum::Json(json!({ "data": [{ "id": "42", "type": "users", "attributes": { "name": "Amy", "avatar": { "small": "https://a/s.png" } } }] })).into_response()
            }),
        );
    let k = Kitsu::with_base(reqwest::Client::new(), serve(app).await);
    let t = k.login(" amy@example.com ", "right").await.unwrap();
    assert_eq!(
        t,
        Tokens {
            access: "AT".into(),
            refresh: "RT".into(),
            expires_at: 1_702_592_000
        }
    );
    assert!(
        k.login("amy@example.com", "wrong")
            .await
            .unwrap_err()
            .to_string()
            .contains("didn't accept")
    );
    assert_eq!(k.refresh("RT").await.unwrap().access, "AT2");
    let me = k.me("AT").await.unwrap();
    assert_eq!((me.id.as_str(), me.name.as_str()), ("42", "Amy"));
    assert!(
        k.me("bad")
            .await
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
}

#[tokio::test]
async fn finds_ids_and_creates_or_updates_entries() {
    let writes: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let (w1, w2) = (writes.clone(), writes.clone());
    let app = Router::new()
        .route(
            "/edge/mappings",
            get(|Query(q): Query<Vec<(String, String)>>| async move {
                let site = q
                    .iter()
                    .find(|(k, _)| k == "filter[externalSite]")
                    .unwrap()
                    .1
                    .clone();
                let included = match site.as_str() {
                    "anilist/anime" => json!([{ "id": "46474", "type": "anime" }]),
                    "myanimelist/manga" => json!([{ "id": "38", "type": "manga" }]),
                    _ => json!([]),
                };
                axum::Json(json!({ "data": [], "included": included }))
            }),
        )
        .route(
            "/edge/library-entries",
            get(
                |h: HeaderMap, Query(q): Query<Vec<(String, String)>>| async move {
                    assert!(authed(&h));
                    assert!(q.contains(&("filter[userId]".into(), "42".into())));
                    let existing = q.contains(&("filter[mangaId]".into(), "38".into()));
                    axum::Json(if existing {
                        json!({ "data": [{ "id": "900", "type": "libraryEntries" }] })
                    } else {
                        json!({ "data": [] })
                    })
                },
            )
            .post(move |h: HeaderMap, body: String| async move {
                assert!(authed(&h));
                assert_eq!(h.get("content-type").unwrap(), "application/vnd.api+json");
                w1.lock()
                    .unwrap()
                    .push(("POST".into(), serde_json::from_str(&body).unwrap()));
                (
                    StatusCode::CREATED,
                    axum::Json(json!({ "data": { "id": "901" } })),
                )
            }),
        )
        .route(
            "/edge/library-entries/{id}",
            patch(move |Path(id): Path<String>, body: String| async move {
                w2.lock()
                    .unwrap()
                    .push((format!("PATCH {id}"), serde_json::from_str(&body).unwrap()));
                axum::Json(json!({ "data": { "id": id } }))
            }),
        );
    let k = Kitsu::with_base(reqwest::Client::new(), serve(app).await);
    assert_eq!(
        k.kitsu_id(MediaKind::Anime, 154587, Some(52991))
            .await
            .unwrap()
            .as_deref(),
        Some("46474")
    );
    assert_eq!(
        k.kitsu_id(MediaKind::Manga, 30013, Some(13))
            .await
            .unwrap()
            .as_deref(),
        Some("38")
    );
    assert_eq!(k.kitsu_id(MediaKind::Manga, 1, None).await.unwrap(), None);

    k.update(
        "AT",
        "42",
        "46474",
        &entry(MediaKind::Anime, ListStatus::Repeating, 3.7, Some(9.0)),
        None,
    )
    .await
    .unwrap();
    k.update(
        "AT",
        "42",
        "38",
        &entry(MediaKind::Manga, ListStatus::Paused, 120.0, None),
        Some(8.0),
    )
    .await
    .unwrap();
    k.update(
        "AT",
        "42",
        "38",
        &entry(MediaKind::Manga, ListStatus::Paused, 121.0, None),
        None,
    )
    .await
    .unwrap();
    let w = writes.lock().unwrap();
    assert_eq!(w[0].0, "POST");
    let created = &w[0].1["data"];
    assert_eq!(
        created["attributes"],
        json!({ "status": "current", "progress": 3, "ratingTwenty": 18, "reconsuming": true })
    );
    assert_eq!(
        created["relationships"]["anime"]["data"],
        json!({ "type": "anime", "id": "46474" })
    );
    assert_eq!(created["relationships"]["user"]["data"]["id"], "42");
    assert_eq!(w[1].0, "PATCH 900");
    assert_eq!(w[1].1["data"]["attributes"]["status"], "on_hold");
    assert_eq!(w[1].1["data"]["attributes"]["ratingTwenty"], Value::Null);
    // The score was cleared in yomimi above. This one was only ever set on Kitsu.
    let kept = w[2].1["data"]["attributes"].as_object().unwrap();
    assert!(!kept.contains_key("ratingTwenty"));
}
