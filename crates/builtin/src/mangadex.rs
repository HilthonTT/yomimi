use std::collections::{BTreeMap, HashSet};
use std::sync::RwLock;
use std::time::Duration;

use anyhow::{Context, bail};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use yomimi_core::{Chapter, MangaSource, PageUrl, Settings, SourceEntry};

use crate::limiter::{RateLimiter, retry_delay, unix_now};
use crate::{BuiltinSource, UrlTarget};

pub const ID: &str = "builtin:mangadex";
const API: &str = "https://api.mangadex.org";
const COVERS: &str = "https://uploads.mangadex.org/covers";
const FEED_LIMIT: usize = 500;
const MAX_ATTEMPTS: u32 = 4;

#[derive(Debug, Clone, PartialEq)]
struct Config {
    languages: Vec<String>,
    data_saver: bool,
    adult: bool,
}

pub struct MangaDex {
    http: reqwest::Client,
    api: RateLimiter,
    at_home: RateLimiter,
    config: RwLock<Config>,
}

#[derive(Debug, Deserialize)]
struct Collection<T> {
    data: Vec<T>,
    #[serde(default)]
    total: usize,
}

#[derive(Debug, Deserialize)]
struct Entity<T> {
    data: T,
}

#[derive(Debug, Deserialize)]
struct Relationship {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    attributes: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct Resource<A> {
    id: String,
    attributes: A,
    #[serde(default)]
    relationships: Vec<Relationship>,
}

#[derive(Debug, Default, Deserialize)]
struct MangaAttrs {
    #[serde(default)]
    title: Value,
    #[serde(default, rename = "altTitles")]
    alt_titles: Value,
}

#[derive(Debug, Deserialize)]
struct ChapterAttrs {
    #[serde(default)]
    volume: Option<String>,
    #[serde(default)]
    chapter: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "translatedLanguage")]
    language: Option<String>,
    #[serde(default, rename = "externalUrl")]
    external_url: Option<String>,
    #[serde(default)]
    pages: u32,
    #[serde(default, rename = "publishAt")]
    publish_at: Option<String>,
    #[serde(default, rename = "isUnavailable")]
    unavailable: bool,
}

#[derive(Debug, Deserialize)]
struct AtHome {
    #[serde(rename = "baseUrl")]
    base_url: String,
    chapter: AtHomeChapter,
}

#[derive(Debug, Deserialize)]
struct AtHomeChapter {
    hash: String,
    #[serde(default)]
    data: Vec<String>,
    #[serde(default, rename = "dataSaver")]
    data_saver: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    #[serde(default)]
    errors: Vec<ApiErrorItem>,
}

#[derive(Debug, Deserialize)]
struct ApiErrorItem {
    #[serde(default)]
    detail: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub fn parse_url(input: &str) -> Option<UrlTarget> {
    let s = input.trim();
    let with_scheme = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let url = url::Url::parse(&with_scheme).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if host != "mangadex.org" && host != "www.mangadex.org" {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|p| !p.is_empty());
    let kind = parts.next()?;
    let id = parts.next()?.to_ascii_lowercase();
    if !is_uuid(&id) {
        return None;
    }
    match kind {
        "title" | "manga" => Some(UrlTarget::Series(id)),
        "chapter" => Some(UrlTarget::Chapter(id)),
        _ => None,
    }
}

fn pick_title(attrs: &MangaAttrs) -> String {
    let from_map = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
    let first = |v: &Value| {
        v.as_object()
            .and_then(|m| m.values().find_map(Value::as_str))
            .map(str::to_string)
    };
    let alt_en = attrs
        .alt_titles
        .as_array()
        .and_then(|a| a.iter().find_map(|t| from_map(t, "en")));
    from_map(&attrs.title, "en")
        .or_else(|| first(&attrs.title))
        .or(alt_en)
        .unwrap_or_else(|| "Untitled".into())
}

fn manga_entry(m: &Resource<MangaAttrs>) -> SourceEntry {
    let cover = m
        .relationships
        .iter()
        .find(|r| r.kind == "cover_art")
        .and_then(|r| {
            r.attributes
                .as_ref()?
                .get("fileName")?
                .as_str()
                .map(str::to_string)
        })
        .map(|file| format!("{COVERS}/{}/{file}.256.jpg", m.id));
    SourceEntry {
        id: m.id.clone(),
        title: pick_title(&m.attributes),
        cover,
    }
}

fn map_search(body: Collection<Resource<MangaAttrs>>) -> Vec<SourceEntry> {
    body.data.iter().map(manga_entry).collect()
}

fn map_chapter(c: &Resource<ChapterAttrs>) -> Option<Chapter> {
    let a = &c.attributes;
    if a.external_url.as_deref().is_some_and(|u| !u.is_empty()) || a.pages == 0 || a.unavailable {
        return None;
    }
    let chapter = a
        .chapter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let number = match chapter {
        None => 0.0,
        Some(s) => s
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)?,
    };
    let groups: Vec<String> = c
        .relationships
        .iter()
        .filter(|r| r.kind == "scanlation_group")
        .filter_map(|r| {
            r.attributes
                .as_ref()?
                .get("name")?
                .as_str()
                .map(str::to_string)
        })
        .collect();
    let title = a
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| chapter.is_none().then(|| "Oneshot".into()));
    Some(Chapter {
        id: c.id.clone(),
        number,
        title,
        volume: a.volume.clone().filter(|v| !v.trim().is_empty()),
        group: (!groups.is_empty()).then(|| groups.join(" & ")),
        date: a
            .publish_at
            .as_deref()
            .map(|d| d.chars().take(10).collect()),
        language: a.language.clone(),
    })
}

