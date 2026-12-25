//! AniList GraphQL client: search, browse, details, viewer, list sync.

mod model;
mod queries;

use std::time::Duration;

use anyhow::{Context, bail};
use serde_json::{Value, json};
use yomimi_core::{
    AiringEpisode, AiringStatus, Browse, CustomList, LibraryEntry, ListStatus, MEDIA_PAGE_SIZE,
    MediaDetails, MediaKind, MediaSummary, Viewer,
};

pub use model::{RawMedia, to_details, to_summary};

pub const ENDPOINT: &str = "https://graphql.anilist.co";

pub fn authorize_url(client_id: &str) -> String {
    format!("https://anilist.co/api/v2/oauth/authorize?client_id={client_id}&response_type=token")
}

/// Extracts `access_token` from `yomimi://auth#access_token=...&token_type=Bearer&...`.
pub fn token_from_redirect(url: &str) -> Option<String> {
    let fragment = url
        .split_once('#')
        .map(|(_, f)| f)
        .or_else(|| url.split_once('?').map(|(_, q)| q))?;
    fragment
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == "access_token")
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

#[derive(Clone)]
pub struct AniList {
    http: reqwest::Client,
    endpoint: String,
}

impl AniList {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            endpoint: ENDPOINT.into(),
        }
    }

    pub fn with_endpoint(http: reqwest::Client, endpoint: impl Into<String>) -> Self {
        Self {
            http,
            endpoint: endpoint.into(),
        }
    }

    async fn gql(
        &self,
        query: &str,
        variables: Value,
        token: Option<&str>,
    ) -> anyhow::Result<Value> {
        let body = json!({ "query": query, "variables": variables });
        let mut attempt = 0;
        loop {
            let mut req = self
                .http
                .post(&self.endpoint)
                .json(&body)
                .timeout(Duration::from_secs(20));
            if let Some(t) = token {
                req = req.bearer_auth(t);
            }
            let res = req.send().await.context("AniList request failed")?;
            let status = res.status();
            if status.as_u16() == 429 && attempt < 3 {
                let wait = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(5)
                    .min(60);
                tracing::warn!("AniList rate limit hit, retrying in {wait}s");
                tokio::time::sleep(Duration::from_secs(wait)).await;
                attempt += 1;
                continue;
            }
            let text = res
                .text()
                .await
                .context("Lost the connection to AniList. Try again")?;
            let Ok(v) = serde_json::from_str::<Value>(&text) else {
                if status.is_server_error() {
                    bail!(
                        "AniList is having problems right now (HTTP {}). Try again in a few minutes.",
                        status.as_u16()
                    );
                }
                bail!(
                    "AniList sent a reply yomimi couldn't read (HTTP {}). Try again later.",
                    status.as_u16()
                );
            };
            if let Some(errors) = v
                .get("errors")
                .and_then(Value::as_array)
                .filter(|e| !e.is_empty())
            {
                let msg = errors
                    .iter()
                    .filter_map(|e| e.get("message").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("; ");
                if matches!(status.as_u16(), 400 | 401)
                    && msg.to_lowercase().contains("invalid token")
                {
                    bail!("Your AniList login has expired. Log in to AniList again in Settings.");
                }
                bail!("AniList refused the request ({}): {msg}", status.as_u16());
            }
            if !status.is_success() {
                bail!(
                    "AniList answered with an error (HTTP {}). Try again later.",
                    status.as_u16()
                );
            }
            return v
                .get("data")
                .cloned()
                .context("AniList response had no data");
        }
    }

    pub async fn search(
        &self,
        q: &str,
        kind: MediaKind,
        adult: bool,
        page: u32,
    ) -> anyhow::Result<Vec<MediaSummary>> {
        let vars = json!({ "q": q, "type": kind.anilist_type(), "adult": if adult { Value::Null } else { Value::Bool(false) }, "page": page.max(1), "perPage": MEDIA_PAGE_SIZE });
        let data = self.gql(&queries::SEARCH, vars, None).await?;
        model::media_list(&data["Page"]["media"])
    }

    pub async fn browse(
        &self,
        kind: MediaKind,
        browse: Browse,
        page: u32,
    ) -> anyhow::Result<Vec<MediaSummary>> {
        let (sort, season) = match browse {
            Browse::Trending => ("TRENDING_DESC", None),
            Browse::Popular => ("POPULARITY_DESC", None),
            Browse::TopRated => ("SCORE_DESC", None),
            Browse::Season => ("POPULARITY_DESC", Some(current_season())),
        };
        let mut vars = json!({ "type": kind.anilist_type(), "sort": [sort], "page": page.max(1), "perPage": MEDIA_PAGE_SIZE });
        if let (Some((season, year)), MediaKind::Anime) = (season, kind) {
            vars["season"] = json!(season);
            vars["year"] = json!(year);
        }
        let data = self.gql(&queries::BROWSE, vars, None).await?;
        model::media_list(&data["Page"]["media"])
    }

    pub async fn details(&self, id: i64, token: Option<&str>) -> anyhow::Result<MediaDetails> {
        let data = self
            .gql(&queries::DETAILS, json!({ "id": id }), token)
            .await?;
        model::to_details(&data["Media"])
    }

    pub async fn schedule(
        &self,
        from: i64,
        to: i64,
        adult: bool,
    ) -> anyhow::Result<Vec<AiringEpisode>> {
        let mut out = vec![];
        for page in 1..=10 {
            let data = self
                .gql(
                    &queries::SCHEDULE,
                    json!({ "from": from, "to": to, "page": page }),
                    None,
                )
                .await?;
            for s in data["Page"]["airingSchedules"]
                .as_array()
                .into_iter()
                .flatten()
            {
                if !adult && s["media"]["isAdult"].as_bool() == Some(true) {
                    continue;
                }
                let (Some(episode), Some(airing_at)) =
                    (s["episode"].as_i64(), s["airingAt"].as_i64())
                else {
                    continue;
                };
                out.push(AiringEpisode {
                    media: model::to_summary(&s["media"])?,
                    episode,
                    airing_at,
                });
            }
            if data["Page"]["pageInfo"]["hasNextPage"].as_bool() != Some(true) {
                break;
            }
        }
        Ok(out)
    }

    pub async fn airing(&self, ids: &[i64]) -> anyhow::Result<Vec<(MediaSummary, AiringStatus)>> {
        let mut out = vec![];
        for chunk in ids.chunks(50) {
            let data = self
                .gql(&queries::AIRING, json!({ "ids": chunk, "page": 1 }), None)
                .await?;
            for m in data["Page"]["media"].as_array().into_iter().flatten() {
                let summary = model::to_summary(m)?;
                let next = &m["nextAiringEpisode"];
                let next_episode = next["episode"].as_i64();
                let latest_aired = match next_episode {
                    Some(n) => Some(n - 1).filter(|n| *n > 0),
                    None if summary.status.as_deref() == Some("FINISHED") => summary.episodes,
                    None => None,
                };
                let status = AiringStatus {
                    media_id: summary.id,
                    latest_aired,
                    next_episode,
                    next_airing_at: next["airingAt"].as_i64(),
                };
                out.push((summary, status));
            }
        }
        Ok(out)
    }

    pub async fn viewer(&self, token: &str) -> anyhow::Result<Viewer> {
        let data = self.gql(queries::VIEWER, json!({}), Some(token)).await?;
        let v = &data["Viewer"];
        Ok(Viewer {
            id: v["id"].as_i64().context("viewer has no id")?,
            name: v["name"].as_str().unwrap_or_default().to_string(),
            avatar: v["avatar"]["large"].as_str().map(String::from),
        })
    }

    pub async fn user_list(
        &self,
        user_id: i64,
        kind: MediaKind,
        token: &str,
    ) -> anyhow::Result<Vec<LibraryEntry>> {
        let vars = json!({ "user": user_id, "type": kind.anilist_type() });
        let data = self.gql(&queries::USER_LIST, vars, Some(token)).await?;
        let mut out = Vec::new();
        for list in data["MediaListCollection"]["lists"]
            .as_array()
            .into_iter()
            .flatten()
        {
            for e in list["entries"].as_array().into_iter().flatten() {
                if let Some(entry) = model::to_entry(e)? {
                    out.push(entry);
                }
            }
        }
        out.sort_by_key(|e| (std::cmp::Reverse(e.updated_at), e.media.id));
        out.dedup_by_key(|e| e.media.id);
        Ok(out)
    }

    pub async fn custom_lists(
        &self,
        user_id: i64,
        kind: MediaKind,
        token: &str,
    ) -> anyhow::Result<Vec<CustomList>> {
        let vars = json!({ "user": user_id, "type": kind.anilist_type() });
        let data = self.gql(queries::CUSTOM_LISTS, vars, Some(token)).await?;
        Ok(model::to_custom_lists(&data["MediaListCollection"], kind))
    }

    pub async fn set_custom_lists(
        &self,
        media_id: i64,
        lists: &[String],
        token: &str,
    ) -> anyhow::Result<()> {
        self.gql(
            queries::SET_CUSTOM_LISTS,
            json!({ "id": media_id, "lists": lists }),
            Some(token),
        )
        .await?;
        Ok(())
    }

    pub async fn mal_ids(&self, ids: &[i64]) -> anyhow::Result<Vec<(i64, Option<i64>)>> {
        let mut out = vec![];
        for chunk in ids.chunks(50) {
            let data = self
                .gql(queries::MAL_IDS, json!({ "ids": chunk }), None)
                .await?;
            for m in data["Page"]["media"].as_array().into_iter().flatten() {
                if let Some(id) = m["id"].as_i64() {
                    out.push((id, m["idMal"].as_i64()));
                }
            }
        }
        Ok(out)
    }

    pub async fn by_mal_ids(
        &self,
        kind: MediaKind,
        mal_ids: &[i64],
    ) -> anyhow::Result<Vec<(i64, MediaSummary)>> {
        let mut out = vec![];
        for chunk in mal_ids.chunks(50) {
            let vars = json!({ "ids": chunk, "type": kind.anilist_type() });
            let data = self.gql(&queries::BY_MAL_IDS, vars, None).await?;
            for m in data["Page"]["media"].as_array().into_iter().flatten() {
                if let Some(mal) = m["idMal"].as_i64() {
                    out.push((mal, model::to_summary(m)?));
                }
            }
        }
        Ok(out)
    }

    pub async fn save_entry(
        &self,
        media_id: i64,
        status: ListStatus,
        progress: f64,
        score: Option<f64>,
        token: &str,
    ) -> anyhow::Result<()> {
        let mut vars = json!({ "id": media_id, "status": status.as_str(), "progress": progress.floor() as i64 });
        if let Some(s) = score {
            vars["scoreRaw"] = json!((s * 10.0).round() as i64);
        }
        self.gql(queries::SAVE_ENTRY, vars, Some(token)).await?;
        Ok(())
    }

    /// Deletes the title from the person's list. Does nothing when it isn't on it.
    pub async fn delete_entry(&self, media_id: i64, token: &str) -> anyhow::Result<()> {
        let data = self
            .gql(queries::ENTRY_ID, json!({ "id": media_id }), Some(token))
            .await?;
        let Some(id) = data["Media"]["mediaListEntry"]["id"].as_i64() else {
            return Ok(());
        };
        let data = self
            .gql(queries::DELETE_ENTRY, json!({ "id": id }), Some(token))
            .await?;
        anyhow::ensure!(
            data["DeleteMediaListEntry"]["deleted"].as_bool() == Some(true),
            "AniList didn't delete the title from your list."
        );
        Ok(())
    }

    /// Which of `ids` are on the person's list. The full list leaves out entries hidden from
    /// the status lists, so this is asked before treating a title as deleted.
    pub async fn on_list(
        &self,
        user_id: i64,
        ids: &[i64],
        token: &str,
    ) -> anyhow::Result<Vec<i64>> {
        Ok(self
            .entries(user_id, ids, token)
            .await?
            .iter()
            .map(|e| e.media.id)
            .collect())
    }

    /// What the person's list has of `ids`. Titles that aren't on it are left out.
    pub async fn entries(
        &self,
        user_id: i64,
        ids: &[i64],
        token: &str,
    ) -> anyhow::Result<Vec<LibraryEntry>> {
        let mut out = vec![];
        for chunk in ids.chunks(50) {
            let data = self
                .gql(
                    &queries::ENTRIES,
                    json!({ "user": user_id, "ids": chunk }),
                    Some(token),
                )
                .await?;
            for e in data["Page"]["mediaList"]
                .as_array()
                .context("AniList response had no list")?
            {
                out.extend(model::to_entry(e)?);
            }
        }
        Ok(out)
    }
}

