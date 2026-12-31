use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct RangeError(pub String);

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RangeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f64,
    pub end: Option<f64>,
}

impl Span {
    pub fn contains(&self, n: f64) -> bool {
        n >= self.start && self.end.is_none_or(|e| n <= e)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChapterRanges {
    All,
    Spans(Vec<Span>),
}

impl ChapterRanges {
    pub fn contains(&self, n: f64) -> bool {
        match self {
            ChapterRanges::All => true,
            ChapterRanges::Spans(spans) => spans.iter().any(|s| s.contains(n)),
        }
    }

    pub fn is_all(&self) -> bool {
        matches!(self, ChapterRanges::All)
    }
}

fn number(s: &str, whole: &str) -> Result<f64, RangeError> {
    let t = s.trim();
    if t.is_empty() {
        return Err(RangeError(format!(
            "\"{whole}\" is missing a chapter number"
        )));
    }
    if !t.chars().all(|c| c.is_ascii_digit() || c == '.') || t.starts_with('.') || t.ends_with('.')
    {
        return Err(RangeError(format!("\"{t}\" is not a chapter number")));
    }
    t.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| RangeError(format!("\"{t}\" is not a chapter number")))
}

pub fn parse_ranges(input: &str) -> Result<ChapterRanges, RangeError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(RangeError("Enter chapters, for example 1-10 or all".into()));
    }
    if s.eq_ignore_ascii_case("all") || s == "*" {
        return Ok(ChapterRanges::All);
    }
    let mut spans = vec![];
    for part in s.split(',') {
        let p = part.trim();
        if p.is_empty() {
            return Err(RangeError(
                "There is an empty item between two commas".into(),
            ));
        }
        if p.eq_ignore_ascii_case("all") {
            return Ok(ChapterRanges::All);
        }
        // Ranges copied from a page often have a longer dash.
        let p = &p.replace(['–', '—', '~'], "-");
        let span = match p.split_once('-') {
            None => {
                let n = number(p, p)?;
                Span {
                    start: n,
                    end: Some(n),
                }
            }
            Some((a, b)) => {
                if b.contains('-') {
                    return Err(RangeError(format!("\"{p}\" has more than one dash")));
                }
                let start = number(a, p)?;
                if b.trim().is_empty() {
                    Span { start, end: None }
                } else {
                    let end = number(b, p)?;
                    if end < start {
                        return Err(RangeError(format!("\"{p}\" ends before it starts")));
                    }
                    Span {
                        start,
                        end: Some(end),
                    }
                }
            }
        };
        spans.push(span);
    }
    Ok(ChapterRanges::Spans(spans))
}

pub fn parse_volume_groups(input: &str) -> Result<Vec<ChapterRanges>, RangeError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(RangeError(
            "Enter volume ranges, for example 1-7/8-16".into(),
        ));
    }
    s.split('/')
        .enumerate()
        .map(|(i, part)| {
            let r = parse_ranges(part).map_err(|e| RangeError(format!("Volume {}: {e}", i + 1)))?;
            if r.is_all() {
                return Err(RangeError(format!(
                    "Volume {}: use chapter numbers, not all",
                    i + 1
                )));
            }
            Ok(r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_matches_everything() {
        for s in ["all", "ALL", " all ", "*"] {
            let r = parse_ranges(s).unwrap();
            assert!(
                r.contains(0.0) && r.contains(1.5) && r.contains(9999.0),
                "{s}"
            );
        }
    }

    #[test]
    fn single_number() {
        let r = parse_ranges("1").unwrap();
        assert!(r.contains(1.0));
        assert!(!r.contains(1.5));
        assert!(!r.contains(2.0));
    }

    #[test]
    fn lists_and_ranges() {
        let r = parse_ranges("1,3,5-10").unwrap();
        for n in [1.0, 3.0, 5.0, 7.0, 10.0] {
            assert!(r.contains(n), "{n}");
        }
        for n in [2.0, 4.0, 4.9, 10.1, 11.0] {
            assert!(!r.contains(n), "{n}");
        }
    }

    #[test]
    fn spaces_are_ignored() {
        let r = parse_ranges("  1 , 3 ,  5 - 10 ").unwrap();
        assert!(r.contains(1.0) && r.contains(3.0) && r.contains(6.0));
        assert!(!r.contains(2.0));
    }

    #[test]
    fn other_dashes() {
        for s in ["5–10", "5 — 10", "5~10"] {
            let r = parse_ranges(s).unwrap();
            assert!(
                r.contains(5.0) && r.contains(10.0) && !r.contains(11.0),
                "{s}"
            );
        }
    }

    #[test]
    fn open_ended() {
        let r = parse_ranges("1000-").unwrap();
        assert!(r.contains(1000.0) && r.contains(1000.5) && r.contains(5000.0));
        assert!(!r.contains(999.9));
    }

    #[test]
    fn decimals_fall_inside_ranges() {
        let r = parse_ranges("10-11").unwrap();
        assert!(r.contains(10.5));
        assert!(r.contains(10.0) && r.contains(11.0));
        assert!(!r.contains(11.5));
        let r = parse_ranges("10.5").unwrap();
        assert!(r.contains(10.5) && !r.contains(10.0));
        let r = parse_ranges("2.5-4").unwrap();
        assert!(r.contains(3.0) && !r.contains(2.0));
    }

    #[test]
    fn zero_is_a_chapter() {
        assert!(parse_ranges("0").unwrap().contains(0.0));
        assert!(parse_ranges("0-2").unwrap().contains(0.0));
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "", "   ", "abc", "1-a", "a-1", "1--2", "-5", "1,,2", "1,", "5-3", "1-2-3", "1.2.3",
            ".5", "5.", "1e3", "inf", "NaN", "1 2",
        ] {
            assert!(parse_ranges(s).is_err(), "{s:?} should be rejected");
        }
    }

    #[test]
    fn errors_are_readable() {
        assert_eq!(
            parse_ranges("5-3").unwrap_err().to_string(),
            "\"5-3\" ends before it starts"
        );
        assert_eq!(
            parse_ranges("x").unwrap_err().to_string(),
            "\"x\" is not a chapter number"
        );
        assert!(
            parse_ranges("1,,2")
                .unwrap_err()
                .to_string()
                .contains("empty")
        );
    }

    #[test]
    fn volume_groups() {
        let v = parse_volume_groups("1-7/8-16").unwrap();
        assert_eq!(v.len(), 2);
        assert!(v[0].contains(7.0) && !v[0].contains(8.0));
        assert!(v[1].contains(8.0) && v[1].contains(16.0) && !v[1].contains(17.0));
        let v = parse_volume_groups(" 1-3 / 4,5 / 6- ").unwrap();
        assert_eq!(v.len(), 3);
        assert!(v[1].contains(5.0) && v[2].contains(100.0));
    }

    #[test]
    fn volume_group_errors_name_the_volume() {
        let e = parse_volume_groups("1-7/x").unwrap_err().to_string();
        assert!(e.starts_with("Volume 2:"), "{e}");
        assert!(parse_volume_groups("1-7//8").is_err());
        assert!(parse_volume_groups("all").is_err());
        assert!(parse_volume_groups("").is_err());
    }
}
