//! Plays videos on a TV with Google Cast (Chromecast, Google TV and TVs with Cast built in).
//!
//! [`discover`] finds the devices, [`Client`] talks to one, and [`run`] keeps a video going on it:
//! the device fetches the same ffmpeg stream the player in the app uses, from [`server`].

mod client;
mod control;
mod proto;
mod server;
mod vtt;

#[cfg(test)]
mod tests;

use std::net::SocketAddr;
use std::time::Duration;

use bytes::Bytes;
use futures::stream::BoxStream;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use yomimi_core::CastDevice;

pub use client::{Client, Event};
pub use control::{Command, Item, run};

/// Where the video and subtitles of a playback session come from.
#[async_trait::async_trait]
pub trait Source: Send + Sync + 'static {
    /// Where playback really starts for a seek to `t`.
    async fn seek_start(&self, session: &str, t: f64) -> f64;
    /// The video from `t` on, as fragmented MP4.
    async fn video(
        &self,
        session: &str,
        t: f64,
        audio: usize,
    ) -> anyhow::Result<BoxStream<'static, std::io::Result<Bytes>>>;
    /// The ASS lines of a track read so far, and whether that's all of them.
    fn subtitles(&self, session: &str, track: u64) -> Option<(Vec<String>, bool)>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub device: CastDevice,
    pub addr: SocketAddr,
}

/// Looks for devices that can show video on the local network.
pub async fn discover(wait: Duration) -> anyhow::Result<Vec<Found>> {
    const SERVICE: &str = "_googlecast._tcp.local.";
    let daemon = ServiceDaemon::new()?;
    let events = daemon.browse(SERVICE)?;
    let mut found: Vec<Found> = vec![];
    let search = async {
        while let Ok(e) = events.recv_async().await {
            let ServiceEvent::ServiceResolved(s) = e else {
                continue;
            };
            let text = |key| s.get_property_val_str(key).unwrap_or_default().to_string();
            // The first bit of "ca" says it has a screen. Speakers and speaker groups don't.
            if text("ca").parse::<u32>().is_ok_and(|ca| ca & 1 == 0) {
                continue;
            }
            let Some(ip) = s.get_addresses_v4().into_iter().min() else {
                continue;
            };
            let id = Some(text("id"))
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| s.fullname.clone());
            let name = Some(text("fn"))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| ip.to_string());
            let one = Found {
                device: CastDevice {
                    id,
                    name,
                    model: text("md"),
                },
                addr: SocketAddr::from((ip, s.port)),
            };
            found.retain(|f| f.device.id != one.device.id);
            found.push(one);
        }
    };
    let _ = tokio::time::timeout(wait, search).await;
    let _ = daemon.shutdown();
    found.sort_by_key(|f| f.device.name.to_lowercase());
    Ok(found)
}
