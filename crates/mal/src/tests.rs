use axum::Router;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, patch, post};
use serde_json::json;
use yomimi_core::{ListStatus, MediaKind};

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

#[test]
fn builds_authorize_urls() {
    let u = authorize_url("CID", "VERIFIER", "STATE");
    assert!(u.starts_with("https://myanimelist.net/v1/oauth2/authorize?"));
    assert!(u.contains("client_id=CID"));
    assert!(u.contains("code_challenge=VERIFIER"));
    assert!(u.contains("code_challenge_method=plain"));
    assert!(u.contains("redirect_uri=yomimi%3A%2F%2Fmal"));
}

#[test]
fn reads_codes_from_redirects() {
    assert_eq!(
        code_from_redirect("yomimi://mal?code=abc&state=xyz"),
        Some(("abc".into(), Some("xyz".into())))
    );
    assert_eq!(
        code_from_redirect("  def502  "),
        Some(("def502".into(), None))
    );
    assert_eq!(code_from_redirect("yomimi://mal?error=access_denied"), None);
    assert_eq!(code_from_redirect(""), None);
}

#[test]
fn maps_statuses_both_ways() {
    assert_eq!(
        mal_status(MediaKind::Anime, ListStatus::Current),
        ("watching", false)
    );
    assert_eq!(
        mal_status(MediaKind::Manga, ListStatus::Current),
        ("reading", false)
    );
    assert_eq!(
        mal_status(MediaKind::Manga, ListStatus::Planning),
        ("plan_to_read", false)
    );
    assert_eq!(
        mal_status(MediaKind::Anime, ListStatus::Repeating),
        ("watching", true)
    );
    assert_eq!(
        mal_status(MediaKind::Anime, ListStatus::Paused),
        ("on_hold", false)
    );
    for kind in [MediaKind::Anime, MediaKind::Manga] {
        for s in ListStatus::ALL {
            let (m, r) = mal_status(kind, s);
            assert_eq!(from_mal_status(m, r), Some(s));
        }
    }
    assert_eq!(
        from_mal_status("completed", true),
        Some(ListStatus::Repeating)
    );
    assert_eq!(from_mal_status("nope", false), None);
}

#[test]
fn rounds_scores() {
    assert_eq!(mal_score(None), None);
    assert_eq!(mal_score(Some(0.0)), None);
    assert_eq!(mal_score(Some(7.5)), Some(8));
    assert_eq!(mal_score(Some(0.4)), Some(1));
    assert_eq!(mal_score(Some(12.0)), Some(10));
}

#[test]
fn parses_times() {
    assert_eq!(parse_time("1970-01-01T00:00:00+00:00"), Some(0));
    assert_eq!(parse_time("2017-11-11T19:51:22+00:00"), Some(1_510_429_882));
    assert_eq!(parse_time("2017-11-11T21:51:22+02:00"), Some(1_510_429_882));
    assert_eq!(parse_time("2017-11-11T19:51:22.123Z"), Some(1_510_429_882));
    assert_eq!(parse_time("garbage"), None);
}

#[test]
fn notices_expiring_tokens() {
    let t = Tokens {
        access: "a".into(),
        refresh: "r".into(),
        expires_at: 1000,
    };
    assert!(!t.expiring(100));
    assert!(t.expiring(800));
}

