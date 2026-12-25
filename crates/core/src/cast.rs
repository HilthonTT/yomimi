//! Playing on a TV with Google Cast.

use serde::{Deserialize, Serialize};

use crate::PlaybackSession;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastDevice {
    pub id: String,
    pub name: String,
    pub model: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastState {
    Loading,
    Playing,
    Paused,
    /// Played to the end. The TV is still connected.
    Finished,
    /// The TV couldn't play it. It's still connected.
    Failed,
    /// No longer connected.
    Ended,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastStatus {
    pub device: CastDevice,
    /// The playback session on the TV.
    pub session: String,
    pub state: CastState,
    pub position: f64,
    pub volume: f64,
    pub muted: bool,
}

impl CastStatus {
    pub fn connected(&self) -> bool {
        self.state != CastState::Ended
    }

    /// Something is on the TV, or about to be.
    pub fn active(&self) -> bool {
        matches!(
            self.state,
            CastState::Loading | CastState::Playing | CastState::Paused
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastRequest {
    pub session: String,
    pub device: CastDevice,
    pub position: f64,
    pub audio: usize,
    pub track: Option<u64>,
    /// Seconds the subtitles are shown later.
    pub delay: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CastAction {
    Play,
    Pause,
    Seek { to: f64 },
    Volume { level: f64 },
    Mute { on: bool },
    Audio { index: usize },
    Subtitles { track: Option<u64>, delay: f64 },
}

/// What is on the TV, for a window that was reloaded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastNow {
    pub status: CastStatus,
    pub session: PlaybackSession,
    /// What was asked for, with the audio and subtitles chosen since.
    pub request: CastRequest,
}
