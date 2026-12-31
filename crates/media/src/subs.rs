//! Subtitle state shared between the MKV reader (writer) and the player (reader).

use std::collections::{HashMap, HashSet};
use std::sync::RwLock;

use yomimi_core::{SubtitleSnapshot, SubtitleTrack};

pub const EVENTS_FORMAT: &str =
    "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";

const DEFAULT_HEADER: &str = "[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 0
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,72,&H00FFFFFF,&H000000FF,&H00000000,&H64000000,0,0,0,0,100,100,0,0,1,3.5,1.5,2,120,120,60,1
";

#[derive(Default)]
struct Track {
    info: Option<SubtitleTrack>,
    header: String,
    events: Vec<String>,
    seen: HashSet<String>,
}

#[derive(Default)]
pub struct SubtitleStore {
    inner: RwLock<Inner>,
}

#[derive(Default)]
struct Inner {
    order: Vec<u64>,
    tracks: HashMap<u64, Track>,
    fonts: Vec<(String, std::sync::Arc<Vec<u8>>)>,
    complete: bool,
}

impl SubtitleStore {
    pub fn add_track(&self, info: SubtitleTrack, header: String) {
        let mut inner = self.inner.write().unwrap();
        if !inner.order.contains(&info.id) {
            inner.order.push(info.id);
        }
        let t = inner.tracks.entry(info.id).or_default();
        t.header = normalize_header(&header);
        t.info = Some(info);
    }

    /// `key` dedups blocks that appear twice (e.g. re-read after a seek).
    pub fn push_event(&self, track: u64, key: String, line: String) {
        let mut inner = self.inner.write().unwrap();
        if let Some(t) = inner.tracks.get_mut(&track)
            && t.seen.insert(key)
        {
            t.events.push(line);
        }
    }

    pub fn add_font(&self, name: String, data: Vec<u8>) {
        let mut inner = self.inner.write().unwrap();
        if !inner.fonts.iter().any(|(n, _)| *n == name) {
            inner.fonts.push((name, std::sync::Arc::new(data)));
        }
    }

    pub fn font(&self, name: &str) -> Option<std::sync::Arc<Vec<u8>>> {
        let inner = self.inner.read().unwrap();
        inner
            .fonts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.clone())
    }

    pub fn set_complete(&self) {
        self.inner.write().unwrap().complete = true;
    }

    pub fn has_tracks(&self) -> bool {
        !self.inner.read().unwrap().order.is_empty()
    }

    pub fn snapshot(&self, track: Option<u64>, cursor: usize) -> SubtitleSnapshot {
        let inner = self.inner.read().unwrap();
        let tracks: Vec<SubtitleTrack> = inner
            .order
            .iter()
            .filter_map(|id| inner.tracks.get(id)?.info.clone())
            .collect();
        let selected = track.and_then(|id| inner.tracks.get(&id));
        let events = selected
            .map(|t| t.events.iter().skip(cursor).cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        SubtitleSnapshot {
            tracks,
            fonts: inner.fonts.iter().map(|(n, _)| n.clone()).collect(),
            header: selected.map(|t| t.header.clone()),
            cursor: cursor + events.len(),
            events,
            complete: inner.complete,
        }
    }
}

/// Ensures the header ends with an `[Events]` section and its `Format:` line, and
/// drops any events that came with it (they are delivered separately).
pub fn normalize_header(h: &str) -> String {
    let h = h.trim_start_matches('\u{feff}');
    let head = match h.find("[Events]") {
        Some(i) => &h[..i],
        None => h,
    };
    let mut out = head.trim_end().replace("\r\n", "\n");
    out.push_str("\n\n[Events]\n");
    out.push_str(EVENTS_FORMAT);
    out.push('\n');
    out
}

pub fn default_header() -> String {
    normalize_header(DEFAULT_HEADER)
}

pub fn ass_time(ms: i64) -> String {
    let ms = ms.max(0);
    let cs = (ms / 10) % 100;
    let s = (ms / 1000) % 60;
    let m = (ms / 60_000) % 60;
    let h = ms / 3_600_000;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

/// Converts a Matroska ASS block (`ReadOrder,Layer,Style,Name,MarginL,MarginR,MarginV,Effect,Text`)
/// into a `Dialogue:` line. Returns (read_order, line).
pub fn mkv_ass_block(data: &str, start_ms: i64, dur_ms: i64) -> Option<(String, String)> {
    let mut parts = data.splitn(9, ',');
    let read_order = parts.next()?.trim().to_string();
    let rest: Vec<&str> = parts.collect();
    if rest.len() != 8 {
        return None;
    }
    let line = format!(
        "Dialogue: {},{},{},{}",
        rest[0],
        ass_time(start_ms),
        ass_time(start_ms + dur_ms),
        rest[1..].join(",")
    );
    Some((read_order, line))
}

/// Converts plain/SRT-style text (with `<i>`, `<b>`, `<u>` tags) into ASS text.
pub fn text_to_ass(text: &str) -> String {
    let mut s = text.trim().replace("\r\n", "\n").replace('\n', "\\N");
    for (from, to) in [
        ("<i>", "{\\i1}"),
        ("</i>", "{\\i0}"),
        ("<b>", "{\\b1}"),
        ("</b>", "{\\b0}"),
        ("<u>", "{\\u1}"),
        ("</u>", "{\\u0}"),
    ] {
        s = s.replace(from, to).replace(&from.to_uppercase(), to);
    }
    // Drop any other tags such as <font color=...>, but not the "<" in "I <3 you".
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        let tag = after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '/');
        // WebVTT has times in tags too: <00:00:01.000>.
        let time = !after.starts_with(|c: char| c.is_ascii_digit())
            || after.split('>').next().is_some_and(|t| t.contains(':'));
        rest = match after.split_once('>') {
            Some((_, after)) if tag && time => after,
            _ => {
                out.push('<');
                after
            }
        };
    }
    out.push_str(rest);
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ]
    .into_iter()
    .fold(out, |s, (from, to)| s.replace(from, to))
}