fn map_feed(body: &Collection<Resource<ChapterAttrs>>) -> Vec<Chapter> {
    body.data.iter().filter_map(map_chapter).collect()
}

fn map_at_home(body: AtHome, data_saver: bool) -> Vec<PageUrl> {
    let (dir, files) = if data_saver && !body.chapter.data_saver.is_empty() {
        ("data-saver", body.chapter.data_saver)
    } else {
        ("data", body.chapter.data)
    };
    let base = body.base_url.trim_end_matches('/');
    files
        .into_iter()
        .map(|f| PageUrl {
            url: format!("{base}/{dir}/{}/{f}", body.chapter.hash),
            headers: BTreeMap::new(),
        })
        .collect()
}

fn chapter_manga(body: &Entity<Resource<ChapterAttrs>>) -> Option<SourceEntry> {
    let rel = body.data.relationships.iter().find(|r| r.kind == "manga")?;
    let title = rel
        .attributes
        .as_ref()
        .and_then(|a| serde_json::from_value::<MangaAttrs>(a.clone()).ok())
        .map(|a| pick_title(&a))
        .unwrap_or_else(|| "Untitled".into());
    Some(SourceEntry {
        id: rel.id.clone(),
        title,
        cover: None,
    })
}

fn error_message(status: reqwest::StatusCode, body: &str) -> String {
    let detail = serde_json::from_str::<ApiError>(body)
        .ok()
        .and_then(|e| e.errors.into_iter().find_map(|i| i.detail.or(i.title)));
    match detail {
        Some(d) => format!("MangaDex: {d} ({status})"),
        None => format!("MangaDex returned {status}"),
    }
}

