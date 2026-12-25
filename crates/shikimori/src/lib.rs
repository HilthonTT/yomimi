//! Shikimori client: OAuth login and list updates. Shikimori uses MyAnimeList's ids.
//! The API is described at <https://shikimori.io/api/doc> and the login at <https://shikimori.io/oauth>.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::time::Instant;
use yomimi_core::{ListStatus, MediaKind};

#[cfg(test)]
mod tests;

pub const BASE: &str = "https://shikimori.io";
pub const REDIRECT: &str = "yomimi://shikimori";
/// The site allows 90 requests per minute.
const GAP: Duration = Duration::from_millis(700);
const EXPIRED: &str =
    "Your Shikimori login has expired. Log in to Shikimori again in Settings → Account.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: i64,
}

impl Tokens {
    pub fn expiring(&self) -> bool {
        now() + 300 >= self.expires_at
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShikimoriUser {
    pub id: i64,
    pub name: String,
    pub avatar: Option<String>,
}

/// The app registered on Shikimori. Only confidential apps have a secret.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct App {
    pub id: String,
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub kind: MediaKind,
    pub mal_id: i64,
    pub status: ListStatus,
    pub progress: f64,
    /// None leaves the score on Shikimori alone, zero removes it.
    pub score: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Sent,
    /// Shikimori doesn't have the title.
    Missing,
    Refused(String),
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn authorize_url(client_id: &str, verifier: &str, state: &str) -> String {
    let mut u = url::Url::parse(&format!("{BASE}/oauth/authorize")).expect("static url");
    u.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", REDIRECT)
        .append_pair("scope", "user_rates")
        .append_pair("state", state)
        .append_pair("code_challenge", &challenge(verifier))
        .append_pair("code_challenge_method", "S256");
    u.into()
}

pub fn status_name(status: ListStatus) -> &'static str {
    match status {
        ListStatus::Current => "watching",
        ListStatus::Repeating => "rewatching",
        ListStatus::Planning => "planned",
        ListStatus::Completed => "completed",
        ListStatus::Paused => "on_hold",
        ListStatus::Dropped => "dropped",
    }
}

/// The score to send, given the one sent last time. A score is only removed if yomimi set it.
pub fn score_to_send(score: Option<f64>, sent: Option<f64>) -> Option<i64> {
    let whole = |s: Option<f64>| {
        s.filter(|s| s.is_finite() && *s > 0.0)
            .map(|s| s.round().clamp(1.0, 10.0) as i64)
    };
    whole(score).or_else(|| whole(sent).map(|_| 0))
}

pub struct Shikimori {
    http: reqwest::Client,
    base: String,
    gap: Duration,
    last: tokio::sync::Mutex<Option<Instant>>,
}

impl Shikimori {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base(http, BASE, GAP)
    }