pub fn text_dialogue(text: &str, start_ms: i64, end_ms: i64) -> String {
    format!(
        "Dialogue: 0,{},{},Default,,0,0,0,,{}",
        ass_time(start_ms),
        ass_time(end_ms),
        text_to_ass(text)
    )
}

fn parse_srt_time(s: &str) -> Option<i64> {
    let s = s.trim().replace(',', ".");
    let (hms, frac) = s.split_once('.').unwrap_or((&s, "0"));
    let mut it = hms.split(':').rev();
    let sec: i64 = it.next()?.parse().ok()?;
    let min: i64 = it.next().unwrap_or("0").parse().ok()?;
    let hour: i64 = it.next().unwrap_or("0").parse().ok()?;
    let frac = format!("{:0<3}", frac.chars().take(3).collect::<String>());
    Some(((hour * 60 + min) * 60 + sec) * 1000 + frac.parse::<i64>().ok()?)
}

/// Converts an SRT or WebVTT file into a complete ASS script.
pub fn srt_to_ass(src: &str) -> String {
    let mut out = default_header();
    // Some files have spaces in the empty lines between subtitles.
    let src: Vec<&str> = src.lines().map(str::trim_end).collect();
    for block in src.split(|l| l.is_empty()) {
        let mut lines = block.iter().copied().skip_while(|l| !l.contains("-->"));
        let Some(timing) = lines.next() else { continue };
        let Some((a, b)) = timing.split_once("-->") else {
            continue;
        };
        let b = b.split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (parse_srt_time(a), parse_srt_time(b)) else {
            continue;
        };
        let text: Vec<&str> = lines.collect();
        out.push_str(&text_dialogue(&text.join("\n"), start, end));
        out.push('\n');
    }
    out
}

/// Splits a full ASS script into (header, dialogue lines).
pub fn split_ass(src: &str) -> (String, Vec<String>) {
    let events = src
        .lines()
        .filter(|l| l.starts_with("Dialogue:"))
        .map(String::from)
        .collect();
    (normalize_header(src), events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(ass_time(3_723_450), "1:02:03.45");
        assert_eq!(parse_srt_time("00:01:02,500"), Some(62_500));
        assert_eq!(parse_srt_time("01:02.5"), Some(62_500));
        assert_eq!(parse_srt_time("00:00:01,12é"), None);
    }

    #[test]
    fn mkv_block_to_dialogue() {
        let (ro, line) = mkv_ass_block("12,0,Default,,0,0,0,,Hello, world", 1_000, 2_500).unwrap();
        assert_eq!(ro, "12");
        assert_eq!(
            line,
            "Dialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello, world"
        );
    }

    #[test]
    fn srt_conversion() {
        let ass = srt_to_ass(
            "1\r\n00:00:01,000 --> 00:00:02,000\r\n<i>Hi</i>\r\nthere\r\n\r\n2\n00:00:03,000 --> 00:00:04,000 align:start\n<font color=\"red\">Bye</font>\n",
        );
        assert!(ass.contains("[Events]\nFormat: Layer"));
        assert!(
            ass.contains(
                "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\i1}Hi{\\i0}\\Nthere"
            )
        );
        assert!(ass.contains(",,Bye"));
    }

    #[test]
    fn srt_keeps_hearts_and_splits_on_blank_lines() {
        assert_eq!(
            text_to_ass("I <3 you <i>so</i> much"),
            "I <3 you {\\i1}so{\\i0} much"
        );
        assert_eq!(text_to_ass("a < b > c"), "a < b > c");
        assert_eq!(
            text_to_ass("<c.yellow>Hi</c> <00:00:01.000>there &lt;3 &amp;c"),
            "Hi there <3 &c"
        );
        let ass = srt_to_ass(
            "1\n00:00:01,000 --> 00:00:02,000\nOne\n \n2\n00:00:03,000 --> 00:00:04,000\nTwo\n",
        );
        assert!(ass.contains(",,One\n") && ass.contains(",,Two\n"), "{ass}");
    }

    #[test]
    fn header_normalized() {
        let h = normalize_header(
            "[Script Info]\r\nTitle: x\r\n\r\n[Events]\r\nFormat: Layer, Start\r\nDialogue: 0,...",
        );
        assert!(h.ends_with(&format!("[Events]\n{EVENTS_FORMAT}\n")));
        assert!(!h.contains("Dialogue"));
    }

    #[test]
    fn store_cursor() {
        let s = SubtitleStore::default();
        let info = SubtitleTrack {
            id: 3,
            codec: "ass".into(),
            language: None,
            title: None,
            default: true,
            forced: false,
        };
        s.add_track(info, "[Script Info]".into());
        s.push_event(3, "1".into(), "Dialogue: a".into());
        s.push_event(3, "1".into(), "Dialogue: a".into());
        s.push_event(3, "2".into(), "Dialogue: b".into());
        let snap = s.snapshot(Some(3), 1);
        assert_eq!(snap.events, vec!["Dialogue: b"]);
        assert_eq!(snap.cursor, 2);
        assert_eq!(snap.tracks.len(), 1);
    }
}
