use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yomimi_core::{LibraryEntry, ListStatus, MediaKind};

#[cfg(test)]
mod tests;

pub const BASE: &str = "https://kitsu.io/api";
const CLIENT_ID: &str = "dd031b32d2f56c990b1425efe6c42ad847e7fe3ab46bf1299f05ecd856bdb7dd";
const CLIENT_SECRET: &str = "54d7307928f63414defd96399fc31ba847961ceaecef3a5fd93144e960c0e151";
const JSON_API: &str = "application/vnd.api+json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: i64,
}

impl Tokens {
    pub fn expiring(&self, now: i64) -> bool {
        now + 3600 >= self.expires_at
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KitsuUser {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn status_str(s: ListStatus) -> &'static str {
    match s {
        ListStatus::Current | ListStatus::Repeating => "current",
        ListStatus::Planning => "planned",
        ListStatus::Completed => "completed",
        ListStatus::Paused => "on_hold",
        ListStatus::Dropped => "dropped",
    }
}

pub fn rating_twenty(score: Option<f64>) -> Option<i64> {
    score
        .filter(|s| *s > 0.0)
        .map(|s| ((s * 2.0).round() as i64).clamp(2, 20))
}

fn kind_name(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Anime => "anime",
        MediaKind::Manga => "manga",
    }
}

pub struct Kitsu {
    http: reqwest::Client,
    base: String,
}

impl Kitsu {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base(http, BASE)
    }

    pub fn with_base(http: reqwest::Client, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_string(),
        }
    }

    async fn token(&self, form: &[(&str, &str)]) -> anyhow::Result<Tokens> {
        let mut form = form.to_vec();
        form.extend([("client_id", CLIENT_ID), ("client_secret", CLIENT_SECRET)]);
        let res = self
            .http
            .post(format!("{}/oauth/token", self.base))
            .form(&form)
            .send()
            .await
            .context("Couldn't reach Kitsu. Check your connection and try again.")?;
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            if v["error"] == "invalid_grant" {
                bail!("Kitsu didn't accept that email and password.");
            }
            bail!(
                "Kitsu login failed (HTTP {}). Try again later.",
                status.as_u16()
            );
        }
        let access = v["access_token"]
            .as_str()
            .context("Kitsu didn't send a login token")?
            .to_string();
        let created = v["created_at"].as_i64().unwrap_or_else(now);
        Ok(Tokens {
            access,
            refresh: v["refresh_token"].as_str().unwrap_or_default().to_string(),
            expires_at: created + v["expires_in"].as_i64().unwrap_or(30 * 86_400),
        })
    }

    pub async fn login(&self, email: &str, password: &str) -> anyhow::Result<Tokens> {
        self.token(&[
            ("grant_type", "password"),
            ("username", email.trim()),
            ("password", password),
        ])
        .await
    }

    pub async fn refresh(&self, refresh: &str) -> anyhow::Result<Tokens> {
        self.token(&[("grant_type", "refresh_token"), ("refresh_token", refresh)])
            .await
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> anyhow::Result<Value> {
        let res = req
            .header(reqwest::header::ACCEPT, JSON_API)
            .send()
            .await
            .context("Couldn't reach Kitsu. Check your connection and try again.")?;
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        match status.as_u16() {
            200..=299 => Ok(v),
            401 | 403 => {
                bail!("Your Kitsu login has expired. Log in to Kitsu again in Settings → Account.")
            }
            429 => bail!("Kitsu is limiting requests right now. yomimi will try again later."),
            s => {
                let detail = v["errors"][0]["detail"]
                    .as_str()
                    .or(v["errors"][0]["title"].as_str())
                    .unwrap_or("request failed");
                bail!("Kitsu answered with an error (HTTP {s}): {detail}")
            }
        }
    }

    pub async fn me(&self, access: &str) -> anyhow::Result<KitsuUser> {
        let v = self
            .send(
                self.http
                    .get(format!("{}/edge/users", self.base))
                    .bearer_auth(access)
                    .query(&[("filter[self]", "true")]),
            )
            .await?;
        let u = v["data"]
            .get(0)
            .context("Kitsu didn't return your account")?;
        Ok(KitsuUser {
            id: u["id"]
                .as_str()
                .context("Kitsu account has no id")?
                .to_string(),
            name: u["attributes"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            avatar: u["attributes"]["avatar"]["small"]
                .as_str()
                .map(String::from),
        })
    }

    pub async fn kitsu_id(
        &self,
        kind: MediaKind,
        anilist_id: i64,
        mal_id: Option<i64>,
    ) -> anyhow::Result<Option<String>> {
        let mut sites = vec![(format!("anilist/{}", kind_name(kind)), anilist_id)];
        if let Some(m) = mal_id {
            sites.push((format!("myanimelist/{}", kind_name(kind)), m));
        }
        for (site, id) in sites {
            let id = id.to_string();
            let q = [
                ("filter[externalSite]", site.as_str()),
                ("filter[externalId]", id.as_str()),
                ("include", "item"),
            ];
            let v = self
                .send(
                    self.http
                        .get(format!("{}/edge/mappings", self.base))
                        .query(&q),
                )
                .await?;
            let hit = v["included"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|i| i["type"] == kind_name(kind))
                .and_then(|i| i["id"].as_str());
            if let Some(h) = hit {
                return Ok(Some(h.to_string()));
            }
        }
        Ok(None)
    }

    /// `sent_score` is the score sent last time. A rating is only removed if yomimi set it.
    pub async fn update(
        &self,
        access: &str,
        user_id: &str,
        kitsu_id: &str,
        e: &LibraryEntry,
        sent_score: Option<f64>,
    ) -> anyhow::Result<()> {
        let kind = e.media.kind;
        let kind_filter = format!("filter[{}Id]", kind_name(kind));
        let q = [
            ("filter[userId]", user_id),
            (kind_filter.as_str(), kitsu_id),
            ("page[limit]", "1"),
        ];
        let found = self
            .send(
                self.http
                    .get(format!("{}/edge/library-entries", self.base))
                    .bearer_auth(access)
                    .query(&q),
            )
            .await?;
        let mut attributes = json!({
            "status": status_str(e.status),
            "progress": e.progress.max(0.0).floor() as i64,
            "reconsuming": e.status == ListStatus::Repeating,
        });
        let rating = rating_twenty(e.score);
        if rating.is_some() || rating_twenty(sent_score).is_some() {
            attributes["ratingTwenty"] = json!(rating);
        }
        let req = match found["data"].get(0).and_then(|e| e["id"].as_str()) {
            Some(entry) => {
                let body = json!({ "data": { "type": "libraryEntries", "id": entry, "attributes": attributes } });
                self.http
                    .patch(format!("{}/edge/library-entries/{entry}", self.base))
                    .bearer_auth(access)
                    .header(reqwest::header::CONTENT_TYPE, JSON_API)
                    .body(body.to_string())
            }
            None => {
                let body = json!({ "data": {
                    "type": "libraryEntries",
                    "attributes": attributes,
                    "relationships": {
                        "user": { "data": { "type": "users", "id": user_id } },
                        kind_name(kind): { "data": { "type": kind_name(kind), "id": kitsu_id } }
                    }
                } });
                self.http
                    .post(format!("{}/edge/library-entries", self.base))
                    .bearer_auth(access)
                    .header(reqwest::header::CONTENT_TYPE, JSON_API)
                    .body(body.to_string())
            }
        };
        self.send(req).await?;
        Ok(())
    }
}
