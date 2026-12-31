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

#[cfg(test)]
mod tests {
    use super::*;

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
