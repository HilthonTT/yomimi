//! The sleep timer: pause at the end of the episode or after a number of minutes.

use super::*;

/// When the sleep timer pauses playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sleep {
    EndOfEpisode,
    /// At a `Date.now()` time, set for a number of minutes.
    At {
        deadline: f64,
        minutes: u32,
    },
}

pub(super) const SLEEP_MINUTES: &[u32] = &[15, 30, 45, 60, 90];

/// How the sleep timer stopped playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Slept {
    Paused,
    Ended,
}

/// Kept by [`Player`], so the timer carries on into the next episode.
#[derive(Clone, Copy)]
pub(super) struct SleepTimer(pub(super) RwSignal<Option<Sleep>>);

pub(super) fn sleep_choices() -> Vec<Option<Sleep>> {
    let mut v = vec![None, Some(Sleep::EndOfEpisode)];
    v.extend(SLEEP_MINUTES.iter().map(|m| {
        Some(Sleep::At {
            deadline: 0.0,
            minutes: *m,
        })
    }));
    v
}

pub(super) fn same_choice(a: Option<Sleep>, b: Option<Sleep>) -> bool {
    match (a, b) {
        (Some(Sleep::At { minutes: x, .. }), Some(Sleep::At { minutes: y, .. })) => x == y,
        (a, b) => a == b,
    }
}

pub(super) fn sleep_label(s: Option<Sleep>) -> String {
    match s {
        None => t("player.sleep_off").to_string(),
        Some(Sleep::EndOfEpisode) => t("player.sleep_end").to_string(),
        Some(Sleep::At { minutes, .. }) => tf("player.sleep_minutes", &[&minutes.to_string()]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_start_with_off_and_end_of_episode() {
        let c = sleep_choices();
        assert_eq!(c[0], None);
        assert_eq!(c[1], Some(Sleep::EndOfEpisode));
        assert_eq!(c.len(), 2 + SLEEP_MINUTES.len());
    }

    #[test]
    fn same_choice_ignores_the_deadline() {
        let a = Some(Sleep::At {
            deadline: 1.0,
            minutes: 30,
        });
        let b = Some(Sleep::At {
            deadline: 999.0,
            minutes: 30,
        });
        assert!(same_choice(a, b));
        assert!(!same_choice(
            a,
            Some(Sleep::At {
                deadline: 1.0,
                minutes: 45
            })
        ));
        assert!(!same_choice(a, Some(Sleep::EndOfEpisode)));
        assert!(same_choice(None, None));
    }
}