/// AniList season and year for today.
pub fn current_season() -> (&'static str, i64) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (year, month) = civil_from_days(secs.div_euclid(86_400));
    let season = match month {
        12 | 1 | 2 => "WINTER",
        3..=5 => "SPRING",
        6..=8 => "SUMMER",
        _ => "FALL",
    };
    // December belongs to next year's winter season on AniList.
    (season, if month == 12 { year + 1 } else { year })
}

/// Days since 1970-01-01 → (year, month). Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_token_from_redirect() {
        assert_eq!(
            token_from_redirect(
                "yomimi://auth#access_token=abc.def&token_type=Bearer&expires_in=1"
            )
            .as_deref(),
            Some("abc.def")
        );
        assert_eq!(token_from_redirect("yomimi://auth#error=denied"), None);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1));
        assert_eq!(civil_from_days(20_797), (2026, 12));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Hits the real API: `cargo test -p yomimi-anilist -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn search_browse_details() {
        let a = AniList::new(reqwest::Client::new());
        let r = a
            .search("frieren", MediaKind::Anime, false, 1)
            .await
            .unwrap();
        assert!(!r.is_empty());
        let b = a
            .browse(MediaKind::Manga, Browse::Trending, 1)
            .await
            .unwrap();
        assert!(!b.is_empty());
        let s = a.browse(MediaKind::Anime, Browse::Season, 1).await.unwrap();
        assert!(!s.is_empty());
        let d = a.details(r[0].id, None).await.unwrap();
        assert!(d.description.is_some());
    }
}
