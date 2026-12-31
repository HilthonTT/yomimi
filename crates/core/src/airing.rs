use serde::{Deserialize, Serialize};

use crate::MediaSummary;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiringEpisode {
    pub media: MediaSummary,
    pub episode: i64,
    pub airing_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiringStatus {
    pub media_id: i64,
    pub latest_aired: Option<i64>,
    pub next_episode: Option<i64>,
    pub next_airing_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehindEntry {
    pub media: MediaSummary,
    pub progress: f64,
    pub latest_aired: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoRule {
    pub id: i64,
    pub media_id: i64,
    pub enabled: bool,
    pub from_episode: i64,
    pub resolution: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub source_id: Option<String>,
    pub delay_minutes: u32,
}

impl Default for AutoRule {
    fn default() -> Self {
        Self {
            id: 0,
            media_id: 0,
            enabled: true,
            from_episode: 1,
            resolution: "1080".into(),
            include: vec![],
            exclude: vec![],
            source_id: None,
            delay_minutes: 0,
        }
    }
}

impl AutoRule {
    pub fn accepts(&self, title: &str, resolution: Option<&str>) -> bool {
        let lower = title.to_lowercase();
        let res_ok = self.resolution.is_empty()
            || resolution.is_some_and(|r| r.trim_end_matches('p') == self.resolution)
            || lower.contains(&format!("{}p", self.resolution))
            // "1920x1080", "4K"
            || crate::parse_release(title)
                .resolution
                .is_some_and(|r| r.to_string() == self.resolution);
        res_ok
            && self
                .include
                .iter()
                .all(|w| w.trim().is_empty() || lower.contains(&w.trim().to_lowercase()))
            && !self
                .exclude
                .iter()
                .any(|w| !w.trim().is_empty() && lower.contains(&w.trim().to_lowercase()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoRuleView {
    pub rule: AutoRule,
    pub media: Option<MediaSummary>,
    pub last_episode: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoHistory {
    pub media_id: i64,
    pub episode: f64,
    pub title: String,
    pub at: i64,
    pub error: Option<String>,
}

/// 20261231T173000Z, how calendar files write a Unix time.
fn calendar_time(unix: i64) -> String {
    let (days, secs) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    // Days to a date, from Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Lines longer than 75 bytes go on in the next one, after a space.
fn fold_line(line: &str, out: &mut String) {
    let mut width = 0;
    for c in line.chars() {
        if width + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// Episodes as an iCalendar file (RFC 5545), for calendar apps. `name` is the text of an episode.
pub fn calendar_file(
    episodes: &[AiringEpisode],
    now: i64,
    name: impl Fn(&AiringEpisode) -> String,
) -> String {
    let mut out = String::new();
    let mut line = |l: &str| fold_line(l, &mut out);
    line("BEGIN:VCALENDAR");
    line("VERSION:2.0");
    line("PRODID:-//yomimi//Schedule//EN");
    for e in episodes {
        let text = name(e)
            .replace('\\', "\\\\")
            .replace(';', "\\;")
            .replace(',', "\\,")
            .replace(['\r', '\n'], " ");
        line("BEGIN:VEVENT");
        // The same episode keeps its id, so importing again updates it instead of adding another.
        line(&format!("UID:{}-{}@yomimi", e.media.id, e.episode));
        line(&format!("DTSTAMP:{}", calendar_time(now)));
        line(&format!("DTSTART:{}", calendar_time(e.airing_at)));
        line("DURATION:PT30M");
        line(&format!("SUMMARY:{text}"));
        line(&format!("URL:https://anilist.co/anime/{}", e.media.id));
        line("END:VEVENT");
    }
    line("END:VCALENDAR");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_calendar_files() {
        let media = MediaSummary {
            id: 7,
            kind: crate::MediaKind::Anime,
            title: Default::default(),
            cover: None,
            banner: None,
            color: None,
            episodes: None,
            chapters: None,
            status: None,
            format: None,
            score: None,
            year: None,
        };
        let e = AiringEpisode {
            media,
            episode: 3,
            airing_at: 1_798_738_200,
        };
        let long = "é".repeat(60);
        let file = calendar_file(&[e], 0, |e| format!("A, b; c\\d {} {long}", e.episode));
        assert!(file.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        assert!(file.contains(
            "\r\nUID:7-3@yomimi\r\nDTSTAMP:19700101T000000Z\r\nDTSTART:20261231T173000Z\r\n"
        ));
        assert!(file.contains("SUMMARY:A\\, b\\; c\\\\d 3 é"));
        assert!(file.split("\r\n").all(|l| l.len() <= 75));
        assert!(file.replace("\r\n ", "").contains(&long));
        assert!(file.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));
    }

    #[test]
    fn rule_filters() {
        let r = AutoRule {
            include: vec!["SubsPlease".into()],
            exclude: vec!["batch".into()],
            ..Default::default()
        };
        assert!(r.accepts("[SubsPlease] Show - 05 (1080p) [ABC].mkv", None));
        assert!(!r.accepts("[SubsPlease] Show - 05 (720p).mkv", None));
        assert!(r.accepts("[SubsPlease] Show - 05", Some("1080")));
        assert!(!r.accepts("[Other] Show - 05 (1080p)", None));
        assert!(!r.accepts("[SubsPlease] Show (01-12) (1080p) Batch", None));
        assert!(r.accepts("[SubsPlease] Show - 05 (1920x1080)", None));
        assert!(!r.accepts("[SubsPlease] Show - 05 (1280x720)", None));
        let any = AutoRule {
            resolution: String::new(),
            ..Default::default()
        };
        assert!(any.accepts("Show 05 480p", None));
    }
}
