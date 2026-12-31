use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedAnime {
    pub title: String,
    pub season: Option<u32>,
    pub episode: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedManga {
    pub title: String,
    pub volume: Option<f64>,
    pub chapter: Option<f64>,
}

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

static BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\[[^\]]*\]|\([^)]*\)|\{[^}]*\}|【[^】]*】"));
static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(\d{3,4}p|[48]k|x26[45]|h\.?26[45]|hevc|avc|av1|10.?bits?|8.?bits?|hdr|web[- ]?(dl|rip)?|bd(rip)?|blu-?ray|dvd(rip)?|aac(\d\.\d)?|flac|opus|ddp?\d?\.?\d?|dual[- ]audio|multi[- ]?subs?|eng[- ]?(sub|dub)?s?|english[- ]?(sub|dub)s?|uncensored|v\d)\b",
    )
});
static TAIL_NOISE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(\s+\b(batch|complete|end|fin(al)?))+\s*$"));
static SXXEXX: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\bS(\d{1,2})\s*E(\d{1,4}(?:\.\d)?)(?:v\d)?\b"));
static DASH_EP: LazyLock<Regex> =
    LazyLock::new(|| re(r"\s[-–]\s*(?:(?:ep|episode|e)\.?\s*)?(\d{1,4}(?:\.\d)?)(?:v\d)?(?:\s|$)"));
static WORD_EP: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:ep|episode|e)\.?\s*(\d{1,4}(?:\.\d)?)(?:v\d)?\b"));
static TRAILING_NUM: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\s(\d{1,4}(?:\.\d)?)(?:v\d)?\s*$"));
static ONLY_NUM: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^\s*(?:(?:ep|episode|e)\.?\s*)?(\d{1,4}(?:\.\d)?)(?:v\d)?\s*$"));
static SEASON_IN_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\s*(?:\bS(\d{1,2})\b|\bseason\s*(\d{1,2})\b|\b(\d{1,2})(?:st|nd|rd|th)\s+season\b)\s*$",
    )
});
static SEASON_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^\s*(?:season|s)\s*(\d{1,2})\s*$"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"\b(19|20)\d{2}\b"));

static MANGA_CHAPTER: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:c|ch|chap|chapter)\.?\s*(\d{1,4}(?:\.\d{1,2})?)\b"));
static MANGA_VOLUME: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:v|vol|volume)\.?\s*(\d{1,3}(?:\.\d)?)\b"));
static MANGA_DASH_NUM: LazyLock<Regex> =
    LazyLock::new(|| re(r"\s[-–]\s*(\d{1,4}(?:\.\d{1,2})?)(?:\s|$)"));

fn clean(s: &str) -> String {
    let s = BRACKETS.replace_all(s, " ");
    let s: String = s.chars().map(|c| if c == '_' { ' ' } else { c }).collect();
    let s = dots_to_spaces(&s);
    let s = NOISE.replace_all(&s, " ");
    let s = collapse(&s);
    collapse(&TAIL_NOISE.replace(&s, ""))
}

