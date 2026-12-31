use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ranges::{ChapterRanges, RangeError};
use crate::{Chapter, ReadingDirection, SourceEntry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Cbz,
    Epub,
    Pdf,
    Raw,
}

impl OutputFormat {
    pub const ALL: [OutputFormat; 4] = [
        OutputFormat::Cbz,
        OutputFormat::Epub,
        OutputFormat::Pdf,
        OutputFormat::Raw,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            OutputFormat::Cbz => "cbz",
            OutputFormat::Epub => "epub",
            OutputFormat::Pdf => "pdf",
            OutputFormat::Raw => "raw",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "epub" => OutputFormat::Epub,
            "pdf" => OutputFormat::Pdf,
            "raw" => OutputFormat::Raw,
            _ => OutputFormat::Cbz,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OutputFormat::Cbz => "CBZ",
            OutputFormat::Epub => "EPUB",
            OutputFormat::Pdf => "PDF",
            OutputFormat::Raw => "Images",
        }
    }

    pub fn extension(self) -> Option<&'static str> {
        match self {
            OutputFormat::Cbz => Some("cbz"),
            OutputFormat::Epub => Some("epub"),
            OutputFormat::Pdf => Some("pdf"),
            OutputFormat::Raw => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    #[default]
    Chapter,
    Bundle,
    Volume,
}

impl Grouping {
    pub fn as_str(self) -> &'static str {
        match self {
            Grouping::Chapter => "chapter",
            Grouping::Bundle => "bundle",
            Grouping::Volume => "volume",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "bundle" => Grouping::Bundle,
            "volume" => Grouping::Volume,
            _ => Grouping::Chapter,
        }
    }
}

pub const MAX_CHAPTER_CONCURRENCY: u8 = 5;
pub const MAX_PAGE_CONCURRENCY: u8 = 10;
pub const MAX_RETRIES: u8 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadSettings {
    pub format: OutputFormat,
    pub direction: ReadingDirection,
    pub grouping: Grouping,
    pub volume_ranges: String,
    pub chapter_template: String,
    pub bundle_template: String,
    pub volume_template: String,
    pub skip_existing: bool,
    pub series_folder: bool,
    pub chapter_concurrency: u8,
    pub page_concurrency: u8,
    pub retries: u8,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Cbz,
            direction: ReadingDirection::Rtl,
            grouping: Grouping::Chapter,
            volume_ranges: String::new(),
            chapter_template: "{series} - Ch {number}".into(),
            bundle_template: "{series} - {range}".into(),
            volume_template: "{series} Vol. {volume}".into(),
            skip_existing: true,
            series_folder: true,
            chapter_concurrency: 3,
            page_concurrency: 6,
            retries: 3,
        }
    }
}

impl DownloadSettings {
    pub fn template(&self, kind: Grouping) -> &str {
        let (t, fallback) = match kind {
            Grouping::Chapter => (&self.chapter_template, "{series} - Ch {number}"),
            Grouping::Bundle => (&self.bundle_template, "{series} - {range}"),
            Grouping::Volume => (&self.volume_template, "{series} Vol. {volume}"),
        };
        if t.trim().is_empty() { fallback } else { t }
    }

