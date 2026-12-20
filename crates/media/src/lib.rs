//! Torrent engine, ffmpeg pipeline, MKV subtitle extraction and the local media server.

pub mod book;
pub mod cbz;
pub mod epub;
pub mod http_reader;
pub mod hub;
pub mod imgsize;
pub mod mkv;
#[cfg(test)]
mod mutate;
pub mod novel;
pub mod pages;
pub mod pdf;
pub mod raw;
pub mod server;
pub mod subs;
pub mod torrent;
pub mod transcode;

pub use hub::{Input, MediaHub, Tools};
pub use torrent::TorrentEngine;
