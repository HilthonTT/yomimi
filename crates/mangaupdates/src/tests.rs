use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Json, Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};

use crate::*;

type Log = Arc<Mutex<Vec<(String, Value)>>>;

fn authed(h: &HeaderMap) -> bool {
    h.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer T")
}

/// Series 1 is on the reading list, 2 on a custom reading list, 3 on none, and 9 is refused.
async fn client() -> (MangaUpdates, Log) {
    let log = Log::default();
    let lists = |h: HeaderMap| async move {
        if !authed(&h) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "status": "exception" })),
            );
        }
        (
            StatusCode::OK,
            Json(json!([
                { "list_id": 101, "type": "read", "custom": true },
                { "list_id": 0, "type": "read" }, { "list_id": 1, "type": "wish" }, { "list_id": 2, "type": "complete" },
                { "list_id": 3, "type": "unfinished" }, { "list_id": 4, "type": "hold" }
            ])),
        )
    };
    let placed = |Path(id): Path<i64>| async move {
        match id {
            1 => Json(json!({ "series": { "id": 1 }, "list_id": 0, "list_type": "read" }))
                .into_response(),
            2 => Json(json!({ "series": { "id": 2 }, "list_id": 101, "list_type": "read" }))
                .into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    };
    async fn change(State(log): State<Log>, req: Request) -> Response {
        let path = req.uri().path().to_string();
        let body = axum::body::to_bytes(req.into_body(), 1 << 20)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        let bad = v.as_array().unwrap().iter().any(|i| i["series"]["id"] == 9);
        log.lock().unwrap().push((path, v));
        if bad {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "reason": "no such series" })),
            )
                .into_response()
        } else {
            Json(json!({})).into_response()
        }
    }
    let app = Router::new()
        .route(
            "/account/login",
            put(|Json(v): Json<Value>| async move {
                if v["password"] == "ok" {
                    (
                        StatusCode::OK,
                        Json(json!({ "context": { "session_token": "T", "uid": 5 } })),
                    )
                } else {
                    (StatusCode::UNAUTHORIZED, Json(Value::Null))
                }
            }),
        )
        .route(
            "/account/profile",
            get(|| async { Json(json!({ "username": "ann", "avatar": { "url": "" } })) }),
        )
        .route("/lists", get(lists))
        .route("/lists/series/{id}", get(placed))
        .route("/lists/series", post(change))
        .route("/lists/series/update", post(change))
        .route(
            "/series/{id}/rating",
            put(
                |State(log): State<Log>, Path(id): Path<i64>, Json(v): Json<Value>| async move {
                    log.lock().unwrap().push((format!("rate {id}"), v));
                },
            )
            .delete(|State(log): State<Log>, Path(id): Path<i64>| async move {
                log.lock()
                    .unwrap()
                    .push((format!("unrate {id}"), Value::Null));
                StatusCode::NOT_FOUND
            }),
        )
        .with_state(log.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (
        MangaUpdates::with_base(reqwest::Client::new(), base, Duration::ZERO, Duration::ZERO),
        log,
    )
}

fn change(series: i64, status: ListStatus, score: Option<f64>, sent_score: Option<f64>) -> Change {
    Change {
        series,
        status,
        chapter: 5,
        score,
        sent_score,
    }
}

#[tokio::test]
async fn logs_in() {
    let (mu, _) = client().await;
    assert_eq!(mu.login(" ann ", "ok").await.unwrap(), "T");
    assert!(
        mu.login("ann", "no")
            .await
            .unwrap_err()
            .to_string()
            .contains("didn't accept")
    );
    assert_eq!(
        mu.me("T").await.unwrap(),
        MuUser {
            name: "ann".into(),
            avatar: None
        }
    );
}

