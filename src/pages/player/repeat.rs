//! Repeats a part of the video, for example to listen to a line again.

/// The shortest part, so a double press doesn't get stuck on one place.
const SHORTEST: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Repeat {
    #[default]
    Off,
    /// The start is marked, the end isn't yet.
    From(f64),
    Between(f64, f64),
}

impl Repeat {
    /// Marks the start, then the end, then turns repeating off. The two can come in any order.
    pub(super) fn mark(self, at: f64) -> Self {
        match self {
            Self::Off => Self::From(at),
            Self::From(a) if (at - a).abs() < SHORTEST => Self::Off,
            Self::From(a) => Self::Between(a.min(at), a.max(at)),
            Self::Between(..) => Self::Off,
        }
    }

    /// Where to jump back to when the video is at `position`, if it reached the end of the part.
    pub(super) fn start_over(self, position: f64) -> Option<f64> {
        match self {
            Self::Between(a, b) if position >= b => Some(a),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_a_part_and_repeats_it() {
        let from = Repeat::Off.mark(10.0);
        assert_eq!(from, Repeat::From(10.0));
        assert_eq!(from.start_over(99.0), None);
        let part = from.mark(14.0);
        assert_eq!(part, Repeat::Between(10.0, 14.0));
        assert_eq!(part.start_over(13.9), None);
        assert_eq!(part.start_over(14.0), Some(10.0));
        assert_eq!(part.mark(12.0), Repeat::Off);
        assert_eq!(from.mark(4.0), Repeat::Between(4.0, 10.0));
        assert_eq!(from.mark(10.1), Repeat::Off);
    }
}
