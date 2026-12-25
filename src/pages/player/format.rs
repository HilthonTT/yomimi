//! Small formatting and subtitle helpers for the player.

use super::*;

pub(super) const SPEEDS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

pub(super) fn fmt_speed(s: f64) -> String {
    format!("{}×", (s * 100.0).round() / 100.0)
}

pub(super) fn fmt_delay(d: f64) -> String {
    if d.abs() < 0.05 {
        "0.0s".into()
    } else {
        format!("{d:+.1}s")
    }
}

pub(super) fn subs_content(header: &str, events: &[String]) -> String {
    let mut s = String::with_capacity(header.len() + events.len() * 80);
    s.push_str(header);
    for e in events {
        s.push_str(e);
        s.push('\n');
    }
    s
}

pub(super) fn track_label(tr: &SubtitleTrack) -> String {
    let label = [tr.title.clone(), tr.language.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    if label.is_empty() {
        tf("player.track_n", &[&tr.id.to_string()])
    } else {
        label
    }
}

pub(super) fn pick_default_track(tracks: &[SubtitleTrack]) -> Option<u64> {
    let eng = |t: &&SubtitleTrack| t.language.as_deref().is_some_and(|l| l.starts_with("en"));
    tracks
        .iter()
        .find(|t| t.default && !t.forced)
        .or_else(|| tracks.iter().find(|t| eng(t) && !t.forced))
        .or(tracks.first())
        .map(|t| t.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: u64, lang: Option<&str>, default: bool, forced: bool) -> SubtitleTrack {
        SubtitleTrack {
            id,
            codec: "S_TEXT/ASS".into(),
            language: lang.map(Into::into),
            title: None,
            default,
            forced,
        }
    }

    #[test]
    fn formats_speed_and_delay() {
        assert_eq!(fmt_speed(1.0), "1×");
        assert_eq!(fmt_speed(1.25), "1.25×");
        assert_eq!(fmt_delay(0.0), "0.0s");
        assert_eq!(fmt_delay(-0.04), "0.0s");
        assert_eq!(fmt_delay(0.5), "+0.5s");
        assert_eq!(fmt_delay(-1.25), "-1.2s");
    }

    #[test]
    fn joins_subtitle_events() {
        assert_eq!(
            subs_content("[Events]\n", &["a".into(), "b".into()]),
            "[Events]\na\nb\n"
        );
    }

    #[test]
    fn picks_the_default_track() {
        assert_eq!(pick_default_track(&[]), None);
        let signs = track(1, Some("eng"), true, true);
        let jpn = track(2, Some("jpn"), false, false);
        let eng = track(3, Some("eng"), false, false);
        assert_eq!(
            pick_default_track(&[signs.clone(), jpn.clone(), eng.clone()]),
            Some(3),
            "English over forced signs"
        );
        assert_eq!(
            pick_default_track(&[jpn.clone(), track(4, None, true, false)]),
            Some(4),
            "the default flag wins"
        );
        assert_eq!(
            pick_default_track(&[jpn, signs]),
            Some(2),
            "otherwise the first track"
        );
    }
}