fn dots_to_spaces(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        let between_digits = i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit();
        if c == '.' && !between_digits {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tidy_title(s: &str) -> String {
    let s = collapse(s);
    s.trim_matches(|c: char| c == '-' || c == '–' || c == ':' || c == ',' || c.is_whitespace())
        .to_string()
}

fn stem(path: &Path) -> String {
    if path.is_dir() {
        path.file_name()
    } else {
        path.file_stem()
    }
    .map(|s| s.to_string_lossy().into_owned())
    .unwrap_or_default()
}

fn parent_name(path: &Path, depth: usize) -> Option<String> {
    let mut p = path.parent()?;
    for _ in 0..depth {
        p = p.parent()?;
    }
    p.file_name().map(|s| s.to_string_lossy().into_owned())
}

fn split_season(title: &str) -> (String, Option<u32>) {
    if let Some(c) = SEASON_IN_TITLE.captures(title) {
        let n = c
            .iter()
            .skip(1)
            .flatten()
            .next()
            .and_then(|m| m.as_str().parse().ok());
        let rest = tidy_title(&title[..c.get(0).unwrap().start()]);
        if !rest.is_empty() {
            return (rest, n);
        }
    }
    (title.to_string(), None)
}

fn folder_title(path: &Path) -> (Option<String>, Option<u32>) {
    let parent = parent_name(path, 0);
    if let Some(p) = &parent
        && let Some(c) = SEASON_FOLDER.captures(p)
    {
        let season = c[1].parse().ok();
        let grand = parent_name(path, 1).map(|g| tidy_title(&clean(&g)));
        return (grand.filter(|g| !g.is_empty()), season);
    }
    let cleaned = parent.map(|p| tidy_title(&clean(&YEAR.replace_all(&p, " "))));
    match cleaned.filter(|p| !p.is_empty()) {
        Some(p) => {
            let (t, s) = split_season(&p);
            (Some(t), s)
        }
        None => (None, None),
    }
}

pub fn parse_anime(path: &Path) -> Option<ParsedAnime> {
    let name = clean(&stem(path));
    let (mut title, mut season, episode) = if let Some(c) = SXXEXX.captures(&name) {
        let start = c.get(0).unwrap().start();
        (
            tidy_title(&name[..start]),
            c[1].parse().ok(),
            c[2].parse().ok(),
        )
    } else if let Some(c) = ONLY_NUM.captures(&name) {
        (String::new(), None, c[1].parse().ok())
    } else if let Some(c) = DASH_EP.captures(&name) {
        let start = c.get(0).unwrap().start();
        (tidy_title(&name[..start]), None, c[1].parse().ok())
    } else if let Some(c) = WORD_EP.captures(&name) {
        let start = c.get(0).unwrap().start();
        (tidy_title(&name[..start]), None, c[1].parse().ok())
    } else if let Some(c) = TRAILING_NUM
        .captures(&name)
        .filter(|c| !YEAR.is_match(&c[1]))
    {
        let start = c.get(0).unwrap().start();
        (tidy_title(&name[..start]), None, c[1].parse().ok())
    } else {
        (tidy_title(&name), None, None)
    };
    if season.is_none() {
        let (t, s) = split_season(&title);
        title = t;
        season = s;
    }
    let (folder, folder_season) = folder_title(path);
    if title.is_empty() {
        title = folder?;
    }
    if season.is_none() {
        season = folder_season;
    }
    let title = tidy_title(&YEAR.replace_all(&title, " "));
    (!title.is_empty()).then_some(ParsedAnime {
        title,
        season,
        episode,
    })
}

pub fn parse_manga(path: &Path) -> Option<ParsedManga> {
    let name = BRACKETS.replace_all(&stem(path), " ").replace('_', " ");
    let name = collapse(&name);
    let chapter = MANGA_CHAPTER
        .captures(&name)
        .and_then(|c| c[1].parse().ok());
    let volume = MANGA_VOLUME.captures(&name).and_then(|c| c[1].parse().ok());
    let mut cut = [MANGA_CHAPTER.find(&name), MANGA_VOLUME.find(&name)]
        .into_iter()
        .flatten()
        .map(|m| m.start())
        .min();
    let mut chapter = chapter;
    if chapter.is_none()
        && volume.is_none()
        && let Some(c) = MANGA_DASH_NUM
            .captures(&name)
            .or_else(|| ONLY_NUM.captures(&name))
            .or_else(|| {
                TRAILING_NUM
                    .captures(&name)
                    .filter(|c| !YEAR.is_match(&c[1]))
            })
    {
        chapter = c[1].parse().ok();
        cut = Some(c.get(0).unwrap().start());
    }
    let own = tidy_title(&name[..cut.unwrap_or(name.len())]);
    let title = if own.is_empty() || (chapter.is_none() && volume.is_none() && path.is_dir()) {
        parent_name(path, 0).map(|p| tidy_title(&BRACKETS.replace_all(&p, " ")))?
    } else {
        own
    };
    let title = tidy_title(&title);
    (!title.is_empty()).then_some(ParsedManga {
        title,
        volume,
        chapter,
    })
}

pub fn series_key(title: &str, season: Option<u32>) -> String {
    let base: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let base = collapse(&base);
    match season {
        Some(n) if n > 1 => format!("{base} s{n}"),
        _ => base,
    }
}
