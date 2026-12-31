use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yomimi_core::{ListStatus, MediaKind};

#[cfg(test)]
mod tests;

pub const AUTH_BASE: &str = "https://myanimelist.net/v1/oauth2";
pub const API_BASE: &str = "https://api.myanimelist.net/v2";
pub const REDIRECT: &str = "yomimi://mal";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: i64,
}

impl Tokens {
    pub fn expiring(&self, now: i64) -> bool {
        now + 300 >= self.expires_at
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MalUser {
    pub name: String,
    pub picture: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MalEntry {
    pub mal_id: i64,
    pub status: ListStatus,
    pub progress: f64,
    pub score: Option<f64>,
    pub updated_at: i64,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn authorize_url(client_id: &str, verifier: &str, state: &str) -> String {
    let mut u = url::Url::parse(&format!("{AUTH_BASE}/authorize")).expect("static url");
    u.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("code_challenge", verifier)
        .append_pair("code_challenge_method", "plain")
        .append_pair("state", state)
        .append_pair("redirect_uri", REDIRECT);
    u.into()
}

pub fn code_from_redirect(input: &str) -> Option<(String, Option<String>)> {
    let input = input.trim();
    let query = match input.split_once('?') {
        Some((_, q)) => q,
        None if !input.contains('=') && !input.contains('/') && !input.is_empty() => {
            return Some((input.to_string(), None));
        }
        None => input,
    };
    let pairs: Vec<(String, String)> =
        url::form_urlencoded::parse(query.split('#').next().unwrap_or(query).as_bytes())
            .into_owned()
            .collect();
    let code = pairs
        .iter()
        .find(|(k, _)| k == "code")
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty())?;
    let state = pairs
        .iter()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.clone());
    Some((code, state))
}

pub fn mal_status(kind: MediaKind, status: ListStatus) -> (&'static str, bool) {
    let anime = kind == MediaKind::Anime;
    match status {
        ListStatus::Current => (if anime { "watching" } else { "reading" }, false),
        ListStatus::Repeating => (if anime { "watching" } else { "reading" }, true),
        ListStatus::Planning => (
            if anime {
                "plan_to_watch"
            } else {
                "plan_to_read"
            },
            false,
        ),
        ListStatus::Completed => ("completed", false),
        ListStatus::Paused => ("on_hold", false),
        ListStatus::Dropped => ("dropped", false),
    }
}

pub fn from_mal_status(status: &str, repeating: bool) -> Option<ListStatus> {
    Some(match status {
        "watching" | "reading" if repeating => ListStatus::Repeating,
        "watching" | "reading" => ListStatus::Current,
        "completed" if repeating => ListStatus::Repeating,
        "completed" => ListStatus::Completed,
        "on_hold" => ListStatus::Paused,
        "dropped" => ListStatus::Dropped,
        "plan_to_watch" | "plan_to_read" => ListStatus::Planning,
        _ => return None,
    })
}

pub fn mal_score(score: Option<f64>) -> Option<i64> {
    score
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| s.round().clamp(1.0, 10.0) as i64)
}

/// The score to send, given the one sent last time. A score is only removed, with a 0, if yomimi
/// set it.
pub fn score_to_send(score: Option<f64>, sent: Option<f64>) -> Option<i64> {
    mal_score(score).or_else(|| mal_score(sent).map(|_| 0))
}

pub fn parse_time(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let (time, offset) = match rest.find(['+', '-', 'Z']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "Z"),
    };
    let mut t = time
        .split(':')
        .map(|p| p.split('.').next().unwrap_or(p).parse::<i64>().ok());
    let (hh, mm, ss) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    let off = match offset {
        "Z" | "" => 0,
        o => {
            let sign = if o.starts_with('-') { -1 } else { 1 };
            let mut p = o[1..].split(':').map(|x| x.parse::<i64>().ok());
            sign * (p.next()?? * 3600 + p.next().flatten().unwrap_or(0) * 60)
        }
    };
    Some(days_from_civil(y, m, day) * 86_400 + hh * 3600 + mm * 60 + ss - off)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn kind_path(kind: MediaKind) -> &'static str {
    if kind == MediaKind::Anime {
        "anime"
    } else {
        "manga"
    }
}

#[derive(Clone)]
pub struct Mal {
    http: reqwest::Client,
    auth_base: String,
    api_base: String,
}

