//! Simkl client: device login (AUTH V2) and one-way sync of anime list changes.
//!
//! Simkl allows one write a second per app and per user, so changes go out in batches:
//! one request per endpoint for up to [`BATCH`] titles, a second apart.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yomimi_core::ListStatus;

#[cfg(test)]
mod tests;

pub const API: &str = "https://api.simkl.com";
const APP_NAME: &str = "yomimi";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const SCOPE: &str = "media:read media:write";
/// Titles per write request.
pub const BATCH: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: i64,
}

impl Tokens {
    /// Access tokens last a week; renew them a day early.
    pub fn expiring(&self, now: i64) -> bool {
        now + 86_400 >= self.expires_at
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimklUser {
    pub name: String,
    pub avatar: Option<String>,
}

/// The code a person enters on Simkl's site to let yomimi in.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DeviceCode {
    /// Secret used to poll for the token. Never shown or logged.
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Poll {
    /// Not approved yet; ask again after the interval.
    Pending,
    /// Asked too often; add five seconds to the interval.
    SlowDown,
    Done(Tokens),
}

/// A change to send for one anime: its current state and what Simkl was last sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub anilist_id: i64,
    pub mal_id: Option<i64>,
    pub status: ListStatus,
    pub progress: i64,
    pub score: Option<f64>,
    /// The progress last sent, or the one at the time of logging in.
    pub sent_progress: i64,
    /// Episodes that were sent as watched.
    pub sent_watched: i64,
    pub sent_score: Option<f64>,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn status_str(s: ListStatus) -> &'static str {
    match s {
        ListStatus::Current | ListStatus::Repeating => "watching",
        ListStatus::Planning => "plantowatch",
        ListStatus::Completed => "completed",
        ListStatus::Paused => "hold",
        ListStatus::Dropped => "dropped",
    }
}

/// Simkl ratings are whole numbers from 1 to 10. No score, or zero, means no rating.
pub fn rating(score: Option<f64>) -> Option<i64> {
    score
        .filter(|s| *s > 0.0)
        .map(|s| (s.round() as i64).clamp(1, 10))
}

fn ids(c: &Change) -> Value {
    let mut ids = json!({ "anilist": c.anilist_id.to_string() });
    if let Some(mal) = c.mal_id {
        ids["mal"] = json!(mal.to_string());
    }
    ids
}

fn episodes(range: std::ops::RangeInclusive<i64>) -> Value {
    Value::Array(range.map(|n| json!({ "number": n })).collect())
}

/// The write requests for a set of changes, in the order they must be sent: the list status
/// first, so watched episodes and ratings land on an entry with the right status.
pub fn requests(changes: &[Change]) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    for chunk in changes.chunks(BATCH) {
        let list: Vec<Value> = chunk
            .iter()
            .map(|c| json!({ "to": status_str(c.status), "ids": ids(c) }))
            .collect();
        out.push(("/sync/add-to-list", json!({ "anime": list })));

        let watched: Vec<Value> = chunk
            .iter()
            .filter(|c| c.status != ListStatus::Repeating && c.progress > c.sent_watched)
            .map(|c| json!({ "ids": ids(c), "episodes": episodes(c.sent_watched.max(0) + 1..=c.progress) }))
            .collect();
        if !watched.is_empty() {
            out.push(("/sync/history", json!({ "shows": watched })));
        }
        // Watching again starts from 0, but the episodes stay watched. Lowering progress otherwise unmarks the episodes past it. Listing the episodes keeps the
        // show itself in the library, which an item without episodes would remove.
        let unwatched: Vec<Value> = chunk
            .iter()
            .filter(|c| c.status != ListStatus::Repeating && c.progress < c.sent_progress)
            .map(|c| json!({ "ids": ids(c), "episodes": episodes(c.progress.max(0) + 1..=c.sent_progress) }))
            .collect();
        if !unwatched.is_empty() {
            out.push(("/sync/history/remove", json!({ "shows": unwatched })));
        }

        let rated: Vec<Value> = chunk
            .iter()
            .filter_map(|c| {
                rating(c.score)
                    .filter(|r| rating(c.sent_score) != Some(*r))
                    .map(|r| json!({ "rating": r, "ids": ids(c) }))
            })
            .collect();
        if !rated.is_empty() {
            out.push(("/sync/ratings", json!({ "anime": rated })));
        }
        let unrated: Vec<Value> = chunk
            .iter()
            .filter(|c| rating(c.score).is_none() && rating(c.sent_score).is_some())
            .map(|c| json!({ "ids": ids(c) }))
            .collect();
        if !unrated.is_empty() {
            out.push(("/sync/ratings/remove", json!({ "anime": unrated })));
        }
    }
    out
}

pub struct Simkl {
    http: reqwest::Client,
    base: String,
    /// Pause between write requests, for Simkl's limit of one a second.
    write_gap: Duration,
}