impl MangaDex {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            api: RateLimiter::new(Duration::from_millis(220)),
            at_home: RateLimiter::new(Duration::from_millis(1600)),
            config: RwLock::new(Config {
                languages: vec!["en".into()],
                data_saver: false,
                adult: false,
            }),
        }
    }

    fn config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    fn ratings(&self, q: &mut Vec<(&'static str, String)>) {
        for r in ["safe", "suggestive"] {
            q.push(("contentRating[]", r.into()));
        }
        if self.config().adult {
            q.push(("contentRating[]", "erotica".into()));
            q.push(("contentRating[]", "pornographic".into()));
        }
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        at_home: bool,
    ) -> anyhow::Result<T> {
        let mut last = None;
        for attempt in 0..MAX_ATTEMPTS {
            if at_home {
                self.at_home.wait().await;
            }
            self.api.wait().await;
            let res = self
                .http
                .get(format!("{API}{path}"))
                .query(query)
                .timeout(Duration::from_secs(30))
                .send()
                .await;
            let res = match res {
                Ok(r) => r,
                Err(e) => {
                    last = Some(anyhow::Error::from(e).context("couldn't reach MangaDex"));
                    tokio::time::sleep(Duration::from_millis(500 << attempt)).await;
                    continue;
                }
            };
            let status = res.status();
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                let delay = retry_delay(res.headers(), unix_now());
                tracing::warn!("MangaDex rate limit hit on {path}; waiting {delay:?}");
                if at_home {
                    self.at_home.pause(delay).await;
                }
                self.api.pause(delay).await;
                last = Some(anyhow::anyhow!(
                    "MangaDex is rate limiting requests; try again in a minute"
                ));
                continue;
            }
            if status.is_server_error() {
                last = Some(anyhow::anyhow!(
                    "MangaDex is having problems right now (HTTP {}). Try again later.",
                    status.as_u16()
                ));
                tokio::time::sleep(Duration::from_millis(1000 << attempt)).await;
                continue;
            }
            let body = res
                .text()
                .await
                .context("Lost the connection to MangaDex while loading. Try again")?;
            if !status.is_success() {
                bail!(error_message(status, &body));
            }
            return serde_json::from_str(&body).map_err(|e| {
                tracing::warn!("unexpected MangaDex response for {path}: {e}");
                anyhow::anyhow!("MangaDex sent a reply yomimi couldn't read. MangaDex may be having problems; try again later.")
            });
        }
        Err(last.unwrap_or_else(|| anyhow::anyhow!("MangaDex request failed")))
    }
}

#[async_trait::async_trait]
impl MangaSource for MangaDex {
    fn id(&self) -> &str {
        ID
    }

    async fn search(&self, query: &str) -> anyhow::Result<Vec<SourceEntry>> {
        match parse_url(query) {
            Some(UrlTarget::Series(id)) => return Ok(vec![self.entry(&id).await?]),
            Some(UrlTarget::Chapter(id)) => return Ok(vec![self.chapter_series(&id).await?]),
            None => {}
        }
        let mut q: Vec<(&str, String)> = vec![
            ("title", query.trim().to_string()),
            ("limit", "32".into()),
            ("includes[]", "cover_art".into()),
            ("order[relevance]", "desc".into()),
        ];
        self.ratings(&mut q);
        let body: Collection<Resource<MangaAttrs>> = self.get("/manga", &q, false).await?;
        Ok(map_search(body))
    }

    async fn chapters(&self, entry_id: &str) -> anyhow::Result<Vec<Chapter>> {
        if !is_uuid(entry_id) {
            bail!("not a MangaDex series id: {entry_id}");
        }
        let config = self.config();
        let mut out = vec![];
        let mut seen = HashSet::new();
        let mut offset = 0;
        loop {
            let mut q: Vec<(&str, String)> = vec![
                ("limit", FEED_LIMIT.to_string()),
                ("offset", offset.to_string()),
                ("order[chapter]", "asc".into()),
                ("includes[]", "scanlation_group".into()),
                ("includeExternalUrl", "0".into()),
                ("includeFuturePublishAt", "0".into()),
                ("includeEmptyPages", "0".into()),
            ];
            for l in &config.languages {
                q.push(("translatedLanguage[]", l.clone()));
            }
            self.ratings(&mut q);
            let body: Collection<Resource<ChapterAttrs>> = self
                .get(&format!("/manga/{entry_id}/feed"), &q, false)
                .await?;
            let got = body.data.len();
            for c in map_feed(&body) {
                if seen.insert(c.id.clone()) {
                    out.push(c);
                }
            }
            offset += got;
            if got == 0 || offset >= body.total || offset + FEED_LIMIT > 10_000 {
                break;
            }
        }
        out.sort_by(|a, b| a.number.total_cmp(&b.number));
        Ok(out)
    }

    async fn pages(&self, chapter_id: &str) -> anyhow::Result<Vec<PageUrl>> {
        if !is_uuid(chapter_id) {
            bail!("not a MangaDex chapter id: {chapter_id}");
        }
        let body: AtHome = self
            .get(&format!("/at-home/server/{chapter_id}"), &[], true)
            .await?;
        Ok(map_at_home(body, self.config().data_saver))
    }
}