    pub fn clamped(mut self) -> Self {
        self.chapter_concurrency = self.chapter_concurrency.clamp(1, MAX_CHAPTER_CONCURRENCY);
        self.page_concurrency = self.page_concurrency.clamp(1, MAX_PAGE_CONCURRENCY);
        self.retries = self.retries.min(MAX_RETRIES);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MangaDexSettings {
    pub languages: String,
    pub data_saver: bool,
}

impl Default for MangaDexSettings {
    fn default() -> Self {
        Self {
            languages: "en".into(),
            data_saver: false,
        }
    }
}

impl MangaDexSettings {
    pub fn language_list(&self) -> Vec<String> {
        self.languages
            .split(',')
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobItem {
    pub chapter_id: String,
    pub number: f64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

impl From<&Chapter> for JobItem {
    fn from(c: &Chapter) -> Self {
        Self {
            chapter_id: c.id.clone(),
            number: c.number,
            title: c.title.clone().filter(|t| !t.trim().is_empty()),
            group: c.group.clone().filter(|g| !g.trim().is_empty()),
            volume: c.volume.clone().filter(|v| !v.trim().is_empty()),
            language: c.language.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedJob {
    pub kind: Grouping,
    pub volume: Option<String>,
    pub items: Vec<JobItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchRequest {
    pub source_id: String,
    pub entry_id: String,
    pub series: String,
    #[serde(default)]
    pub media_id: Option<i64>,
    #[serde(default)]
    pub chapter_ids: Vec<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    pub options: DownloadSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedUrl {
    pub source_id: String,
    pub source_name: String,
    pub entry: SourceEntry,
    #[serde(default)]
    pub chapter_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadPreview {
    pub source_id: String,
    pub source_name: String,
    #[serde(default)]
    pub credit: Option<String>,
    /// The chapters are text, which can only be saved as EPUB.
    #[serde(default)]
    pub novel: bool,
    pub chapters: Vec<Chapter>,
}

pub fn num_str(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn padded_number(n: f64) -> String {
    let s = num_str(n);
    match s.split_once('.') {
        Some((int, frac)) => format!("{int:0>4}.{frac}"),
        None => format!("{s:0>4}"),
    }
}

fn padded_volume(v: &str) -> String {
    match v.trim().parse::<u32>() {
        Ok(n) => format!("{n:02}"),
        Err(_) => v.trim().to_string(),
    }
}

pub fn range_label(numbers: &[f64]) -> String {
    let lo = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !lo.is_finite() {
        return String::new();
    }
    if lo == hi {
        num_str(lo)
    } else {
        format!("{}-{}", num_str(lo), num_str(hi))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplateVars {
    pub series: String,
    pub number: Option<f64>,
    pub title: Option<String>,
    pub group: Option<String>,
    pub volume: Option<String>,
    pub range: String,
}

impl TemplateVars {
    pub fn for_job(series: &str, kind: Grouping, volume: Option<&str>, items: &[JobItem]) -> Self {
        let numbers: Vec<f64> = items.iter().map(|i| i.number).collect();
        let first = items.first();
        let mut groups: Vec<&str> = items.iter().filter_map(|i| i.group.as_deref()).collect();
        groups.dedup();
        Self {
            series: series.to_string(),
            number: first.map(|i| i.number),
            title: match kind {
                Grouping::Chapter => first.and_then(|i| i.title.clone()),
                _ => None,
            },
            group: (groups.len() == 1).then(|| groups[0].to_string()),
            volume: volume
                .map(str::to_string)
                .or_else(|| first.and_then(|i| i.volume.clone())),
            range: range_label(&numbers),
        }
    }
}

pub fn render_template(template: &str, v: &TemplateVars) -> String {
    let number = v.number.map(padded_number).unwrap_or_default();
    let volume = v.volume.as_deref().map(padded_volume).unwrap_or_default();
    let out = template
        .replace("{series}", v.series.trim())
        .replace("{number}", &number)
        .replace("{title}", v.title.as_deref().unwrap_or("").trim())
        .replace("{group}", v.group.as_deref().unwrap_or("").trim())
        .replace("{volume}", &volume)
        .replace("{range}", &v.range);
    tidy(&out)
}

fn tidy(s: &str) -> String {
    let mut out = s.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let before = out.clone();
        for empty in ["()", "[]", "{}", "( )", "[ ]"] {
            out = out.replace(empty, "");
        }
        out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        out = out.replace(" - - ", " - ");
        out = out
            .trim_matches(|c: char| c == '-' || c == '_' || c.is_whitespace())
            .to_string();
        if out == before {
            return out;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadedChapter {
    pub number: f64,
    pub source_id: String,
    pub chapter_id: String,
}

impl DownloadedChapter {
    /// Whether this is the given chapter, maybe from another source. Chapters without a number all
    /// have number 0, so those have to be the very same one.
    pub fn is(&self, number: f64, source_id: &str, chapter_id: &str) -> bool {
        self.number == number
            && (number != 0.0 || (self.source_id == source_id && self.chapter_id == chapter_id))
    }
}

/// The most characters in a file or folder name, without its number or extension.
const MAX_NAME: usize = 120;
/// The most bytes. File systems on Linux stop at 255, and a number and extension are added.
const MAX_NAME_BYTES: usize = 220;

/// The start of `s` that's at most `chars` characters and `bytes` bytes long.
fn cut(s: &str, chars: usize, bytes: usize) -> &str {
    let end = s
        .char_indices()
        .take(chars)
        .map(|(i, c)| i + c.len_utf8())
        .take_while(|end| *end <= bytes)
        .last();
    &s[..end.unwrap_or(0)]
}

fn too_long(s: &str) -> bool {
    s.chars().count() > MAX_NAME || s.len() > MAX_NAME_BYTES
}

/// `s` as the name of a file or folder on any system.
pub fn safe_name(s: &str) -> String {
    clean_name(s, MAX_NAME_BYTES)
}

/// `s` as the name of a folder inside an archive, where only the characters count.
pub fn archive_name(s: &str) -> String {
    clean_name(s, usize::MAX)
}

fn clean_name(s: &str, bytes: usize) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    let ext = trimmed
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()));
    let mut out = match ext {
        Some(ext) if trimmed.chars().count() > MAX_NAME || trimmed.len() > bytes => {
            let stem = cut(trimmed, MAX_NAME - ext.len() - 1, bytes - ext.len() - 1);
            format!("{}.{ext}", stem.trim_end().trim_end_matches('.').trim_end())
        }
        _ => cut(trimmed, MAX_NAME, bytes)
            .trim_end()
            .trim_end_matches('.')
            .trim_end()
            .to_string(),
    };
    if out.is_empty() {
        out = "untitled".into();
    }
    // Windows keeps these names for devices, whatever comes after the first dot.
    let base = out.split('.').next().unwrap_or(&out).trim_end();
    let device = base.to_ascii_uppercase();
    let numbered = device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"))
        .is_some_and(|n| n.len() == 1 && ("1"..="9").contains(&n));
    if numbered || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        out.insert(base.len(), '_');
    }
    out
}

pub fn output_name(options: &DownloadSettings, kind: Grouping, vars: &TemplateVars) -> String {
    let template = options.template(kind);
    let mut vars = vars.clone();
    // Cutting the end off a long name could cut the chapter number, so the title and series give way.
    let mut stem = render_template(template, &vars);
    while too_long(&stem) {
        // At least one character. When only the bytes are over, each character has up to four.
        let over = stem
            .chars()
            .count()
            .saturating_sub(MAX_NAME)
            .max(stem.len().saturating_sub(MAX_NAME_BYTES).div_ceil(4));
        let long_title =
            vars.title.as_ref().is_some_and(|t| !t.is_empty()) && template.contains("{title}");
        let field = if long_title {
            vars.title.get_or_insert_default()
        } else {
            &mut vars.series
        };
        let keep = field.chars().count().saturating_sub(over);
        if field.is_empty() || (!long_title && keep == 0) {
            break;
        }
        *field = field
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end()
            .to_string();
        stem = render_template(template, &vars);
    }
    let stem = safe_name(&stem);
    match options.format.extension() {
        Some(ext) => format!("{stem}.{ext}"),
        None => stem,
    }
}

/// `name`, numbered like "Name (2).cbz" while `taken` says another file has it.
pub fn unique_name(name: String, format: OutputFormat, taken: impl Fn(&str) -> bool) -> String {
    let ext = format
        .extension()
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let stem = name.strip_suffix(&ext).unwrap_or(&name).to_string();
    let mut unique = name;
    let mut n = 2;
    while taken(&unique) {
        unique = format!("{stem} ({n}){ext}");
        n += 1;
    }
    unique
}

pub fn dedupe_chapters(chapters: &[Chapter], group: Option<&str>) -> Vec<Chapter> {
    let mut by_number: BTreeMap<String, Chapter> = BTreeMap::new();
    let mut order: Vec<String> = vec![];
    for c in chapters {
        let key = match c.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(title) if c.number == 0.0 => format!("0:{}", title.to_lowercase()),
            None if c.number == 0.0 => format!("0#{}", c.id),
            _ => c.number.to_bits().to_string(),
        };
        match by_number.get(&key) {
            None => {
                order.push(key.clone());
                by_number.insert(key, c.clone());
            }
            Some(existing) => {
                let wanted = group.is_some_and(|g| c.group.as_deref() == Some(g));
                let has = group.is_some_and(|g| existing.group.as_deref() == Some(g));
                if wanted && !has {
                    by_number.insert(key, c.clone());
                }
            }
        }
    }
    let mut out: Vec<Chapter> = order
        .into_iter()
        .filter_map(|k| by_number.remove(&k))
        .collect();
    out.sort_by(|a, b| a.number.total_cmp(&b.number));
    out
}

pub fn select_chapters(
    chapters: &[Chapter],
    ranges: &ChapterRanges,
    language: Option<&str>,
    group: Option<&str>,
) -> Vec<Chapter> {
    let filtered: Vec<Chapter> = chapters
        .iter()
        .filter(|c| {
            language.is_none_or(|l| l.is_empty() || c.language.as_deref().is_none_or(|cl| cl == l))
        })
        .filter(|c| ranges.contains(c.number))
        .cloned()
        .collect();
    dedupe_chapters(&filtered, group.filter(|g| !g.is_empty()))
}

fn volume_key(v: &str) -> (u8, f64, String) {
    match v.trim().parse::<f64>() {
        Ok(n) => (0, n, String::new()),
        Err(_) => (1, 0.0, v.to_string()),
    }
}

pub fn plan_jobs(
    chapters: &[Chapter],
    grouping: Grouping,
    volume_ranges: &str,
) -> Result<Vec<PlannedJob>, RangeError> {
    let mut sorted: Vec<&Chapter> = chapters.iter().collect();
    sorted.sort_by(|a, b| a.number.total_cmp(&b.number));
    let single = |c: &Chapter| PlannedJob {
        kind: Grouping::Chapter,
        volume: None,
        items: vec![JobItem::from(c)],
    };
    Ok(match grouping {
        Grouping::Chapter => sorted.into_iter().map(single).collect(),
        Grouping::Bundle if sorted.is_empty() => vec![],
        Grouping::Bundle => vec![PlannedJob {
            kind: Grouping::Bundle,
            volume: None,
            items: sorted.into_iter().map(JobItem::from).collect(),
        }],
        Grouping::Volume if !volume_ranges.trim().is_empty() => {
            let groups = crate::ranges::parse_volume_groups(volume_ranges)?;
            let mut jobs: Vec<PlannedJob> = groups
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let items: Vec<JobItem> = sorted
                        .iter()
                        .filter(|c| r.contains(c.number))
                        .map(|c| JobItem::from(*c))
                        .collect();
                    (!items.is_empty()).then(|| PlannedJob {
                        kind: Grouping::Volume,
                        volume: Some((i + 1).to_string()),
                        items,
                    })
                })
                .collect();
            jobs.extend(
                sorted
                    .iter()
                    .filter(|c| !groups.iter().any(|r| r.contains(c.number)))
                    .map(|c| single(c)),
            );
            jobs
        }
        Grouping::Volume => {
            let mut volumes: Vec<(String, Vec<JobItem>)> = vec![];
            let mut loose = vec![];
            for c in sorted {
                match c.volume.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                    Some(v) => match volumes.iter_mut().find(|(k, _)| k == v) {
                        Some((_, items)) => items.push(JobItem::from(c)),
                        None => volumes.push((v.to_string(), vec![JobItem::from(c)])),
                    },
                    None => loose.push(single(c)),
                }
            }
            volumes.sort_by(|a, b| {
                let (ka, kb) = (volume_key(&a.0), volume_key(&b.0));
                ka.0.cmp(&kb.0)
                    .then(ka.1.total_cmp(&kb.1))
                    .then(ka.2.cmp(&kb.2))
            });
            volumes
                .into_iter()
                .map(|(v, items)| PlannedJob {
                    kind: Grouping::Volume,
                    volume: Some(v),
                    items,
                })
                .chain(loose)
                .collect()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ranges::parse_ranges;

    #[test]
    fn device_names_are_changed() {
        assert_eq!(safe_name("Aux"), "Aux_");
        assert_eq!(safe_name("con.cbz"), "con_.cbz");
        assert_eq!(safe_name("COM1"), "COM1_");
        assert_eq!(safe_name("Comet"), "Comet");
        assert_eq!(safe_name("Console Wars"), "Console Wars");
    }

    fn ch(id: &str, n: f64, vol: Option<&str>, group: Option<&str>) -> Chapter {
        Chapter {
            id: id.into(),
            number: n,
            title: None,
            volume: vol.map(Into::into),
            group: group.map(Into::into),
            date: None,
            language: Some("en".into()),
        }
    }

    #[test]
    fn templates_render_and_pad() {
        let v = TemplateVars {
            series: "Dr. Stone".into(),
            number: Some(7.0),
            ..Default::default()
        };
        assert_eq!(
            render_template("{series} - Ch {number}", &v),
            "Dr. Stone - Ch 0007"
        );
        let v = TemplateVars {
            series: "A".into(),
            number: Some(10.5),
            ..Default::default()
        };
        assert_eq!(
            render_template("{series} - Ch {number}", &v),
            "A - Ch 0010.5"
        );
        let v = TemplateVars {
            series: "A".into(),
            volume: Some("3".into()),
            ..Default::default()
        };
        assert_eq!(render_template("{series} Vol. {volume}", &v), "A Vol. 03");
        let v = TemplateVars {
            series: "A".into(),
            range: "1-10".into(),
            ..Default::default()
        };
        assert_eq!(render_template("{series} - {range}", &v), "A - 1-10");
    }

    #[test]
    fn empty_placeholders_are_tidied() {
        let v = TemplateVars {
            series: "A".into(),
            number: Some(1.0),
            ..Default::default()
        };
        assert_eq!(
            render_template("{series} - Ch {number} - {title} [{group}]", &v),
            "A - Ch 0001"
        );
    }

    #[test]
    fn output_names_are_safe() {
        let o = DownloadSettings::default();
        let v = TemplateVars {
            series: "What?/Why".into(),
            number: Some(1.0),
            ..Default::default()
        };
        assert_eq!(
            output_name(&o, Grouping::Chapter, &v),
            "What__Why - Ch 0001.cbz"
        );
        let o = DownloadSettings {
            format: OutputFormat::Raw,
            ..Default::default()
        };
        assert_eq!(
            output_name(&o, Grouping::Chapter, &v),
            "What__Why - Ch 0001"
        );
    }

    #[test]
    fn long_names_keep_their_number() {
        let o = DownloadSettings {
            chapter_template: "{series} - {title} - Ch {number}".into(),
            ..Default::default()
        };
        let v = TemplateVars {
            series: "S".repeat(100),
            title: Some("T".repeat(300)),
            number: Some(12.0),
            ..Default::default()
        };
        let name = output_name(&o, Grouping::Chapter, &v);
        assert!(
            name.starts_with(&"S".repeat(100)) && name.ends_with(" - Ch 0012.cbz"),
            "{name}"
        );
        let v = TemplateVars {
            series: "S".repeat(300),
            ..v
        };
        let name = output_name(&o, Grouping::Chapter, &v);
        assert_eq!(name, format!("{} - Ch 0012.cbz", "S".repeat(110)));
        let o = DownloadSettings {
            chapter_template: "x".repeat(200),
            ..o
        };
        assert_eq!(output_name(&o, Grouping::Chapter, &v).len(), 124);
    }

    #[test]
    fn long_names_fit_in_bytes_too() {
        let title = "転生したらスライムだった件".repeat(20);
        let name = safe_name(&title);
        assert!(
            name.len() <= MAX_NAME_BYTES && title.starts_with(&name) && name.chars().count() > 70,
            "{name}"
        );
        assert_eq!(archive_name(&title).chars().count(), MAX_NAME);
        assert!(safe_name(&format!("{title}.mkv")).ends_with(".mkv"));
        let v = TemplateVars {
            series: title,
            number: Some(12.0),
            ..Default::default()
        };
        let o = DownloadSettings {
            chapter_template: "{series} - Ch {number}".into(),
            ..Default::default()
        };
        let name = output_name(&o, Grouping::Chapter, &v);
        assert!(
            name.len() <= MAX_NAME_BYTES + 4 && name.ends_with(" - Ch 0012.cbz"),
            "{name}"
        );
    }

    #[test]
    fn names_in_a_batch_are_unique() {
        let mut used = std::collections::HashSet::new();
        let mut name = |n: &str, f| {
            let name = unique_name(n.to_string(), f, |n| used.contains(&n.to_lowercase()));
            used.insert(name.to_lowercase());
            name
        };
        assert_eq!(
            name("A - Ch 0000.cbz", OutputFormat::Cbz),
            "A - Ch 0000.cbz"
        );
        assert_eq!(
            name("A - Ch 0000.cbz", OutputFormat::Cbz),
            "A - Ch 0000 (2).cbz"
        );
        assert_eq!(
            name("a - ch 0000.cbz", OutputFormat::Cbz),
            "a - ch 0000 (3).cbz"
        );
        assert_eq!(name("A - Ch 0010.5", OutputFormat::Raw), "A - Ch 0010.5");
        assert_eq!(
            name("A - Ch 0010.5", OutputFormat::Raw),
            "A - Ch 0010.5 (2)"
        );
    }

    #[test]
    fn job_vars() {
        let items: Vec<JobItem> = [
            ch("a", 3.0, Some("1"), Some("G")),
            ch("b", 1.0, Some("1"), Some("G")),
        ]
        .iter()
        .map(JobItem::from)
        .collect();
        let v = TemplateVars::for_job("S", Grouping::Bundle, None, &items);
        assert_eq!(v.range, "1-3");
        assert_eq!(v.group.as_deref(), Some("G"));
        assert_eq!(v.volume.as_deref(), Some("1"));
    }

    #[test]
    fn dedupe_prefers_group() {
        let list = vec![
            ch("a", 1.0, None, Some("X")),
            ch("b", 1.0, None, Some("Y")),
            ch("c", 2.0, None, Some("X")),
        ];
        let out = dedupe_chapters(&list, Some("Y"));
        assert_eq!(
            out.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["b", "c"]
        );
        let out = dedupe_chapters(&list, None);
        assert_eq!(
            out.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "c"]
        );
    }

    #[test]
    fn dedupe_keeps_unnumbered_chapters_apart() {
        let mut list = vec![
            ch("a", 0.0, None, Some("X")),
            ch("b", 0.0, None, Some("X")),
            ch("c", 0.0, None, Some("Y")),
        ];
        list[0].title = Some("Spring story".into());
        list[1].title = Some("Summer story".into());
        list[2].title = Some("spring story".into());
        let out = dedupe_chapters(&list, Some("Y"));
        assert_eq!(
            out.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["c", "b"]
        );
        let untitled = vec![ch("d", 0.0, None, None), ch("e", 0.0, None, None)];
        assert_eq!(dedupe_chapters(&untitled, None).len(), 2);
    }

    #[test]
    fn select_by_range_and_language() {
        let mut list = vec![
            ch("a", 1.0, None, None),
            ch("b", 2.0, None, None),
            ch("c", 10.5, None, None),
        ];
        list[1].language = Some("fr".into());
        let out = select_chapters(&list, &parse_ranges("1-11").unwrap(), Some("en"), None);
        assert_eq!(
            out.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "c"]
        );
    }

    #[test]
    fn plans_chapters_bundles_and_volumes() {
        let list = vec![
            ch("c3", 3.0, Some("2"), None),
            ch("c1", 1.0, Some("1"), None),
            ch("c2", 2.0, Some("1"), None),
            ch("c4", 4.0, None, None),
            ch("c10", 10.0, Some("10"), None),
        ];
        let jobs = plan_jobs(&list, Grouping::Chapter, "").unwrap();
        assert_eq!(jobs.len(), 5);
        assert_eq!(jobs[0].items[0].chapter_id, "c1");

        let jobs = plan_jobs(&list, Grouping::Bundle, "").unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].items.iter().map(|i| i.number).collect::<Vec<_>>(),
            [1.0, 2.0, 3.0, 4.0, 10.0]
        );

        let jobs = plan_jobs(&list, Grouping::Volume, "").unwrap();
        let shape: Vec<(Grouping, Option<String>, usize)> = jobs
            .iter()
            .map(|j| (j.kind, j.volume.clone(), j.items.len()))
            .collect();
        assert_eq!(
            shape,
            vec![
                (Grouping::Volume, Some("1".into()), 2),
                (Grouping::Volume, Some("2".into()), 1),
                (Grouping::Volume, Some("10".into()), 1),
                (Grouping::Chapter, None, 1),
            ]
        );

        let jobs = plan_jobs(&list, Grouping::Volume, "1-2/3-4").unwrap();
        assert_eq!(jobs.len(), 3);
        assert_eq!(jobs[1].volume.as_deref(), Some("2"));
        assert_eq!(jobs[1].items.len(), 2);
        assert_eq!((jobs[2].kind, jobs[2].items.len()), (Grouping::Chapter, 1));
        assert!(plan_jobs(&list, Grouping::Volume, "1-2/x").is_err());
    }

    #[test]
    fn old_settings_load_with_defaults() {
        let s: DownloadSettings = serde_json::from_str(r#"{"format":"pdf"}"#).unwrap();
        assert_eq!(s.format, OutputFormat::Pdf);
        assert_eq!(s.page_concurrency, 6);
        assert!(s.skip_existing && s.series_folder);
        let c = DownloadSettings {
            chapter_concurrency: 50,
            page_concurrency: 0,
            retries: 99,
            ..Default::default()
        }
        .clamped();
        assert_eq!(
            (c.chapter_concurrency, c.page_concurrency, c.retries),
            (5, 1, 10)
        );
    }
}
