use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, Json, Path};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};

use crate::*;

type Log = Arc<Mutex<Vec<Value>>>;

/// Title 404 isn't on Shikimori, title 5 is refused.
async fn client() -> (Shikimori, Log) {
    let log = Log::default();
    let (rates, tokens) = (log.clone(), log.clone());
    let app = Router::new()
        .route(
            "/oauth/token",
            post(|Form(f): Form<Value>| async move {
                tokens.lock().unwrap().push(f.clone());
                let error = match (f["client_id"].as_str(), f["refresh_token"].as_str()) {
                    (Some("bad"), _) => "invalid_client",
                    (_, Some("used")) => "invalid_grant",
                    _ => return (StatusCode::OK, Json(json!({ "access_token": "A", "refresh_token": "R2", "expires_in": 86400 }))),
                };
                (StatusCode::UNAUTHORIZED, Json(json!({ "error": error })))
            }),
        )
        .route(
            "/api/users/whoami",
            get(|h: HeaderMap| async move {
                let ok = h.get("authorization").is_some_and(|v| v == "Bearer A");
                Json(if ok { json!({ "id": 7, "nickname": "ann", "avatar": "/assets/missing.png", "image": {} }) } else { Value::Null })
            }),
        )
        .route(
            "/api/v2/user_rates",
            post(|h: HeaderMap, Json(v): Json<Value>| async move {
                if h.get("authorization").is_none_or(|v| v != "Bearer A") {
                    return (StatusCode::UNAUTHORIZED, Json(Value::Null));
                }
                let rate = v["user_rate"].clone();
                let bad = matches!(rate["target_id"].as_i64(), Some(404 | 5));
                rates.lock().unwrap().push(rate);
                if bad { (StatusCode::UNPROCESSABLE_ENTITY, Json(json!(["nope"]))) } else { (StatusCode::CREATED, Json(json!({ "id": 1 }))) }
            }),
        )
        .route("/api/animes/{id}", get(|Path(id): Path<i64>| async move { if id == 404 { StatusCode::NOT_FOUND } else { StatusCode::OK } }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (
        Shikimori::with_base(reqwest::Client::new(), base, Duration::ZERO),
        log,
    )
}

fn change(kind: MediaKind, mal_id: i64, status: ListStatus, score: Option<i64>) -> Change {
    Change {
        kind,
        mal_id,
        status,
        progress: 12.5,
        score,
    }
}

#[test]
fn the_login_page_gets_a_hashed_challenge() {
    // The example in RFC 7636, appendix B.
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let url = authorize_url("my id", verifier, "S");
    assert!(
        url.contains(
            "code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256"
        ),
        "{url}"
    );
    assert!(
        url.contains(
            "client_id=my+id&redirect_uri=yomimi%3A%2F%2Fshikimori&scope=user_rates&state=S"
        ),
        "{url}"
    );
    assert!(!url.contains(verifier));
}

#[tokio::test]
async fn logs_in_with_and_without_a_secret() {
    let (s, log) = client().await;
    let public = App {
        id: "x".into(),
        secret: None,
    };
    let t = s.exchange(&public, "C", "V").await.unwrap();
    assert_eq!(
        (t.access.as_str(), t.refresh.as_str(), t.expiring()),
        ("A", "R2", false)
    );
    s.exchange(
        &App {
            secret: Some("shh".into()),
            ..public.clone()
        },
        "C",
        "V",
    )
    .await
    .unwrap();
    {
        let log = log.lock().unwrap();
        assert_eq!(
            log[0],
            json!({ "grant_type": "authorization_code", "code": "C", "redirect_uri": REDIRECT, "code_verifier": "V", "client_id": "x" })
        );
        assert_eq!(log[1]["client_secret"], "shh");
    }
    assert_eq!(
        s.me("A").await.unwrap(),
        ShikimoriUser {
            id: 7,
            name: "ann".into(),
            avatar: None
        }
    );
    assert!(s.me("old").await.is_err());

    assert!(
        s.refresh(&public, "used")
            .await
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    let e = s
        .refresh(
            &App {
                id: "bad".into(),
                secret: None,
            },
            "R",
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("client ID"), "{e}");
}

#[tokio::test]
async fn sends_anime_and_manga() {
    let (s, log) = client().await;
    assert_eq!(
        s.update(
            "A",
            7,
            &change(MediaKind::Anime, 1, ListStatus::Repeating, Some(8))
        )
        .await
        .unwrap(),
        Outcome::Sent
    );
    assert_eq!(
        s.update(
            "A",
            7,
            &change(MediaKind::Manga, 2, ListStatus::Current, None)
        )
        .await
        .unwrap(),
        Outcome::Sent
    );
    let log = log.lock().unwrap();
    assert_eq!(
        log[0],
        json!({ "user_id": 7, "target_id": 1, "target_type": "Anime", "status": "rewatching", "episodes": 12, "score": 8 })
    );
    assert_eq!(
        log[1],
        json!({ "user_id": 7, "target_id": 2, "target_type": "Manga", "status": "watching", "chapters": 12 })
    );
}

#[tokio::test]
async fn tells_missing_titles_from_refused_ones() {
    let (s, _) = client().await;
    assert_eq!(
        s.update(
            "A",
            7,
            &change(MediaKind::Anime, 404, ListStatus::Current, None)
        )
        .await
        .unwrap(),
        Outcome::Missing
    );
    assert!(matches!(
        s.update(
            "A",
            7,
            &change(MediaKind::Anime, 5, ListStatus::Current, None)
        )
        .await
        .unwrap(),
        Outcome::Refused(_)
    ));
    let e = s
        .update(
            "old",
            7,
            &change(MediaKind::Anime, 1, ListStatus::Current, None),
        )
        .await
        .unwrap_err();
    assert!(e.to_string().contains("expired"));
}

#[test]
fn only_scores_yomimi_set_are_removed() {
    assert_eq!(score_to_send(Some(8.5), None), Some(9));
    assert_eq!(score_to_send(Some(0.2), None), Some(1));
    assert_eq!(score_to_send(None, Some(7.0)), Some(0));
    assert_eq!(score_to_send(None, None), None);
}
