use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use serde_json::{Value, json};
use yomimi_core::ListStatus;

use crate::*;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn change(
    progress: i64,
    sent_progress: i64,
    score: Option<f64>,
    sent_score: Option<f64>,
) -> Change {
    Change {
        anilist_id: 101922,
        mal_id: Some(38000),
        status: ListStatus::Current,
        progress,
        score,
        sent_progress,
        sent_watched: sent_progress,
        sent_score,
    }
}

#[test]
fn maps_status_and_rating() {
    assert_eq!(status_str(ListStatus::Repeating), "watching");
    assert_eq!(status_str(ListStatus::Planning), "plantowatch");
    assert_eq!(status_str(ListStatus::Paused), "hold");
    assert_eq!(rating(Some(8.5)), Some(9));
    assert_eq!(rating(Some(0.3)), Some(1));
    assert_eq!(rating(Some(0.0)), None);
    assert_eq!(rating(None), None);
}

#[test]
fn sends_only_new_episodes_and_changed_ratings() {
    let reqs = requests(&[change(5, 2, Some(8.0), Some(8.0))]);
    let paths: Vec<_> = reqs.iter().map(|(p, _)| *p).collect();
    assert_eq!(paths, ["/sync/add-to-list", "/sync/history"]);
    assert_eq!(
        reqs[0].1["anime"][0],
        json!({ "to": "watching", "ids": { "anilist": "101922", "mal": "38000" } })
    );
    assert_eq!(
        reqs[1].1["shows"][0]["episodes"],
        json!([{ "number": 3 }, { "number": 4 }, { "number": 5 }])
    );
}

#[test]
fn lowering_progress_and_clearing_the_score_undo_them() {
    let reqs = requests(&[change(1, 3, None, Some(7.0))]);
    let paths: Vec<_> = reqs.iter().map(|(p, _)| *p).collect();
    assert_eq!(
        paths,
        [
            "/sync/add-to-list",
            "/sync/history/remove",
            "/sync/ratings/remove"
        ]
    );
    assert_eq!(
        reqs[1].1["shows"][0]["episodes"],
        json!([{ "number": 2 }, { "number": 3 }])
    );
}

#[test]
fn the_first_change_after_logging_in_sends_every_episode() {
    let reqs = requests(&[Change {
        sent_watched: 0,
        ..change(3, 2, None, None)
    }]);
    assert_eq!(reqs[1].0, "/sync/history");
    assert_eq!(
        reqs[1].1["shows"][0]["episodes"],
        json!([{ "number": 1 }, { "number": 2 }, { "number": 3 }])
    );
}

#[test]
fn watching_again_keeps_the_watched_episodes() {
    let again = Change {
        status: ListStatus::Repeating,
        ..change(0, 12, None, None)
    };
    let paths: Vec<_> = requests(&[again]).iter().map(|(p, _)| *p).collect();
    assert_eq!(paths, ["/sync/add-to-list"]);
}

#[test]
fn batches_titles() {
    let many: Vec<Change> = (0..BATCH as i64 + 1)
        .map(|i| Change {
            anilist_id: i,
            ..change(0, 0, None, None)
        })
        .collect();
    let reqs = requests(&many);
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].1["anime"].as_array().unwrap().len(), BATCH);
}

#[tokio::test]
async fn device_login_waits_for_approval() {
    let polls = Arc::new(Mutex::new(0));
    let p = polls.clone();
    let app = Router::new()
        .route("/oauth2/device", post(|Form(f): Form<Vec<(String, String)>>| async move {
            assert!(f.contains(&("scope".into(), "media:read media:write".into())));
            axum::Json(json!({ "device_code": "DC", "user_code": "BDWP-HQPK", "verification_uri": "https://simkl.com/pin",
                "verification_uri_complete": "https://simkl.com/pin?user_code=BDWP-HQPK", "expires_in": 900, "interval": 5 }))
        }))
        .route("/oauth2/token", post(move |Form(f): Form<Vec<(String, String)>>| async move {
            assert!(f.contains(&("device_code".into(), "DC".into())));
            let mut n = p.lock().unwrap();
            *n += 1;
            if *n == 1 {
                (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "authorization_pending" }))).into_response()
            } else {
                axum::Json(json!({ "access_token": "AT", "refresh_token": "RT", "expires_in": 604800, "scope": "media:read media:write", "token_type": "Bearer" })).into_response()
            }
        }));
    let simkl = Simkl::with_base(reqwest::Client::new(), serve(app).await);
    let code = simkl.device_code("CID").await.unwrap();
    assert_eq!(code.user_code, "BDWP-HQPK");
    assert_eq!(
        simkl.poll("CID", &code.device_code).await.unwrap(),
        Poll::Pending
    );
    let Poll::Done(t) = simkl.poll("CID", &code.device_code).await.unwrap() else {
        panic!("not logged in")
    };
    assert_eq!((t.access.as_str(), t.refresh.as_str()), ("AT", "RT"));
}

#[tokio::test]
async fn read_only_logins_are_refused() {
    let app = Router::new().route("/oauth2/token", post(|| async {
        axum::Json(json!({ "access_token": "AT", "refresh_token": "RT", "expires_in": 604800, "scope": "media:read" }))
    }));
    let simkl = Simkl::with_base(reqwest::Client::new(), serve(app).await);
    let e = simkl.poll("CID", "DC").await.unwrap_err();
    assert!(e.to_string().contains("only allowed reading"), "{e}");
}

#[tokio::test]
async fn push_sends_authorized_requests_with_app_params() {
    let seen = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let record = |path: &'static str, seen: Arc<Mutex<Vec<(String, Value)>>>| {
        post(
            move |h: HeaderMap,
                  q: Query<Vec<(String, String)>>,
                  axum::Json(body): axum::Json<Value>| async move {
                assert_eq!(h.get("authorization").unwrap(), "Bearer AT");
                assert!(
                    q.0.contains(&("client_id".into(), "CID".into()))
                        && q.0.iter().any(|(k, _)| k == "app-version")
                );
                seen.lock().unwrap().push((path.to_string(), body));
                (
                    StatusCode::CREATED,
                    axum::Json(json!({ "not_found": { "anime": [{ "ids": {} }] } })),
                )
            },
        )
    };
    let app = Router::new()
        .route("/sync/add-to-list", record("list", seen.clone()))
        .route("/sync/history", record("history", seen.clone()))
        .route(
            "/users/settings",
            get(|| async {
                axum::Json(
                    json!({ "user": { "name": "hana", "avatar": "https://simkl.in/a.jpg" } }),
                )
            }),
        );
    let simkl = Simkl::with_base(reqwest::Client::new(), serve(app).await).without_gap();
    let missing = simkl
        .push("CID", "AT", &[change(1, 0, None, None)])
        .await
        .unwrap();
    assert_eq!(missing, 1);
    assert_eq!(
        seen.lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        ["list", "history"]
    );
    assert_eq!(simkl.me("CID", "AT").await.unwrap().name, "hana");
}

#[tokio::test]
async fn refresh_without_scope_keeps_the_login() {
    let app = Router::new().route(
        "/oauth2/token",
        post(|| async {
            axum::Json(
                json!({ "access_token": "AT2", "expires_in": 604800, "token_type": "Bearer" }),
            )
        }),
    );
    let simkl = Simkl::with_base(reqwest::Client::new(), serve(app).await);
    let t = simkl.refresh("CID", "RT").await.unwrap();
    assert_eq!((t.access.as_str(), t.refresh.as_str()), ("AT2", "RT"));
}
