//! WebVTT, the only text subtitles the device's player reads.

use std::collections::HashSet;
use std::fmt::Write;

use yomimi_core::{AssLine, placed_are_signs};

fn time(s: f64) -> String {
    let ms = (s.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// When the last of these lines ends, in seconds.
pub fn last_end(events: &[String]) -> f64 {
    events
        .iter()
        .filter_map(|e| AssLine::parse(e))
        .map(|l| l.end)
        .fold(0.0, f64::max)
}

/// The text of ASS lines, for a video that starts `offset` seconds into them.
pub fn from_ass(events: &[String], offset: f64) -> String {
    let mut lines: Vec<AssLine> = events.iter().filter_map(|e| AssLine::parse(e)).collect();
    if placed_are_signs(&lines) {
        lines.retain(|l| !l.placed);
    }
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = String::from("WEBVTT\n");
    // Some tracks layer copies of a line for effects.
    let mut seen = HashSet::new();
    for l in &lines {
        let (start, end) = (time(l.start - offset), time(l.end - offset));
        if l.end <= offset || start == end || !seen.insert((start.clone(), end.clone(), &l.text)) {
            continue;
        }
        let text = l
            .text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let _ = write!(out, "\n{start} --> {end}\n{text}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_lines_still_to_come() {
        let ev = |start: &str, end: &str, text: &str| {
            format!("Dialogue: 0,{start},{end},Default,,0,0,0,,{text}")
        };
        let events = [
            ev("0:00:01.00", "0:00:02.00", "gone"),
            ev("1:01:05.50", "1:01:07.00", r"{\i1}Tom & <Jerry>\Nrun"),
            ev("0:00:09.00", "0:00:12.00", "now"),
            ev("0:00:09.00", "0:00:12.00", "now"),
            ev("0:00:20.00", "0:00:21.00", r"{\pos(1,2)}SHOP"),
        ];
        assert_eq!(
            from_ass(&events, 10.0),
            "WEBVTT\n\n00:00:00.000 --> 00:00:02.000\nnow\n\n01:00:55.500 --> 01:00:57.000\nTom &amp; &lt;Jerry&gt;\nrun\n"
        );
        assert_eq!(last_end(&events), 3667.0);
        assert_eq!(from_ass(&[], 0.0), "WEBVTT\n");
    }
}
