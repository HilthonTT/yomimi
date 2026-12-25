use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{LibraryEntry, ListStatus, MediaDetails, MediaKind};

const DEFAULT_EPISODE_MINUTES: f64 = 24.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KindStats {
    pub titles: u32,
    pub by_status: Vec<(ListStatus, u32)>,
    pub units: f64,
    pub minutes: f64,
    pub mean_score: Option<f64>,
    pub scores: [u32; 10],
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryStats {
    pub anime: KindStats,
    pub manga: KindStats,
    pub genres: Vec<(String, u32)>,
    pub formats: Vec<(String, u32)>,
}

impl LibraryStats {
    pub fn compute(entries: &[(LibraryEntry, Option<MediaDetails>)]) -> Self {
        let mut out = Self::default();
        let mut genres: HashMap<String, u32> = HashMap::new();
        let mut formats: HashMap<String, u32> = HashMap::new();
        let mut score_sum = [0.0f64; 2];
        let mut score_n = [0u32; 2];
        for (e, d) in entries {
            let i = usize::from(e.media.kind == MediaKind::Manga);
            let k = if i == 0 {
                &mut out.anime
            } else {
                &mut out.manga
            };
            k.titles += 1;
            match k.by_status.iter_mut().find(|(s, _)| *s == e.status) {
                Some((_, n)) => *n += 1,
                None => k.by_status.push((e.status, 1)),
            }
            let done = match (e.status, e.media.total_units()) {
                (ListStatus::Completed, Some(total)) => (total as f64).max(e.progress),
                _ => e.progress,
            };
            k.units += done.max(0.0);
            if i == 0 {
                let per = d
                    .as_ref()
                    .and_then(|d| d.duration)
                    .filter(|m| *m > 0)
                    .map_or(DEFAULT_EPISODE_MINUTES, |m| m as f64);
                k.minutes += done.max(0.0) * per;
            }
            if let Some(s) = e.score.filter(|s| *s > 0.0) {
                score_sum[i] += s;
                score_n[i] += 1;
                k.scores[((s.ceil() as usize).clamp(1, 10)) - 1] += 1;
            }
            if e.status != ListStatus::Planning {
                if let Some(d) = d {
                    for g in &d.genres {
                        *genres.entry(g.clone()).or_default() += 1;
                    }
                }
                if let Some(f) = &e.media.format {
                    *formats.entry(f.clone()).or_default() += 1;
                }
            }
        }
        for (i, k) in [&mut out.anime, &mut out.manga].into_iter().enumerate() {
            k.by_status
                .sort_by_key(|(s, _)| ListStatus::ALL.iter().position(|a| a == s));
            k.mean_score = (score_n[i] > 0).then(|| score_sum[i] / score_n[i] as f64);
        }
        let top = |m: HashMap<String, u32>, n: usize| {
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            v.truncate(n);
            v
        };
        out.genres = top(genres, 10);
        out.formats = top(formats, 6);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MediaSummary, Title};

    fn entry(
        id: i64,
        kind: MediaKind,
        status: ListStatus,
        progress: f64,
        total: Option<i64>,
        score: Option<f64>,
    ) -> LibraryEntry {
        LibraryEntry {
            media: MediaSummary {
                id,
                kind,
                title: Title::default(),
                cover: None,
                banner: None,
                color: None,
                episodes: total.filter(|_| kind == MediaKind::Anime),
                chapters: total.filter(|_| kind == MediaKind::Manga),
                status: None,
                format: Some(
                    if kind == MediaKind::Anime {
                        "TV"
                    } else {
                        "MANGA"
                    }
                    .into(),
                ),
                score: None,
                year: None,
            },
            status,
            progress,
            position: None,
            position_unit: None,
            score,
            synced: true,
            updated_at: 0,
        }
    }

    fn details(e: &LibraryEntry, duration: Option<i64>, genres: &[&str]) -> MediaDetails {
        MediaDetails {
            summary: e.media.clone(),
            id_mal: None,
            description: None,
            genres: genres.iter().map(|g| g.to_string()).collect(),
            synonyms: vec![],
            season: None,
            duration,
            volumes: None,
            next_airing_episode: None,
            studios: vec![],
            relations: vec![],
            recommendations: vec![],
            list_entry: None,
        }
    }

    #[test]
    fn counts_units_time_and_genres() {
        let a = entry(
            1,
            MediaKind::Anime,
            ListStatus::Completed,
            10.0,
            Some(12),
            Some(8.5),
        );
        let b = entry(
            2,
            MediaKind::Anime,
            ListStatus::Current,
            3.0,
            None,
            Some(6.0),
        );
        let c = entry(
            3,
            MediaKind::Anime,
            ListStatus::Planning,
            0.0,
            Some(12),
            None,
        );
        let m = entry(4, MediaKind::Manga, ListStatus::Current, 40.0, None, None);
        let rows = vec![
            (a.clone(), Some(details(&a, Some(30), &["Action", "Drama"]))),
            (b.clone(), None),
            (c.clone(), Some(details(&c, Some(24), &["Romance"]))),
            (m.clone(), Some(details(&m, None, &["Drama"]))),
        ];
        let s = LibraryStats::compute(&rows);
        assert_eq!((s.anime.titles, s.anime.units), (3, 15.0));
        assert_eq!(s.anime.minutes, 12.0 * 30.0 + 3.0 * 24.0);
        assert_eq!(s.anime.mean_score, Some(7.25));
        assert_eq!((s.anime.scores[8], s.anime.scores[5]), (1, 1));
        assert_eq!(
            s.anime.by_status,
            vec![
                (ListStatus::Current, 1),
                (ListStatus::Planning, 1),
                (ListStatus::Completed, 1)
            ]
        );
        assert_eq!(
            (s.manga.units, s.manga.minutes, s.manga.mean_score),
            (40.0, 0.0, None)
        );
        assert_eq!(
            s.genres,
            vec![("Drama".to_string(), 2), ("Action".to_string(), 1)]
        );
        assert_eq!(s.formats[0], ("TV".to_string(), 2));
    }
}