#[tokio::test]
async fn adds_moves_and_rates() {
    let (mu, log) = client().await;
    let changes = [
        change(1, ListStatus::Completed, Some(8.55), None),
        change(2, ListStatus::Current, Some(7.0), Some(7.0)),
        change(3, ListStatus::Planning, None, Some(6.0)),
    ];
    assert!(
        mu.push("T", &changes)
            .await
            .unwrap()
            .iter()
            .all(|r| r.is_ok())
    );
    let log = log.lock().unwrap().clone();
    assert_eq!(
        log[0],
        (
            "/lists/series".into(),
            json!([{ "series": { "id": 3 }, "list_id": 1 }])
        )
    );
    let sent: Vec<(i64, i64, i64)> = log[1]
        .1
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["series"]["id"].as_i64().unwrap(),
                i["list_id"].as_i64().unwrap(),
                i["status"]["chapter"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [(1, 2, 5), (2, 101, 5), (3, 1, 5)],
        "custom lists of the right type are kept"
    );
    let ratings: Vec<&str> = log[2..].iter().map(|l| l.0.as_str()).collect();
    assert_eq!(
        ratings,
        ["rate 1", "unrate 3"],
        "unchanged scores aren't sent"
    );
    let sent = log[2].1["rating"].as_f64().unwrap();
    assert!((8.5..=8.6).contains(&sent), "{sent}");
}

#[tokio::test]
async fn one_refused_series_doesnt_hold_up_the_rest() {
    let (mu, log) = client().await;
    let changes = [1, 9, 2].map(|s| change(s, ListStatus::Current, None, None));
    let out = mu.push("T", &changes).await.unwrap();
    assert_eq!(
        out.iter().map(|r| r.is_ok()).collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(
        out[1]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("no such series")
    );
    let last: Vec<i64> = log
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.0.ends_with("update"))
        .flat_map(|l| l.1.as_array().unwrap().clone())
        .map(|i| i["series"]["id"].as_i64().unwrap())
        .collect();
    assert_eq!(last, [1, 2]);
}

#[tokio::test]
async fn an_expired_login_is_noticed_before_sending() {
    let (mu, log) = client().await;
    let e = mu
        .push("old", &[change(1, ListStatus::Current, None, None)])
        .await
        .unwrap_err();
    assert!(e.to_string().contains("expired"));
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn reads_links() {
    assert_eq!(
        parse_link("https://www.mangaupdates.com/series/ugf5dzu/sousou-no-frieren"),
        Some(66296374554)
    );
    assert_eq!(
        parse_link(" https://mangaupdates.com/series/ugf5dzu "),
        Some(66296374554)
    );
    for bad in [
        "https://example.com/series/ugf5dzu",
        "https://www.mangaupdates.com/series/",
        "https://www.mangaupdates.com/author/ugf5dzu",
        "ugf5dzu",
    ] {
        assert_eq!(parse_link(bad), None, "{bad}");
    }
}

#[test]
fn picks_only_clear_matches() {
    let r = |id: i64, title: &str, hit: &str, kind: &str, year: &str| json!({ "record": { "series_id": id, "title": title, "type": kind, "year": year }, "hit_title": hit });
    let want = |names: &[&str], novel: bool, year: Option<i64>| Wanted {
        names: names.iter().map(|n| n.to_string()).collect(),
        novel,
        year,
    };
    let frieren = json!([
        r(
            1,
            "Sousou no Frieren dj - Bad Night",
            "x",
            "Doujinshi",
            "2024"
        ),
        r(
            2,
            "Sousou no Frieren",
            "Frieren: Beyond Journey&#039;s End",
            "Manga",
            "2020"
        ),
        r(3, "Sousou no Frieren", "", "Doujinshi", "2020"),
        r(4, "Sousou no Frieren (Novel)", "", "Novel", "2024")
    ]);
    assert_eq!(
        pick(
            &frieren,
            &want(&["Frieren: Beyond Journey's End"], false, Some(2020))
        ),
        Some(2)
    );
    assert_eq!(
        pick(&frieren, &want(&["Sousou no Frieren"], true, None)),
        Some(4)
    );
    assert_eq!(
        pick(&frieren, &want(&["Frieren"], false, None)),
        None,
        "a similar name isn't enough"
    );

    let twins = json!([
        r(1, "Monster (A)", "", "Manga", "1994"),
        r(2, "Monster (B)", "", "Manga", "1996"),
        r(3, "Monster", "", "Manhwa", "2019")
    ]);
    assert_eq!(
        pick(&twins, &want(&["MONSTER"], false, Some(1994))),
        Some(1)
    );
    assert_eq!(pick(&twins, &want(&["MONSTER"], false, Some(1995))), None);
    assert_eq!(pick(&twins, &want(&["MONSTER"], false, None)), None);
}
