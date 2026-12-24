//! Types shared by the backend and the WASM frontend. Keep this crate free of
//! native-only dependencies so the IPC stays type-checked on both sides.

pub mod airing;
pub mod ass;
pub mod cast;
pub mod download;
pub mod local;
pub mod media;
pub mod player;
pub mod ranges;
pub mod release;
pub mod settings;
pub mod shortcuts;
pub mod stats;
pub mod source;

pub use airing::*;
pub use ass::*;
pub use cast::*;
pub use download::*;
pub use local::*;
pub use media::*;
pub use player::*;
pub use ranges::*;
pub use release::*;
pub use settings::*;
pub use shortcuts::*;
pub use stats::*;
pub use source::*;