#[async_trait::async_trait]
impl BuiltinSource for MangaDex {
    fn name(&self) -> &str {
        "MangaDex"
    }

    fn credit(&self) -> &str {
        "Chapters from MangaDex (mangadex.org) through its public API. Scanlations belong to the groups that made them."
    }

    fn resolve_url(&self, url: &str) -> Option<UrlTarget> {
        parse_url(url)
    }

    async fn entry(&self, entry_id: &str) -> anyhow::Result<SourceEntry> {
        if !is_uuid(entry_id) {
            bail!("not a MangaDex series id: {entry_id}");
        }
        let q = [("includes[]", "cover_art".to_string())];
        let body: Entity<Resource<MangaAttrs>> =
            self.get(&format!("/manga/{entry_id}"), &q, false).await?;
        Ok(manga_entry(&body.data))
    }

    async fn chapter_series(&self, chapter_id: &str) -> anyhow::Result<SourceEntry> {
        if !is_uuid(chapter_id) {
            bail!("not a MangaDex chapter id: {chapter_id}");
        }
        let q = [("includes[]", "manga".to_string())];
        let body: Entity<Resource<ChapterAttrs>> = self
            .get(&format!("/chapter/{chapter_id}"), &q, false)
            .await?;
        let manga = chapter_manga(&body)
            .context("MangaDex didn't say which series this chapter belongs to")?;
        Ok(self.entry(&manga.id).await.unwrap_or(manga))
    }