impl Simkl {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base(http, API)
    }

    pub fn with_base(http: reqwest::Client, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_string(),
            write_gap: Duration::from_millis(1100),
        }
    }

    #[cfg(test)]
    fn without_gap(mut self) -> Self {
        self.write_gap = Duration::ZERO;
        self
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn api(&self, req: reqwest::RequestBuilder, client_id: &str) -> reqwest::RequestBuilder {
        req.query(&[
            ("client_id", client_id),
            ("app-name", APP_NAME),
            ("app-version", APP_VERSION),
        ])
        .header(
            reqwest::header::USER_AGENT,
            format!("{APP_NAME}/{APP_VERSION}"),
        )
    }

    pub async fn device_code(&self, client_id: &str) -> anyhow::Result<DeviceCode> {
        let res = self
            .api(self.http.post(self.url("/oauth2/device")), client_id)
            .form(&[("client_id", client_id), ("scope", SCOPE)])
            .send()
            .await
            .context("Couldn't reach Simkl. Check your connection and try again.")?;
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            if v["error"] == "invalid_client" || v["error"] == "unauthorized_client" {
                bail!(
                    "Simkl doesn't recognise this client ID. It must belong to an app registered for AUTH V2."
                );
            }
            bail!(
                "Simkl login failed (HTTP {}). Try again later.",
                status.as_u16()
            );
        }
        serde_json::from_value(v).context("Simkl sent a login code yomimi couldn't read")
    }

    fn tokens(v: &Value) -> anyhow::Result<Tokens> {
        // A missing scope means the one asked for was granted (RFC 6749 §5.1); refresh
        // responses in particular often leave it out.
        if let Some(scope) = v["scope"].as_str()
            && !scope.split(' ').any(|s| s == "media:write")
        {
            bail!(
                "Simkl only allowed reading your list, so yomimi can't update it. Log in again and allow changes."
            );
        }
        Ok(Tokens {
            access: v["access_token"]
                .as_str()
                .context("Simkl didn't send a login token")?
                .to_string(),
            refresh: v["refresh_token"].as_str().unwrap_or_default().to_string(),
            expires_at: now() + v["expires_in"].as_i64().unwrap_or(604_800),
        })
    }

    async fn token(
        &self,
        client_id: &str,
        form: &[(&str, &str)],
    ) -> anyhow::Result<(reqwest::StatusCode, Value)> {
        let mut form = form.to_vec();
        form.push(("client_id", client_id));
        let res = self
            .api(self.http.post(self.url("/oauth2/token")), client_id)
            .form(&form)
            .send()
            .await
            .context("Couldn't reach Simkl. Check your connection and try again.")?;
        let status = res.status();
        Ok((status, res.json().await.unwrap_or(Value::Null)))
    }

    /// Asks whether the person approved the code yet.
    pub async fn poll(&self, client_id: &str, device_code: &str) -> anyhow::Result<Poll> {
        let grant = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("device_code", device_code),
        ];
        let (status, v) = self.token(client_id, &grant).await?;
        if status.is_success() {
            return Self::tokens(&v).map(Poll::Done);
        }
        match v["error"].as_str() {
            Some("authorization_pending") => Ok(Poll::Pending),
            Some("slow_down") => Ok(Poll::SlowDown),
            Some("expired_token") => {
                bail!("The Simkl code expired before it was approved. Start the login again.")
            }
            Some("invalid_client") => bail!(
                "Simkl doesn't recognise this client ID. It must belong to an app registered for AUTH V2."
            ),
            _ => bail!(
                "Simkl login failed (HTTP {}). Try again later.",
                status.as_u16()
            ),
        }
    }

    pub async fn refresh(&self, client_id: &str, refresh: &str) -> anyhow::Result<Tokens> {
        let (status, v) = self
            .token(
                client_id,
                &[("grant_type", "refresh_token"), ("refresh_token", refresh)],
            )
            .await?;
        if !status.is_success() {
            bail!("Your Simkl login has expired. Log in to Simkl again in Settings → Account.");
        }
        let mut t = Self::tokens(&v)?;
        // Refresh tokens don't rotate: Simkl may leave the field out.
        if t.refresh.is_empty() {
            t.refresh = refresh.to_string();
        }
        Ok(t)
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> anyhow::Result<Value> {
        let res = req
            .send()
            .await
            .context("Couldn't reach Simkl. Check your connection and try again.")?;
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        match status.as_u16() {
            200..=299 => Ok(v),
            401 | 403 => {
                bail!("Your Simkl login has expired. Log in to Simkl again in Settings → Account.")
            }
            412 => bail!("Simkl doesn't recognise this client ID. Check it in Settings → Account."),
            429 => bail!("Simkl is limiting requests right now. yomimi will try again later."),
            s => {
                let detail = v["error"]
                    .as_str()
                    .or(v["message"].as_str())
                    .unwrap_or("request failed");
                bail!("Simkl answered with an error (HTTP {s}): {detail}")
            }
        }
    }

    pub async fn me(&self, client_id: &str, access: &str) -> anyhow::Result<SimklUser> {
        let v = self
            .send(
                self.api(self.http.get(self.url("/users/settings")), client_id)
                    .bearer_auth(access),
            )
            .await?;
        Ok(SimklUser {
            name: v["user"]["name"].as_str().unwrap_or_default().to_string(),
            avatar: v["user"]["avatar"]
                .as_str()
                .filter(|a| !a.is_empty())
                .map(String::from),
        })
    }

    /// Sends the changes. Returns how many titles Simkl didn't recognise.
    pub async fn push(
        &self,
        client_id: &str,
        access: &str,
        changes: &[Change],
    ) -> anyhow::Result<usize> {
        let mut not_found = 0;
        for (i, (path, body)) in requests(changes).into_iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(self.write_gap).await;
            }
            let req = self
                .api(self.http.post(self.url(path)), client_id)
                .bearer_auth(access)
                .json(&body);
            let v = self.send(req).await?;
            // Simkl answers 201 even when it can't match a title, and lists those instead.
            if path == "/sync/add-to-list" {
                not_found += v["not_found"]
                    .as_object()
                    .map(|o| {
                        o.values()
                            .filter_map(|l| l.as_array())
                            .map(Vec::len)
                            .sum::<usize>()
                    })
                    .or_else(|| v["not_found"].as_array().map(Vec::len))
                    .unwrap_or(0);
            }
        }
        Ok(not_found)
    }
}
