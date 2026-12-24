//! MangaUpdates client: login, finding a series by title and list updates.
//! The API is described at <https://api.mangaupdates.com>.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::Instant;
use yomimi_core::ListStatus;

#[cfg(test)]
mod tests;

pub const BASE: &str = "https://api.mangaupdates.com/v1";
/// The site refuses list changes less than five seconds apart.
const LIST_GAP: Duration = Duration::from_millis(5200);
/// It allows about two searches per second.
const SEARCH_GAP: Duration = Duration::from_millis(600);
const EXPIRED: &str =
    "Your MangaUpdates login has expired. Log in to MangaUpdates again in Settings → Account.";
/// Fan works and extras that share a series' name.
const NOT_SERIES: &[&str] = &["Doujinshi", "Artbook", "Drama CD"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MuUser {
    pub name: String,
    pub avatar: Option<String>,
}

/// One title to bring up to date.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub series: i64,
    pub status: ListStatus,
    pub chapter: i64,
    pub score: Option<f64>,
    /// The score sent last time.
    pub sent_score: Option<f64>,
}

/// What a title is called on AniList, to find it on MangaUpdates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    pub names: Vec<String>,
    pub novel: bool,
    pub year: Option<i64>,
}

/// The account's list for each status.
#[derive(Debug, Clone, PartialEq)]
struct Lists(HashMap<String, i64>);

impl Lists {
    fn parse(v: &Value) -> Self {
        let mut found = HashMap::new();
        // The built-in lists come before custom ones of the same type.
        for custom in [false, true] {
            for l in v
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["custom"].as_bool().unwrap_or(false) == custom)
            {
                if let (Some(kind), Some(id)) = (l["type"].as_str(), l["list_id"].as_i64()) {
                    found.entry(kind.to_string()).or_insert(id);
                }
            }
        }
        Self(found)
    }
}

pub fn list_type(s: ListStatus) -> &'static str {
    match s {
        ListStatus::Current | ListStatus::Repeating => "read",
        ListStatus::Planning => "wish",
        ListStatus::Completed => "complete",
        ListStatus::Paused => "hold",
        ListStatus::Dropped => "unfinished",
    }
}

fn rating(score: f64) -> f64 {
    (score * 10.0).round().clamp(10.0, 100.0) / 10.0
}

/// The series a link like `https://www.mangaupdates.com/series/ugf5dzu/sousou-no-frieren` leads to.
/// The code in it is the series id in base 36.
pub fn parse_link(link: &str) -> Option<i64> {
    let url = url::Url::parse(link.trim()).ok()?;
    if !matches!(url.host_str()?, "mangaupdates.com" | "www.mangaupdates.com") {
        return None;
    }
    let mut parts = url.path_segments()?;
    if parts.next()? != "series" {
        return None;
    }
    i64::from_str_radix(parts.next().filter(|c| !c.is_empty())?, 36)
        .ok()
        .filter(|id| *id > 0)
}

