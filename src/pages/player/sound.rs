//! The volume and speed, kept from one episode to the next. They belong to this device, so they
//! aren't in Settings, which other devices share.

use super::*;

const SOUND: &str = "yomimi.sound";
const SPEED: &str = "yomimi.speed";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sound {
    pub volume: f64,
    pub muted: bool,
}

impl Sound {
    fn parse(saved: &str) -> Option<Self> {
        let (volume, muted) = saved.split_once(' ')?;
        let volume = volume.parse::<f64>().ok().filter(|v| v.is_finite())?;
        Some(Self {
            volume: volume.clamp(0.0, 1.0),
            muted: muted == "muted",
        })
    }

    fn text(self) -> String {
        let muted = if self.muted { "muted" } else { "on" };
        format!("{:.2} {muted}", self.volume)
    }

    pub(super) fn saved() -> Self {
        let storage = window().local_storage().ok().flatten();
        storage
            .and_then(|s| s.get_item(SOUND).ok().flatten())
            .and_then(|s| Self::parse(&s))
            .unwrap_or(Self {
                volume: 1.0,
                muted: false,
            })
    }

    pub(super) fn save(self) {
        if let Ok(Some(s)) = window().local_storage() {
            let _ = s.set_item(SOUND, &self.text());
        }
    }
}

/// The speed is only kept until the app closes. Everything playing fast days later would be odd.
pub(super) fn saved_speed() -> f64 {
    let storage = window().session_storage().ok().flatten();
    storage
        .and_then(|s| s.get_item(SPEED).ok().flatten())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|s| (0.25..=3.0).contains(s))
        .unwrap_or(1.0)
}

pub(super) fn save_speed(speed: f64) {
    if let Ok(Some(s)) = window().session_storage() {
        let _ = s.set_item(SPEED, &speed.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_round_trips() {
        let s = Sound {
            volume: 0.35,
            muted: true,
        };
        assert_eq!(Sound::parse(&s.text()), Some(s));
        assert_eq!(Sound::parse("7 on").unwrap().volume, 1.0);
        assert_eq!(Sound::parse("NaN on"), None);
        assert_eq!(Sound::parse(""), None);
    }
}