    fn configure(&self, settings: &Settings) {
        let next = Config {
            languages: settings
                .mangadex
                .language_list()
                .into_iter()
                .map(|l| l.to_ascii_lowercase())
                .collect(),
            data_saver: settings.mangadex.data_saver,
            adult: settings.show_adult,
        };
        *self.config.write().unwrap() = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = include_str!("fixtures/search.json");
    const FEED: &str = include_str!("fixtures/feed.json");
    const CHAPTER: &str = include_str!("fixtures/chapter.json");
    const AT_HOME: &str = include_str!("fixtures/at_home.json");
    const ERROR: &str = include_str!("fixtures/error.json");

    #[test]
    fn parses_urls() {
        let id = "0a580438-bc72-4503-940b-12a5da881b56";
        for u in [
            format!("https://mangadex.org/title/{id}"),
            format!("https://mangadex.org/title/{id}/kimi-wa-yotsuba-no-clover"),
            format!("http://www.mangadex.org/title/{id}/"),
            format!("mangadex.org/title/{id}?tab=chapters"),
            format!("  https://MangaDex.org/title/{}  ", id.to_uppercase()),
        ] {
            assert_eq!(parse_url(&u), Some(UrlTarget::Series(id.into())), "{u}");
        }
        assert_eq!(
            parse_url(&format!("https://mangadex.org/chapter/{id}")),
            Some(UrlTarget::Chapter(id.into()))
        );
        assert_eq!(
            parse_url(&format!("https://mangadex.org/chapter/{id}/3")),
            Some(UrlTarget::Chapter(id.into()))
        );
        for bad in [
            "https://mangadex.org/title/not-a-uuid",
            "https://mangadex.org/",
            "https://example.com/title/0a580438-bc72-4503-940b-12a5da881b56",
            "https://mangadex.org.evil.com/title/0a580438-bc72-4503-940b-12a5da881b56",
            "https://mangadex.org/user/0a580438-bc72-4503-940b-12a5da881b56",
            "ftp://mangadex.org/title/0a580438-bc72-4503-940b-12a5da881b56",
            "one piece",
            "",
        ] {
            assert_eq!(parse_url(bad), None, "{bad}");
        }
    }

    #[test]
    fn maps_search_results_with_covers() {
        let body: Collection<Resource<MangaAttrs>> = serde_json::from_str(SEARCH).unwrap();
        let out = map_search(body);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].id, "0a580438-bc72-4503-940b-12a5da881b56");
        assert_eq!(out[0].title, "Kimi wa Yotsuba no Clover");
        assert_eq!(
            out[0].cover.as_deref(),
            Some(
                "https://uploads.mangadex.org/covers/0a580438-bc72-4503-940b-12a5da881b56/212957c6-e35e-4746-9e89-0e22f451e77a.jpg.256.jpg"
            )
        );
        assert_eq!(out[1].title, "Sample & Title");
        assert_eq!(out[1].cover, None);
    }

    #[test]
    fn maps_the_feed() {
        let body: Collection<Resource<ChapterAttrs>> = serde_json::from_str(FEED).unwrap();
        assert_eq!(body.total, 7);
        let out = map_feed(&body);
        let numbers: Vec<f64> = out.iter().map(|c| c.number).collect();
        assert_eq!(numbers, [1.0, 2.0, 3.0, 0.0, 2.5]);
        assert_eq!(out[0].title.as_deref(), Some("The day we met again"));
        assert_eq!(out[0].volume.as_deref(), Some("1"));
        assert_eq!(out[0].group, None);
        assert_eq!(out[0].date.as_deref(), Some("2024-12-15"));
        assert_eq!(out[0].language.as_deref(), Some("en"));
        assert_eq!(out[2].group.as_deref(), Some("Sloppy Rizz Scans"));
        assert_eq!(out[3].title.as_deref(), Some("Oneshot"));
        assert_eq!(out[3].volume, None);
        assert_eq!(out[3].group.as_deref(), Some("Team A & Team B"));
        assert_eq!(out[3].language.as_deref(), Some("fr"));
        assert_eq!(out[4].title, None);
        assert!(
            !out.iter()
                .any(|c| c.id.ends_with("000000000001") || c.id.ends_with("000000000002"))
        );
    }

    #[test]
    fn maps_at_home_pages() {
        let body: AtHome = serde_json::from_str(AT_HOME).unwrap();
        let pages = map_at_home(body, false);
        assert_eq!(pages.len(), 3);
        assert_eq!(
            pages[0].url,
            "https://cmdxd98sb0x3yprd.mangadex.network/data/8a121aaf3466fa985cba9935d65ea1ed/1-294aab7c782ae5ecd14a02e5e177b544e26a4749984615fb32808ad99e7badbb.png"
        );
        let body: AtHome = serde_json::from_str(AT_HOME).unwrap();
        let saver = map_at_home(body, true);
        assert!(
            saver[2]
                .url
                .contains("/data-saver/8a121aaf3466fa985cba9935d65ea1ed/3-")
        );
        assert!(saver[2].url.ends_with(".jpg"));
    }

    #[test]
    fn finds_the_series_of_a_chapter() {
        let body: Entity<Resource<ChapterAttrs>> = serde_json::from_str(CHAPTER).unwrap();
        let m = chapter_manga(&body).unwrap();
        assert_eq!(m.id, "0a580438-bc72-4503-940b-12a5da881b56");
        assert_eq!(m.title, "Kimi wa Yotsuba no Clover");
    }

    #[test]
    fn reads_api_errors() {
        assert_eq!(
            error_message(reqwest::StatusCode::NOT_FOUND, ERROR),
            "MangaDex: Manga not found (404 Not Found)"
        );
        assert_eq!(
            error_message(reqwest::StatusCode::BAD_GATEWAY, "<html>"),
            "MangaDex returned 502 Bad Gateway"
        );
    }

    #[test]
    fn titles_fall_back() {
        let attrs: MangaAttrs =
            serde_json::from_str(r#"{"title":{"en":"English","ja-ro":"Romaji"}}"#).unwrap();
        assert_eq!(pick_title(&attrs), "English");
        let attrs: MangaAttrs =
            serde_json::from_str(r#"{"title":[],"altTitles":[{"ja":"x"},{"en":"Alt"}]}"#).unwrap();
        assert_eq!(pick_title(&attrs), "Alt");
        assert_eq!(pick_title(&MangaAttrs::default()), "Untitled");
    }

    #[test]
    fn configure_reads_settings() {
        let md = MangaDex::new(reqwest::Client::new());
        let mut s = Settings::default();
        s.mangadex.languages = "en, ES-la ,".into();
        s.mangadex.data_saver = true;
        s.show_adult = true;
        md.configure(&s);
        assert_eq!(
            md.config(),
            Config {
                languages: vec!["en".into(), "es-la".into()],
                data_saver: true,
                adult: true
            }
        );
    }
}