/// Letters and digits only, without the note some titles end with, like "(Novel)".
fn key(title: &str) -> String {
    let title = title
        .replace("&#039;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    let plain = |t: &str| {
        t.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let short = title
        .trim()
        .strip_suffix(')')
        .and_then(|t| t.rsplit_once('('))
        .map(|(t, _)| plain(t))
        .filter(|t| !t.is_empty());
    short.unwrap_or_else(|| plain(&title))
}

/// The one result that has the title's name and fits its type and year. None when it isn't clear.
fn pick(results: &Value, wanted: &Wanted) -> Option<i64> {
    let names: Vec<String> = wanted
        .names
        .iter()
        .map(|n| key(n))
        .filter(|k| !k.is_empty())
        .collect();
    let mut hits: Vec<(i64, i64)> = vec![];
    for r in results.as_array().into_iter().flatten() {
        let record = &r["record"];
        let kind = record["type"].as_str().unwrap_or_default();
        if NOT_SERIES.contains(&kind) || (kind == "Novel") != wanted.novel {
            continue;
        }
        if ![&record["title"], &r["hit_title"]]
            .iter()
            .filter_map(|t| t.as_str())
            .any(|t| names.contains(&key(t)))
        {
            continue;
        }
        let year = record["year"]
            .as_str()
            .and_then(|y| y.get(..4)?.parse::<i64>().ok());
        let off = match (year, wanted.year) {
            (Some(a), Some(b)) => (a - b).abs(),
            _ => 2,
        };
        if let Some(id) = record["series_id"].as_i64().filter(|_| off <= 2)
            && !hits.iter().any(|h| h.1 == id)
        {
            hits.push((off, id));
        }
    }
    hits.sort_unstable();
    match hits.as_slice() {
        [only] => Some(only.1),
        [first, second, ..] if first.0 < second.0 => Some(first.1),
        _ => None,
    }
}

pub struct MangaUpdates {
    http: reqwest::Client,
    base: String,
    list_gap: Duration,
    search_gap: Duration,
    last_list: tokio::sync::Mutex<Option<Instant>>,
    last_search: tokio::sync::Mutex<Option<Instant>>,
}

/// Waits until `gap` has passed since the last call.
async fn pace(last: &tokio::sync::Mutex<Option<Instant>>, gap: Duration) {
    let mut last = last.lock().await;
    if let Some(at) = *last {
        tokio::time::sleep_until(at + gap).await;
    }
    *last = Some(Instant::now());
}

impl MangaUpdates {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base(http, BASE, LIST_GAP, SEARCH_GAP)
    }

    pub fn with_base(
        http: reqwest::Client,
        base: impl Into<String>,
        list_gap: Duration,
        search_gap: Duration,
    ) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_string(),
            list_gap,
            search_gap,
            last_list: Default::default(),
            last_search: Default::default(),
        }
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> anyhow::Result<(u16, Value)> {
        let res = req
            .send()
            .await
            .context("Couldn't reach MangaUpdates. Check your connection and try again.")?;
        let status = res.status().as_u16();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        match status {
            429 | 503 => {
                bail!("MangaUpdates is limiting requests right now. yomimi will try again later.")
            }
            500.. => bail!(
                "MangaUpdates is having problems right now (HTTP {status}). yomimi will try again later."
            ),
            _ => Ok((status, v)),
        }
    }

    fn check(status: u16, v: &Value) -> anyhow::Result<()> {
        match status {
            200..=299 => Ok(()),
            401 | 403 => bail!(EXPIRED),
            _ => bail!(
                "MangaUpdates answered with an error (HTTP {status}): {}",
                v["reason"].as_str().unwrap_or("request failed")
            ),
        }
    }

    pub async fn login(&self, username: &str, password: &str) -> anyhow::Result<String> {
        let body = json!({ "username": username.trim(), "password": password });
        let (status, v) = self
            .send(
                self.http
                    .put(format!("{}/account/login", self.base))
                    .json(&body),
            )
            .await?;
        if status == 401 {
            bail!("MangaUpdates didn't accept that username and password.");
        }
        Self::check(status, &v)?;
        Ok(v["context"]["session_token"]
            .as_str()
            .context("MangaUpdates didn't send a login token")?
            .to_string())
    }

    pub async fn logout(&self, token: &str) -> anyhow::Result<()> {
        let (status, v) = self
            .send(
                self.http
                    .post(format!("{}/account/logout", self.base))
                    .bearer_auth(token),
            )
            .await?;
        Self::check(status, &v)
    }

    pub async fn me(&self, token: &str) -> anyhow::Result<MuUser> {
        let (status, v) = self
            .send(
                self.http
                    .get(format!("{}/account/profile", self.base))
                    .bearer_auth(token),
            )
            .await?;
        Self::check(status, &v)?;
        Ok(MuUser {
            name: v["username"]
                .as_str()
                .context("MangaUpdates didn't return your account")?
                .to_string(),
            avatar: v["avatar"]["url"]
                .as_str()
                .filter(|u| !u.is_empty())
                .map(String::from),
        })
    }

    /// The title of a series, or None when there's no such series.
    pub async fn series_title(&self, id: i64) -> anyhow::Result<Option<String>> {
        let (status, v) = self
            .send(self.http.get(format!("{}/series/{id}", self.base)))
            .await?;
        if status == 404 {
            return Ok(None);
        }
        Self::check(status, &v)?;
        Ok(v["title"].as_str().map(String::from))
    }

    pub async fn find(&self, wanted: &Wanted) -> anyhow::Result<Option<i64>> {
        let mut tried = vec![];
        for name in wanted.names.iter().take(3) {
            let k = key(name);
            if k.is_empty() || tried.contains(&k) {
                continue;
            }
            tried.push(k);
            pace(&self.last_search, self.search_gap).await;
            let body = json!({ "search": name, "stype": "title", "perpage": 25 });
            let (status, v) = self
                .send(
                    self.http
                        .post(format!("{}/series/search", self.base))
                        .json(&body),
                )
                .await?;
            Self::check(status, &v)?;
            if let Some(id) = pick(&v["results"], wanted) {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// Where a series is on the person's lists: the list and its type.
    async fn placed(&self, token: &str, series: i64) -> anyhow::Result<Option<(i64, String)>> {
        let (status, v) = self
            .send(
                self.http
                    .get(format!("{}/lists/series/{series}", self.base))
                    .bearer_auth(token),
            )
            .await?;
        if status == 404 {
            return Ok(None);
        }
        Self::check(status, &v)?;
        Ok(v["list_id"]
            .as_i64()
            .map(|id| (id, v["list_type"].as_str().unwrap_or_default().to_string())))
    }

    /// Posts list items together. When the site refuses them, halves the batch to find the bad ones,
    /// whose errors go in `out`.
    async fn post_items(
        &self,
        token: &str,
        path: &str,
        items: Vec<(usize, Value)>,
        out: &mut [anyhow::Result<()>],
    ) -> anyhow::Result<()> {
        let mut todo = vec![items];
        while let Some(mut items) = todo.pop() {
            if items.is_empty() {
                continue;
            }
            let body: Vec<&Value> = items.iter().map(|i| &i.1).collect();
            let mut answer = (412, Value::Null);
            // Another app may have changed the lists a moment ago.
            for _ in 0..2 {
                if answer.0 == 412 {
                    pace(&self.last_list, self.list_gap).await;
                    answer = self
                        .send(
                            self.http
                                .post(format!("{}{path}", self.base))
                                .bearer_auth(token)
                                .json(&body),
                        )
                        .await?;
                }
            }
            let (status, v) = answer;
            if status == 400 && items.len() > 1 {
                let rest = items.split_off(items.len() / 2);
                todo.extend([rest, items]);
            } else if status == 400 {
                out[items[0].0] = Self::check(status, &v);
            } else {
                Self::check(status, &v)?;
            }
        }
        Ok(())
    }

    async fn rate(&self, token: &str, c: &Change) -> anyhow::Result<()> {
        let url = format!("{}/series/{}/rating", self.base, c.series);
        let score = c.score.filter(|s| *s > 0.0).map(rating);
        let req = match (score, c.sent_score.filter(|s| *s > 0.0).map(rating)) {
            (now, sent) if now == sent => return Ok(()),
            (Some(s), _) => self.http.put(url).json(&json!({ "rating": s })),
            (None, _) => self.http.delete(url),
        };
        let (status, v) = self.send(req.bearer_auth(token)).await?;
        // A rating that's already gone.
        if status == 404 && score.is_none() {
            return Ok(());
        }
        Self::check(status, &v)
    }

    /// Updates the person's lists. The results are in the order of `changes`; an error for the whole
    /// call means none of them can be counted on.
    pub async fn push(
        &self,
        token: &str,
        changes: &[Change],
    ) -> anyhow::Result<Vec<anyhow::Result<()>>> {
        // Also checks the login: the site accepts list changes without one and drops them.
        let (status, v) = self
            .send(
                self.http
                    .get(format!("{}/lists", self.base))
                    .bearer_auth(token),
            )
            .await?;
        Self::check(status, &v)?;
        let lists = Lists::parse(&v);
        let mut out: Vec<anyhow::Result<()>> = changes.iter().map(|_| Ok(())).collect();
        let (mut added, mut updated) = (vec![], vec![]);
        for (i, c) in changes.iter().enumerate() {
            let kind = list_type(c.status);
            let placed = self.placed(token, c.series).await?;
            let list = match &placed {
                // Already on a list of that type, perhaps one they made.
                Some((id, t)) if t == kind => *id,
                _ => match lists.0.get(kind) {
                    Some(id) => *id,
                    None => {
                        out[i] = Err(anyhow::anyhow!(
                            "Your MangaUpdates account has no list for this status."
                        ));
                        continue;
                    }
                },
            };
            let item = json!({ "series": { "id": c.series }, "list_id": list, "status": { "chapter": c.chapter } });
            if placed.is_none() {
                added.push((i, json!({ "series": { "id": c.series }, "list_id": list })));
            }
            updated.push((i, item));
        }
        self.post_items(token, "/lists/series", added, &mut out)
            .await?;
        updated.retain(|(i, _)| out[*i].is_ok());
        self.post_items(token, "/lists/series/update", updated, &mut out)
            .await?;
        for (i, c) in changes.iter().enumerate() {
            if out[i].is_ok() {
                out[i] = self.rate(token, c).await;
            }
        }
        Ok(out)
    }
}