fn fake() -> Router {
    Router::new()
        .route(
            "/token",
            post(|Form(f): Form<Vec<(String, String)>>| async move {
                let get = |k: &str| f.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
                assert_eq!(get("client_id"), "CID");
                match get("grant_type").as_str() {
                    "authorization_code" if get("code") == "CODE" => {
                        assert_eq!(get("code_verifier"), "VER");
                        assert_eq!(get("redirect_uri"), REDIRECT);
                        axum::Json(json!({ "access_token": "AT", "refresh_token": "RT", "expires_in": 3600 })).into_response()
                    }
                    "refresh_token" if get("refresh_token") == "RT" => {
                        axum::Json(json!({ "access_token": "AT2", "refresh_token": "RT2", "expires_in": 60 })).into_response()
                    }
                    _ => (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "invalid_grant", "message": "bad code" }))).into_response(),
                }
            }),
        )
        .route(
            "/users/@me",
            get(|h: HeaderMap| async move {
                if !authed(&h) {
                    return StatusCode::UNAUTHORIZED.into_response();
                }
                axum::Json(json!({ "id": 1, "name": "kaito", "picture": "https://x/p.jpg" })).into_response()
            }),
        )
        .route(
            "/{kind}/{id}/my_list_status",
            patch(|h: HeaderMap, Path((kind, id)): Path<(String, i64)>, Form(f): Form<Vec<(String, String)>>| async move {
                assert!(authed(&h));
                let get = |k: &str| f.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
                if kind == "anime" {
                    assert_eq!(id, 21);
                    assert_eq!(get("status").as_deref(), Some("watching"));
                    assert_eq!(get("num_watched_episodes").as_deref(), Some("12"));
                    assert_eq!(get("is_rewatching").as_deref(), Some("true"));
                    assert_eq!(get("score").as_deref(), Some("9"));
                } else {
                    assert_eq!(id, 2);
                    assert_eq!(get("status").as_deref(), Some("plan_to_read"));
                    assert_eq!(get("num_chapters_read").as_deref(), Some("0"));
                    assert_eq!(get("score"), None);
                }
                axum::Json(json!({ "status": "ok" }))
            }),
        )
        .route(
            "/users/@me/{list}",
            get(|h: HeaderMap, Path(list): Path<String>, Query(q): Query<Vec<(String, String)>>| async move {
                assert!(authed(&h));
                assert!(q.iter().any(|(k, v)| k == "fields" && v == "list_status"));
                if list == "animelist" {
                    let page = q.iter().find(|(k, _)| k == "offset").map(|(_, v)| v.clone());
                    if page.is_none() {
                        return axum::Json(json!({
                            "data": [{ "node": { "id": 21 }, "list_status": { "status": "watching", "score": 8, "num_episodes_watched": 5, "is_rewatching": false, "updated_at": "2017-11-11T19:51:22+00:00" } }],
                            "paging": { "next": format!("http://{}/users/@me/animelist?fields=list_status&offset=1000", h.get("host").and_then(|v| v.to_str().ok()).unwrap_or_default()) }
                        }));
                    }
                    return axum::Json(json!({
                        "data": [
                            { "node": { "id": 30 }, "list_status": { "status": "completed", "score": 0, "num_episodes_watched": 24, "is_rewatching": true } },
                            { "node": { "id": 31 }, "list_status": { "status": "weird" } }
                        ],
                        "paging": {}
                    }));
                }
                axum::Json(json!({
                    "data": [{ "node": { "id": 2 }, "list_status": { "status": "on_hold", "score": 6, "num_chapters_read": 40, "is_rereading": false } }],
                    "paging": {}
                }))
            }),
        )
}

#[test]
fn only_removes_scores_yomimi_sent() {
    assert_eq!(score_to_send(Some(8.6), None), Some(9));
    assert_eq!(score_to_send(None, Some(8.0)), Some(0));
    assert_eq!(score_to_send(None, None), None);
}

#[tokio::test]
async fn logs_in_and_refreshes() {
    let base = serve(fake()).await;
    let mal = Mal::with_endpoints(reqwest::Client::new(), &base, &base);
    let t = mal.exchange("CID", "CODE", "VER").await.unwrap();
    assert_eq!((t.access.as_str(), t.refresh.as_str()), ("AT", "RT"));
    assert!(t.expires_at > now() + 3000);
    let t2 = mal.refresh("CID", "RT").await.unwrap();
    assert_eq!(t2.access, "AT2");
    let err = mal
        .exchange("CID", "WRONG", "VER")
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("bad code"), "{err}");
    let me = mal.me("AT").await.unwrap();
    assert_eq!(me.name, "kaito");
    let err = mal.me("NOPE").await.unwrap_err().to_string();
    assert!(err.contains("Log in to MyAnimeList again"), "{err}");
}

#[tokio::test]
async fn updates_list_entries() {
    let base = serve(fake()).await;
    let mal = Mal::with_endpoints(reqwest::Client::new(), &base, &base);
    mal.update(
        "AT",
        MediaKind::Anime,
        21,
        ListStatus::Repeating,
        12.7,
        score_to_send(Some(8.6), None),
    )
    .await
    .unwrap();
    mal.update("AT", MediaKind::Manga, 2, ListStatus::Planning, 0.0, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn reads_lists_across_pages() {
    let base = serve(fake()).await;
    let mal = Mal::with_endpoints(reqwest::Client::new(), &base, &base);
    let anime = mal.list("AT", MediaKind::Anime).await.unwrap();
    assert_eq!(
        anime,
        vec![
            MalEntry {
                mal_id: 21,
                status: ListStatus::Current,
                progress: 5.0,
                score: Some(8.0),
                updated_at: 1_510_429_882
            },
            MalEntry {
                mal_id: 30,
                status: ListStatus::Repeating,
                progress: 24.0,
                score: None,
                updated_at: 0
            },
        ]
    );
    let manga = mal.list("AT", MediaKind::Manga).await.unwrap();
    assert_eq!(
        manga,
        vec![MalEntry {
            mal_id: 2,
            status: ListStatus::Paused,
            progress: 40.0,
            score: Some(6.0),
            updated_at: 0
        }]
    );
}