impl Mal {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_endpoints(http, AUTH_BASE, API_BASE)
    }

    pub fn with_endpoints(
        http: reqwest::Client,
        auth_base: impl Into<String>,
        api_base: impl Into<String>,
    ) -> Self {
        Self {
            http,
            auth_base: auth_base.into(),
            api_base: api_base.into(),
        }
    }

    async fn token(&self, form: &[(&str, &str)]) -> anyhow::Result<Tokens> {
        let res = self
            .http
            .post(format!("{}/token", self.auth_base))
            .form(form)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .context("MyAnimeList login request failed")?;
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let renewing = form
                .iter()
                .any(|(k, v)| *k == "grant_type" && *v == "refresh_token");
            if renewing
                && matches!(status.as_u16(), 400 | 401)
                && v["error"].as_str() == Some("invalid_grant")
            {
                bail!(
                    "Your MyAnimeList login has expired. Log in to MyAnimeList again in Settings → Account."
                );
            }
            let msg = v["message"]
                .as_str()
                .or(v["hint"].as_str())
                .or(v["error"].as_str())
                .unwrap_or("login failed");
            bail!("MyAnimeList login failed (HTTP {}): {msg}", status.as_u16());
        }
        let access = v["access_token"]
            .as_str()
            .context("MyAnimeList sent no access token")?;
        let refresh = v["refresh_token"].as_str().unwrap_or_default();
        let expires_in = v["expires_in"].as_i64().unwrap_or(3600);
        Ok(Tokens {
            access: access.into(),
            refresh: refresh.into(),
            expires_at: now() + expires_in,
        })
    }

    pub async fn exchange(
        &self,
        client_id: &str,
        code: &str,
        verifier: &str,
    ) -> anyhow::Result<Tokens> {
        self.token(&[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", REDIRECT),
        ])
        .await
    }

    pub async fn refresh(&self, client_id: &str, refresh: &str) -> anyhow::Result<Tokens> {
        self.token(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ])
        .await
    }

    async fn check(res: reqwest::Response) -> anyhow::Result<Value> {
        let status = res.status();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        if status.as_u16() == 401 {
            bail!("MyAnimeList rejected the login. Log in to MyAnimeList again in Settings.");
        }
        if !status.is_success() {
            let msg = v["message"]
                .as_str()
                .or(v["error"].as_str())
                .unwrap_or("request failed");
            bail!(
                "MyAnimeList refused the request (HTTP {}): {msg}",
                status.as_u16()
            );
        }
        Ok(v)
    }

    pub async fn me(&self, access: &str) -> anyhow::Result<MalUser> {
        let res = self
            .http
            .get(format!("{}/users/@me", self.api_base))
            .bearer_auth(access)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .context("MyAnimeList request failed")?;
        let v = Self::check(res).await?;
        Ok(MalUser {
            name: v["name"].as_str().unwrap_or_default().to_string(),
            picture: v["picture"].as_str().map(String::from),
        })
    }

    pub async fn update(
        &self,
        access: &str,
        kind: MediaKind,
        mal_id: i64,
        status: ListStatus,
        progress: f64,
        score: Option<i64>,
    ) -> anyhow::Result<()> {
        let (s, repeating) = mal_status(kind, status);
        let progress = (progress.max(0.0).floor() as i64).to_string();
        let mut form = vec![("status", s.to_string())];
        if kind == MediaKind::Anime {
            form.push(("num_watched_episodes", progress));
            form.push(("is_rewatching", repeating.to_string()));
        } else {
            form.push(("num_chapters_read", progress));
            form.push(("is_rereading", repeating.to_string()));
        }
        if let Some(sc) = score {
            form.push(("score", sc.to_string()));
        }
        let res = self
            .http
            .patch(format!(
                "{}/{}/{mal_id}/my_list_status",
                self.api_base,
                kind_path(kind)
            ))
            .bearer_auth(access)
            .form(&form)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .context("MyAnimeList request failed")?;
        Self::check(res).await?;
        Ok(())
    }

    pub async fn list(&self, access: &str, kind: MediaKind) -> anyhow::Result<Vec<MalEntry>> {
        let mut next = Some(format!(
            "{}/users/@me/{}list?fields=list_status&limit=1000&nsfw=true",
            self.api_base,
            kind_path(kind)
        ));
        let mut out = vec![];
        let mut pages = 0;
        while let Some(url) = next.take() {
            pages += 1;
            if pages > 50 {
                break;
            }
            let res = self
                .http
                .get(&url)
                .bearer_auth(access)
                .timeout(Duration::from_secs(30))
                .send()
                .await
                .context("MyAnimeList request failed")?;
            let v = Self::check(res).await?;
            for item in v["data"].as_array().into_iter().flatten() {
                if let Some(e) = to_entry(kind, item) {
                    out.push(e);
                }
            }
            next = v["paging"]["next"].as_str().map(String::from);
        }
        Ok(out)
    }
}

fn to_entry(kind: MediaKind, item: &Value) -> Option<MalEntry> {
    let mal_id = item["node"]["id"].as_i64()?;
    let ls = &item["list_status"];
    let repeating = ls["is_rewatching"]
        .as_bool()
        .or(ls["is_rereading"].as_bool())
        .unwrap_or(false);
    let status = from_mal_status(ls["status"].as_str()?, repeating)?;
    let progress = if kind == MediaKind::Anime {
        &ls["num_episodes_watched"]
    } else {
        &ls["num_chapters_read"]
    };
    Some(MalEntry {
        mal_id,
        status,
        progress: progress.as_f64().unwrap_or(0.0),
        score: ls["score"].as_f64().filter(|s| *s > 0.0),
        updated_at: ls["updated_at"].as_str().and_then(parse_time).unwrap_or(0),
    })
}
