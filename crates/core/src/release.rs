use serde::{Deserialize, Serialize};

use crate::{StreamCandidate, StreamKind, StreamResults};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteKind {
    #[default]
    Nyaa,
    Tokyotosho,
}

impl SiteKind {
    pub const ALL: [SiteKind; 2] = [SiteKind::Nyaa, SiteKind::Tokyotosho];

    pub fn as_str(self) -> &'static str {
        match self {
            SiteKind::Nyaa => "nyaa",
            SiteKind::Tokyotosho => "tokyotosho",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SiteKind::Nyaa => "Nyaa-style feed",
            SiteKind::Tokyotosho => "Tokyo Toshokan-style feed",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "tokyotosho" => SiteKind::Tokyotosho,
            _ => SiteKind::Nyaa,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentSite {
    pub kind: SiteKind,
    pub url: String,
    pub enabled: bool,
}

impl Default for TorrentSite {
    fn default() -> Self {
        Self { kind: SiteKind::Nyaa, url: String::new(), enabled: true }
    }
}

impl TorrentSite {
    pub fn host(&self) -> String {
        let u = self.url.trim();
        let rest = u.split_once("://").map(|(_, r)| r).unwrap_or(u);
        rest.split(['/', '?', '#']).next().unwrap_or(rest).to_ascii_lowercase()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentSearch {
    pub sites: Vec<TorrentSite>,
    pub prefer_groups: String,
    pub avoid_groups: String,
}

fn list(s: &str) -> Vec<String> {
    s.split(',').map(|g| g.trim().to_lowercase()).filter(|g| !g.is_empty()).collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReleasePrefs {
    pub resolution: String,
    pub prefer: Vec<String>,
    pub avoid: Vec<String>,
}

impl ReleasePrefs {
    pub fn new(resolution: &str, search: &TorrentSearch) -> Self {
        Self {
            resolution: resolution.trim().trim_end_matches('p').to_string(),
            prefer: list(&search.prefer_groups),
            avoid: list(&search.avoid_groups),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Release {
    pub group: Option<String>,
    pub episode: Option<f64>,
    pub batch: Option<(f64, f64)>,
    pub resolution: Option<u32>,
}

impl Release {
    pub fn covers(&self, episode: f64) -> bool {
        match (self.episode, self.batch) {
            (Some(e), _) => (e - episode).abs() < 1e-6,
            (None, Some((a, b))) => episode >= a && episode <= b,
            _ => false,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Tok {
    Num(String),
    Word(String),
    Range,
}

fn strip_brackets(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '[' | '{' | '【' => {
                depth += 1;
                out.push(' ');
            }
            ']' | '}' | '】' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn tokens(s: &str) -> Vec<Tok> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphanumeric() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || (chars[i] == '.'
                        && chars[start..i].iter().all(|c| c.is_ascii_digit())
                        && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())))
            {
                i += 1;
            }
            let t: String = chars[start..i].iter().collect::<String>().to_lowercase();
            if t.chars().all(|c| c.is_ascii_digit() || c == '.') {
                out.push(Tok::Num(t));
            } else {
                out.push(Tok::Word(t));
            }
            continue;
        }
        if matches!(c, '-' | '~' | '–') {
            out.push(Tok::Range);
        }
        i += 1;
    }
    out
}

fn resolution_of(word: &str) -> Option<u32> {
    if word == "4k" || word == "uhd" {
        return Some(2160);
    }
    if let Some(n) = word.strip_suffix('p').or_else(|| word.strip_suffix('i')) {
        return n.parse::<u32>().ok().filter(|n| matches!(n, 360 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160));
    }
    let (w, h) = word.split_once('x')?;
    w.parse::<u32>().ok()?;
    h.parse::<u32>().ok().filter(|h| *h >= 360)
}

fn is_year(n: &str) -> bool {
    n.len() == 4 && (n.starts_with("19") || n.starts_with("20"))
}

fn episode_num(n: &str) -> Option<f64> {
    if is_year(n) {
        return None;
    }
    n.parse::<f64>().ok().filter(|v| v.is_finite() && *v < 3000.0)
}

fn sxxexx(word: &str) -> Option<f64> {
    let rest = word.strip_prefix('s')?;
    let (season, ep) = rest.split_once('e')?;
    season.parse::<u32>().ok()?;
    let ep = ep.split('v').next()?;
    ep.parse::<f64>().ok()
}

fn ep_word(word: &str) -> Option<f64> {
    if let Some(e) = sxxexx(word) {
        return Some(e);
    }
    let prefixed = word.strip_prefix("ep").or_else(|| word.strip_prefix('e'));
    let rest = prefixed.unwrap_or(word);
    let (num, versioned) = match rest.split_once('v') {
        Some((n, v)) if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) => (n, true),
        _ => (rest, false),
    };
    if (prefixed.is_none() && !versioned) || num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    episode_num(num)
}

pub fn parse_release(title: &str) -> Release {
    let t = title.trim();
    let group = t
        .strip_prefix('[')
        .and_then(|r| r.split_once(']'))
        .map(|(g, _)| g.trim().to_string())
        .filter(|g| !g.is_empty());
    let resolution = tokens(t).iter().find_map(|tok| match tok {
        Tok::Word(w) => resolution_of(w),
        _ => None,
    });
    let stem = [".mkv", ".mp4", ".avi", ".webm", ".m4v"]
        .iter()
        .find_map(|ext| {
            let cut = t.len().checked_sub(ext.len())?;
            t.get(cut..).filter(|tail| tail.eq_ignore_ascii_case(ext)).and_then(|_| t.get(..cut))
        })
        .unwrap_or(t)
        .to_string();
    let toks = tokens(&strip_brackets(&stem));

    let batch_words = ["batch", "complete", "bd", "bdrip", "bluray"];
    let batch_word = tokens(t).iter().any(|tok| matches!(tok, Tok::Word(w) if batch_words.contains(&w.as_str())));
    let after_season = |i: usize| {
        let prev = i.checked_sub(1).and_then(|p| toks.get(p));
        matches!(prev, Some(Tok::Word(p)) if matches!(p.as_str(), "season" | "s" | "part" | "cour" | "vol" | "volume"))
    };
    let mut batch = None;
    // "Season 1-2", "Vol.1-3", "S1-2": several seasons or volumes, so every episode. Kept apart
    // from "Season 2 - 04", episode 4 of season 2, by the numbers having the same length.
    let season_range = toks.windows(3).enumerate().any(|(i, w)| match w {
        [Tok::Num(a), Tok::Range, Tok::Num(b)] => after_season(i) && a.len() == b.len() && a < b,
        [Tok::Word(s), Tok::Range, Tok::Num(b)] => s
            .strip_prefix('s')
            .filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()))
            .is_some_and(|a| a.len() == b.len() && a < b.as_str()),
        _ => false,
    });
    for (i, w) in toks.windows(3).enumerate() {
        if let [Tok::Num(a), Tok::Range, Tok::Num(b)] = w
            && !after_season(i)
            && ((batch_word && !(a.len() == 1 && b.len() > 1 && b.starts_with('0')))
                || (a.len() >= 2 && (a.starts_with('0') || a.len() == b.len())))
            && let (Some(x), Some(y)) = (episode_num(a), episode_num(b))
            && x < y
        {
            batch = Some((x, y));
        }
    }
    if batch.is_none() && season_range {
        batch = Some((0.0, f64::INFINITY));
    }
    let mut episode = None;
    if batch.is_none() {
        episode = toks.iter().find_map(|tok| match tok {
            Tok::Word(w) => sxxexx(w),
            _ => None,
        });
        if episode.is_none() {
            episode = toks.windows(2).rev().find_map(|w| match w {
                [Tok::Range, Tok::Num(n)] => episode_num(n),
                [Tok::Range, Tok::Word(word)] if resolution_of(word).is_none() => ep_word(word),
                _ => None,
            });
        }
        if episode.is_none() {
            episode = toks.iter().enumerate().rev().find_map(|(i, tok)| {
                match tok {
                    Tok::Num(n) if !after_season(i) => episode_num(n),
                    Tok::Word(w) if resolution_of(w).is_none() => ep_word(w),
                    _ => None,
                }
            });
        }
    }
    if batch.is_none() && episode.is_none() && batch_word {
        batch = Some((0.0, f64::INFINITY));
    }
    Release { group, episode, batch, resolution }
}

pub fn is_avoided(c: &StreamCandidate, prefs: &ReleasePrefs) -> bool {
    let group = parse_release(&c.title).group.map(|g| g.to_lowercase());
    group.is_some_and(|g| prefs.avoid.contains(&g))
}

fn rank_key(c: &StreamCandidate, prefs: &ReleasePrefs) -> (bool, bool, bool, bool, std::cmp::Reverse<i64>) {
    let r = parse_release(&c.title);
    let res = c
        .resolution
        .as_deref()
        .map(|r| r.trim().trim_end_matches('p').to_string())
        .or_else(|| r.resolution.map(|n| n.to_string()));
    let res_ok = prefs.resolution.is_empty() || res.as_deref() == Some(prefs.resolution.as_str());
    let preferred = r.group.as_ref().is_some_and(|g| prefs.prefer.contains(&g.to_lowercase()));
    let dead = c.kind != StreamKind::Direct && c.seeders == Some(0);
    let batch = r.episode.is_none() && r.batch.is_some();
    (dead, !res_ok, !preferred, batch, std::cmp::Reverse(c.seeders.unwrap_or(-1)))
}

pub fn rank(candidates: &mut Vec<StreamCandidate>, prefs: &ReleasePrefs) {
    candidates.retain(|c| !is_avoided(c, prefs));
    candidates.sort_by_cached_key(|c| rank_key(c, prefs));
}

pub fn best_candidate(groups: &[StreamResults], prefs: &ReleasePrefs) -> Option<StreamCandidate> {
    let mut all: Vec<StreamCandidate> = groups.iter().flat_map(|g| g.candidates.iter().cloned()).collect();
    rank(&mut all, prefs);
    all.into_iter().next()
}

pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let (num, unit) = s.split_at(split);
    let num: f64 = num.parse().ok()?;
    let mult: f64 = match unit.trim().to_ascii_lowercase().as_str() {
        "b" | "bytes" => 1.0,
        "kb" | "kib" => 1024.0,
        "mb" | "mib" => 1024.0 * 1024.0,
        "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(title: &str, seeders: Option<i64>) -> StreamCandidate {
        StreamCandidate {
            title: title.into(),
            url: title.into(),
            kind: StreamKind::Torrent,
            seeders,
            size: None,
            resolution: None,
            file_hint: None,
            headers: Default::default(),
        }
    }

    #[test]
    fn parses_release_names() {
        let r = parse_release("[SubsPlease] Sousou no Frieren - 05 (1080p) [ABCD1234].mkv");
        assert_eq!(r.group.as_deref(), Some("SubsPlease"));
        assert_eq!(r.episode, Some(5.0));
        assert_eq!(r.resolution, Some(1080));
        assert_eq!(r.batch, None);

        assert_eq!(parse_release("[Grp] Show - 07v2 [720p]").episode, Some(7.0));
        assert_eq!(parse_release("[Grp] Show - 13.5 [1080p]").episode, Some(13.5));
        assert_eq!(parse_release("Show S02E11 1080p WEB H264").episode, Some(11.0));
        for pack in ["[G] Show Season 1-2 Batch", "[G] Show Season 1-2 [1080p]", "[G] Show S1-2 [1080p]", "[G] Show Vol.1-3 [BD 1080p]"] {
            let r = parse_release(pack);
            assert_eq!((r.episode, r.batch), (None, Some((0.0, f64::INFINITY))), "{pack}");
        }
        let season = parse_release("[Grp] Oshi no Ko 2 - 05 (BD 1080p).mkv");
        assert_eq!((season.batch, season.episode), (None, Some(5.0)));
        assert_eq!(parse_release("[Grp] Show 1-12 (BD 1080p)").batch, Some((1.0, 12.0)));
        assert_eq!(parse_release("[Grp] Show Ω - 03 [1080p].MKV").episode, Some(3.0));
        assert_eq!(parse_release("[Grp] Kelvin\u{212A} - 04.mkv").episode, Some(4.0));
        assert_eq!(parse_release("Show.S01E03.1080p.WEB.x264").episode, Some(3.0));
        assert_eq!(parse_release("[Grp] Show Season 2 - 04 [1080p]").episode, Some(4.0));
        assert_eq!(parse_release("[Grp] Mob Psycho 100 - 09 [1080p]").episode, Some(9.0));
        assert_eq!(parse_release("[Grp] Show (2024) - 03 [1080p]").episode, Some(3.0));
        assert_eq!(parse_release("[Grp] Show - E06 [1080p]").episode, Some(6.0));
        assert_eq!(parse_release("[Grp] Show - 08 (WEB 1080p AAC 2.0)").episode, Some(8.0));
        assert_eq!(parse_release("[Grp] 86 - Eighty Six - 05").episode, Some(5.0));

        let b = parse_release("[Grp] Show (01-12) [1080p] [Batch]");
        assert_eq!(b.episode, None);
        assert_eq!(b.batch, Some((1.0, 12.0)));
        assert!(b.covers(12.0) && !b.covers(13.0));
        assert_eq!(parse_release("[Grp] Show - 01 ~ 24 [BD 1080p]").batch, Some((1.0, 24.0)));
        assert!(parse_release("[Grp] Show [BD 1080p] [Batch]").covers(7.0));
        assert_eq!(parse_release("Show 2019-2020").batch, None);
        assert_eq!(parse_release("[Grp] Show 2 - 05 [1080p]").episode, Some(5.0));
        assert_eq!(parse_release("[Grp] Show [4K]").resolution, Some(2160));
        assert_eq!(parse_release("[Grp] Show - 02 [1920x1080]").resolution, Some(1080));
    }

    #[test]
    fn ranks_releases() {
        let search = TorrentSearch { sites: vec![], prefer_groups: "Good".into(), avoid_groups: "bad, worse".into() };
        let prefs = ReleasePrefs::new("1080p", &search);
        let mut c = vec![
            cand("[Other] Show - 01 [720p]", Some(500)),
            cand("[Bad] Show - 01 [1080p]", Some(900)),
            cand("[Other] Show - 01 [1080p]", Some(40)),
            cand("[Good] Show - 01 [1080p]", Some(10)),
            cand("[Good] Show - 01 [1080p] dead", Some(0)),
            cand("[Other] Show (01-12) [1080p]", Some(300)),
            cand("[Grp] Show - 01 [1080p] unknown", None),
        ];
        rank(&mut c, &prefs);
        let titles: Vec<&str> = c.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "[Good] Show - 01 [1080p]",
                "[Other] Show - 01 [1080p]",
                "[Grp] Show - 01 [1080p] unknown",
                "[Other] Show (01-12) [1080p]",
                "[Other] Show - 01 [720p]",
                "[Good] Show - 01 [1080p] dead",
            ]
        );
        let groups = vec![StreamResults { source_id: "a".into(), source_name: "a".into(), candidates: c, error: None }];
        assert_eq!(best_candidate(&groups, &prefs).unwrap().title, "[Good] Show - 01 [1080p]");
    }

    #[test]
    fn sizes_and_hosts() {
        assert_eq!(parse_size("1.5 GiB"), Some(1_610_612_736));
        assert_eq!(parse_size("350MB"), Some(367_001_600));
        assert_eq!(parse_size("huge"), None);
        let site = TorrentSite { url: "https://Feeds.Example.org/rss?x=1".into(), ..Default::default() };
        assert_eq!(site.host(), "feeds.example.org");
    }
}