    pub fn with_base(http: reqwest::Client, base: impl Into<String>, gap: Duration) -> Self {
        Self {
            http,
            base: base.into(),
            gap,
            last: Default::default(),
        }
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> anyhow::Result<(u16, Value)> {
        {
            let mut last = self.last.lock().await;
            if let Some(at) = *last {
                tokio::time::sleep_until(at + self.gap).await;
            }
            *last = Some(Instant::now());
        }
        let res = req
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .context("Couldn't reach Shikimori. Check your connection and try again.")?;
        let status = res.status().as_u16();
        let v = res.json().await.unwrap_or(Value::Null);
        match status {
            429 => bail!("Shikimori is limiting requests right now. yomimi will try again later."),
            500.. => bail!(
                "Shikimori is having problems right now (HTTP {status}). yomimi will try again later."
            ),
            _ => Ok((status, v)),
        }
    }

    async fn token(&self, app: &App, mut form: Vec<(&str, &str)>) -> anyhow::Result<Tokens> {
        let renewing = form.contains(&("grant_type", "refresh_token"));
        form.push(("client_id", &app.id));
        if let Some(secret) = &app.secret {
            form.push(("client_secret", secret));
        }
        let (status, v) = self
            .send(
                self.http
                    .post(format!("{}/oauth/token", self.base))
                    .form(&form),
            )
            .await?;
        if !(200..300).contains(&status) {
            match v["error"].as_str().unwrap_or_default() {
                "invalid_grant" if renewing => bail!(EXPIRED),
                "invalid_client" => bail!(
                    "Shikimori didn't accept your app. Check its client ID and client secret in Settings → Account."
                ),
                e => bail!(
                    "Shikimori login failed (HTTP {status}): {}",
                    v["error_description"].as_str().unwrap_or(if e.is_empty() {
                        "no reason given"
                    } else {
                        e
                    })
                ),
            }
        }
        Ok(Tokens {
            access: v["access_token"]
                .as_str()
                .context("Shikimori sent no access token")?
                .into(),
            refresh: v["refresh_token"].as_str().unwrap_or_default().into(),
            expires_at: now() + v["expires_in"].as_i64().unwrap_or(3600),
        })
    }

    pub async fn exchange(&self, app: &App, code: &str, verifier: &str) -> anyhow::Result<Tokens> {
        self.token(
            app,
            vec![
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", REDIRECT),
                ("code_verifier", verifier),
            ],
        )
        .await
    }

    /// Each refresh token works once, so the new pair has to be saved.
    pub async fn refresh(&self, app: &App, refresh: &str) -> anyhow::Result<Tokens> {
        self.token(
            app,
            vec![("grant_type", "refresh_token"), ("refresh_token", refresh)],
        )
        .await
    }

    pub async fn me(&self, access: &str) -> anyhow::Result<ShikimoriUser> {
        let (status, v) = self
            .send(
                self.http
                    .get(format!("{}/api/users/whoami", self.base))
                    .bearer_auth(access),
            )
            .await?;
        // The site answers null, not an error, without a valid login.
        let Some(id) = v["id"].as_i64() else {
            bail!("Shikimori didn't return your account (HTTP {status}).");
        };
        let picture = v["image"]["x148"].as_str().or(v["avatar"].as_str());
        Ok(ShikimoriUser {
            id,
            name: v["nickname"].as_str().unwrap_or_default().to_string(),
            avatar: picture
                .filter(|u| u.starts_with("https://"))
                .map(String::from),
        })
    }

    /// Sets a title's place on the person's list, adding it when it isn't there.
    /// An error means the next titles would fail too.
    pub async fn update(&self, access: &str, user: i64, c: &Change) -> anyhow::Result<Outcome> {
        let anime = c.kind == MediaKind::Anime;
        let progress = c.progress.max(0.0).floor() as i64;
        let mut rate = json!({
            "user_id": user,
            "target_id": c.mal_id,
            "target_type": if anime { "Anime" } else { "Manga" },
            "status": status_name(c.status),
        });
        rate[if anime { "episodes" } else { "chapters" }] = progress.into();
        if let Some(score) = c.score {
            rate["score"] = score.into();
        }
        let req = self
            .http
            .post(format!("{}/api/v2/user_rates", self.base))
            .bearer_auth(access);
        let (status, v) = self.send(req.json(&json!({ "user_rate": rate }))).await?;
        match status {
            200..=299 => return Ok(Outcome::Sent),
            401 => bail!(EXPIRED),
            403 => bail!(
                "Shikimori didn't let yomimi change your list. Log out, then log in again and allow it."
            ),
            _ => {}
        }
        let path = if anime { "animes" } else { "mangas" };
        let (found, _) = self
            .send(
                self.http
                    .get(format!("{}/api/{path}/{}", self.base, c.mal_id)),
            )
            .await?;
        if found == 404 {
            return Ok(Outcome::Missing);
        }
        let reason = v["message"]
            .as_str()
            .or(v["errors"][0].as_str())
            .or(v["error"].as_str())
            .unwrap_or("no reason given");
        Ok(Outcome::Refused(format!(
            "Shikimori refused a change (HTTP {status}): {reason}"
        )))
    }
}
