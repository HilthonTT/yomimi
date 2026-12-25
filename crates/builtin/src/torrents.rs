use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Context, bail};
use yomimi_core::{
    AnimeSource, EpisodeQuery, SiteKind, StreamCandidate, StreamKind, TorrentSite, num_str,
    parse_release, parse_size,
};

pub const PREFIX: &str = "builtin:site:";

#[derive(Debug, Clone, PartialEq)]
pub struct FeedItem {
    pub title: String,
    pub url: String,
    pub kind: StreamKind,
    pub seeders: Option<i64>,
    pub size: Option<u64>,
}

pub struct SiteSource {
    id: String,
    name: String,
    kind: SiteKind,
    base: String,
    http: reqwest::Client,
}

pub fn base_url(input: &str) -> anyhow::Result<String> {
    let s = input.trim();
    let with_scheme = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let mut url = url::Url::parse(&with_scheme).context("that isn't a valid address")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        bail!("the address has to start with http:// or https://");
    }
    url.set_query(None);
    url.set_fragment(None);
    let path = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/rss.php")
        .to_string();
    url.set_path(&path);
    Ok(url.as_str().trim_end_matches('/').to_string())
}

pub fn sources(sites: &[TorrentSite], http: &reqwest::Client) -> Vec<SiteSource> {
    let mut seen = HashSet::new();
    sites
        .iter()
        .filter(|s| s.enabled)
        .filter_map(|s| match SiteSource::new(s, http.clone()) {
            Ok(src) => Some(src),
            Err(e) => {
                tracing::warn!("skipping torrent site {:?}: {e:#}", s.url);
                None
            }
        })
        .filter(|s| seen.insert(s.id.clone()))
        .collect()
}

fn child_text<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
        .and_then(|c| c.text())
        .map(str::trim)
}

pub fn parse_nyaa(xml: &str) -> anyhow::Result<Vec<FeedItem>> {
    let doc = roxmltree::Document::parse(xml).context("the site didn't return an RSS feed")?;
    let out = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "item")
        .filter_map(|item| {
            let title = child_text(item, "title")?.to_string();
            let link = child_text(item, "link").filter(|l| !l.is_empty());
            let hash = child_text(item, "infoHash").filter(|h| !h.is_empty());
            let (url, kind) = match (link, hash) {
                (Some(l), _) if l.starts_with("magnet:") => (l.to_string(), StreamKind::Magnet),
                (Some(l), _) => (l.to_string(), StreamKind::Torrent),
                (None, Some(h)) => (
                    format!("magnet:?xt=urn:btih:{h}&dn={}", encode(&title)),
                    StreamKind::Magnet,
                ),
                (None, None) => return None,
            };
            Some(FeedItem {
                seeders: child_text(item, "seeders").and_then(|s| s.parse().ok()),
                size: child_text(item, "size").and_then(parse_size),
                title,
                url,
                kind,
            })
        })
        .collect();
    Ok(out)
}

fn between<'a>(s: &'a str, start: &str, end: &[char]) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let rest = &s[i..];
    Some(rest[..rest.find(end).unwrap_or(rest.len())].trim())
}

pub fn parse_tokyotosho(xml: &str) -> anyhow::Result<Vec<FeedItem>> {
    let doc = roxmltree::Document::parse(xml).context("the site didn't return an RSS feed")?;
    let out = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "item")
        .filter_map(|item| {
            let title = child_text(item, "title")?.to_string();
            let desc = child_text(item, "description").unwrap_or_default();
            let magnet = desc.find("magnet:?").map(|i| &desc[i..]).map(|m| {
                m[..m.find(['"', '\'', '<', ' ']).unwrap_or(m.len())].replace("&amp;", "&")
            });
            let link = child_text(item, "link")
                .filter(|l| !l.is_empty())
                .map(str::to_string);
            let (url, kind) = match (magnet, link) {
                (Some(m), _) => (m, StreamKind::Magnet),
                (None, Some(l)) if l.starts_with("magnet:") => (l, StreamKind::Magnet),
                (None, Some(l)) => (l, StreamKind::Torrent),
                (None, None) => return None,
            };
            let size = between(desc, "Size:", &['<', '|', '\n']).and_then(parse_size);
            Some(FeedItem {
                title,
                url,
                kind,
                seeders: None,
                size,
            })
        })
        .collect();
    Ok(out)
}

fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub fn queries(q: &EpisodeQuery) -> Vec<String> {
    let ep = if q.episode.fract() == 0.0 {
        format!("{:02}", q.episode as i64)
    } else {
        num_str(q.episode)
    };
    let mut out: Vec<String> = vec![];
    let mut titles: Vec<&str> = vec![];
    for t in q.titles.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if !titles.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            titles.push(t);
        }
    }
    for t in titles.into_iter().take(2) {
        for s in [format!("{t} {ep}"), t.to_string()] {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

pub fn matches(item: &FeedItem, q: &EpisodeQuery) -> bool {
    let r = parse_release(&item.title);
    let single = q.total_episodes == Some(1);
    [Some(q.episode), q.absolute_episode]
        .into_iter()
        .flatten()
        .any(|e| r.covers(e))
        || (single && r.episode.is_none() && r.batch.is_none())
}

pub fn candidate(item: FeedItem) -> StreamCandidate {
    let resolution = parse_release(&item.title).resolution.map(|r| r.to_string());
    StreamCandidate {
        title: item.title,
        url: item.url,
        kind: item.kind,
        seeders: item.seeders,
        size: item.size,
        resolution,
        file_hint: None,
        headers: Default::default(),
    }
}

impl SiteSource {
    pub fn new(site: &TorrentSite, http: reqwest::Client) -> anyhow::Result<Self> {
        let base = base_url(&site.url)?;
        let host = site.host();
        Ok(Self {
            id: format!("{PREFIX}{host}"),
            name: host,
            kind: site.kind,
            base,
            http,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub async fn search(&self, query: &str) -> anyhow::Result<Vec<FeedItem>> {
        let req = match self.kind {
            SiteKind::Nyaa => self.http.get(format!("{}/", self.base)).query(&[
                ("page", "rss"),
                ("q", query),
                ("c", "1_0"),
                ("f", "0"),
            ]),
            SiteKind::Tokyotosho => self
                .http
                .get(format!("{}/rss.php", self.base))
                .query(&[("terms", query), ("type", "1")]),
        };
        let res = req
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .with_context(|| format!("couldn't reach {}", self.name))?;
        let status = res.status();
        if !status.is_success() {
            bail!("{} returned {status}", self.name);
        }
        let body = res.text().await?;
        match self.kind {
            SiteKind::Nyaa => parse_nyaa(&body),
            SiteKind::Tokyotosho => parse_tokyotosho(&body),
        }
    }
}

#[async_trait::async_trait]
impl AnimeSource for SiteSource {
    fn id(&self) -> &str {
        &self.id
    }

    async fn episode(&self, query: &EpisodeQuery) -> anyhow::Result<Vec<StreamCandidate>> {
        let mut seen = HashSet::new();
        let mut out = vec![];
        let mut last_err = None;
        let mut any_ok = false;
        for q in queries(query) {
            match self.search(&q).await {
                Ok(items) => {
                    any_ok = true;
                    for item in items {
                        if matches(&item, query) && seen.insert(item.url.clone()) {
                            out.push(candidate(item));
                        }
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }
        match last_err {
            Some(e) if !any_ok => Err(e),
            _ => Ok(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NYAA: &str = include_str!("fixtures/nyaa.xml");
    const TOKYOTOSHO: &str = include_str!("fixtures/tokyotosho.xml");

    fn query(ep: f64) -> EpisodeQuery {
        EpisodeQuery {
            titles: vec![
                "Sample Show".into(),
                "sample show".into(),
                "Other Name".into(),
            ],
            episode: ep,
            ..Default::default()
        }
    }

    #[test]
    fn reads_nyaa_feeds() {
        let items = parse_nyaa(NYAA).unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].url, "https://feed.example/download/101.torrent");
        assert_eq!(items[0].kind, StreamKind::Torrent);
        assert_eq!(items[0].seeders, Some(120));
        assert_eq!(items[0].size, Some(1_503_238_553));
        assert_eq!(items[3].kind, StreamKind::Magnet);
        assert!(items[3].url.starts_with("magnet:?xt=urn:btih:89abcdef"));
        let kept: Vec<String> = items
            .into_iter()
            .filter(|i| matches(i, &query(5.0)))
            .map(|i| i.title)
            .collect();
        assert_eq!(
            kept,
            [
                "[Grp] Sample Show - 05 (1080p) [ABCD1234].mkv",
                "[Other] Sample Show (01-12) [BD 720p] [Batch]",
                "[Hash] Sample Show - 05 [480p]"
            ]
        );
    }

    #[test]
    fn reads_tokyotosho_feeds() {
        let items = parse_tokyotosho(TOKYOTOSHO).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, StreamKind::Magnet);
        assert_eq!(
            items[0].url,
            "magnet:?xt=urn:btih:ABCDEF&tr=udp://tracker.example:80"
        );
        assert_eq!(items[0].size, Some(367_525_888));
        assert_eq!(items[1].kind, StreamKind::Torrent);
        assert_eq!(items[1].seeders, None);
        let c = candidate(items[0].clone());
        assert_eq!(c.resolution.as_deref(), Some("720"));
    }

    #[test]
    fn builds_queries_and_bases() {
        assert_eq!(
            queries(&query(5.0)),
            [
                "Sample Show 05",
                "Sample Show",
                "Other Name 05",
                "Other Name"
            ]
        );
        assert_eq!(queries(&query(12.5))[0], "Sample Show 12.5");
        assert_eq!(
            base_url("feed.example/?page=rss&q=x").unwrap(),
            "https://feed.example"
        );
        assert_eq!(
            base_url("https://feed.example/rss.php").unwrap(),
            "https://feed.example"
        );
        assert_eq!(
            base_url("http://feed.example/mirror/").unwrap(),
            "http://feed.example/mirror"
        );
        assert!(base_url("ftp://feed.example").is_err());
        assert!(parse_nyaa("<html>").is_err());
    }

    #[test]
    fn site_ids_follow_the_host() {
        let sites = vec![
            TorrentSite {
                kind: SiteKind::Nyaa,
                url: "https://Feed.Example/".into(),
                enabled: true,
            },
            TorrentSite {
                kind: SiteKind::Nyaa,
                url: "https://feed.example/?page=rss".into(),
                enabled: true,
            },
            TorrentSite {
                kind: SiteKind::Tokyotosho,
                url: "https://off.example".into(),
                enabled: false,
            },
            TorrentSite {
                kind: SiteKind::Nyaa,
                url: "not a url at all".into(),
                enabled: true,
            },
        ];
        let s = sources(&sites, &reqwest::Client::new());
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].id(), "builtin:site:feed.example");
        assert_eq!(s[0].name(), "feed.example");
    }

    #[test]
    fn survives_damaged_feeds() {
        let q = query(5.0);
        let mut seed = 0x2545f4914f6cdd1du64;
        let junk = ['<', '>', '"', '&', '/', ' ', '0', '9', '-', 'é', '話'];
        for valid in [NYAA, TOKYOTOSHO] {
            let chars: Vec<char> = valid.chars().collect();
            let mut inputs: Vec<String> = (0..chars.len())
                .step_by((chars.len() / 400).max(1))
                .map(|n| chars[..n].iter().collect())
                .collect();
            for _ in 0..1500 {
                let mut c = chars.clone();
                for _ in 0..3 {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let i = (seed % c.len() as u64) as usize;
                    match (seed >> 40) % 3 {
                        0 => c[i] = junk[(seed >> 20) as usize % junk.len()],
                        1 => c.insert(i, junk[(seed >> 20) as usize % junk.len()]),
                        _ => {
                            c.remove(i);
                        }
                    }
                }
                inputs.push(c.into_iter().collect());
            }
            for xml in inputs {
                for items in [parse_nyaa(&xml), parse_tokyotosho(&xml)]
                    .into_iter()
                    .flatten()
                {
                    for item in items {
                        let _ = matches(&item, &q);
                        let _ = candidate(item);
                    }
                }
            }
        }
    }
}
