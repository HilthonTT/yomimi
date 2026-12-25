use yomimi_core::MediaSummary;

use crate::series_key;

fn bigrams(s: &str) -> Vec<(char, char)> {
    let chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    chars.windows(2).map(|w| (w[0], w[1])).collect()
}

pub fn similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (series_key(a, None), series_key(b, None));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let (x, mut y) = (bigrams(&a), bigrams(&b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    let total = x.len() + y.len();
    let mut hits = 0;
    for g in &x {
        if let Some(i) = y.iter().position(|h| h == g) {
            y.swap_remove(i);
            hits += 1;
        }
    }
    2.0 * hits as f64 / total as f64
}

pub fn best_match(
    query: &str,
    season: Option<u32>,
    candidates: &[MediaSummary],
    synonyms: &[Vec<String>],
) -> Option<(i64, f64)> {
    let wanted = match season {
        Some(n) if n > 1 => format!("{query} season {n}"),
        _ => query.to_string(),
    };
    candidates
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut names: Vec<&str> = [&m.title.romaji, &m.title.english, &m.title.native]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            if let Some(syn) = synonyms.get(i) {
                names.extend(syn.iter().map(String::as_str));
            }
            let score = names
                .iter()
                .map(|n| {
                    similarity(&wanted, n).max(if season.is_none_or(|s| s <= 1) {
                        similarity(query, n)
                    } else {
                        0.0
                    })
                })
                .fold(0.0, f64::max);
            let rank_bonus = if i == 0 { 0.05 } else { 0.0 };
            (m.id, score + rank_bonus)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, s)| *s >= 0.55)
}
