mod qbittorrent;
mod transmission;

#[cfg(test)]
mod tests;

use std::time::Duration;

use yomimi_core::{ClientTorrent, TorrentClient};

pub use qbittorrent::Qbittorrent;
pub use transmission::Transmission;

pub enum Client {
    Qbittorrent(Qbittorrent),
    Transmission(Transmission),
}

/// The info hash of a magnet link as 40 lowercase hex characters, the form torrent clients
/// report. Magnets may also carry it as 32 base32 characters.
pub fn magnet_hash(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let start = lower.find("xt=urn:btih:")? + "xt=urn:btih:".len();
    let hash: String = lower[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    match hash.len() {
        40 if hash.chars().all(|c| c.is_ascii_hexdigit()) => Some(hash),
        32 => {
            let (mut bits, mut count) = (0u64, 0);
            let mut out = String::with_capacity(40);
            for c in hash.chars() {
                let v = match c {
                    'a'..='z' => c as u64 - 'a' as u64,
                    '2'..='7' => c as u64 - '2' as u64 + 26,
                    _ => return None,
                };
                bits = (bits << 5) | v;
                count += 5;
                while count >= 4 {
                    count -= 4;
                    out.push(char::from_digit(((bits >> count) & 0xf) as u32, 16)?);
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn base(url: &str, kind: &str) -> String {
    let url = url.trim();
    let url = if url.is_empty() {
        TorrentClient::default_url(kind)
    } else {
        url
    };
    let url = if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    url.trim_end_matches('/').to_string()
}

impl Client {
    pub fn new(cfg: &TorrentClient) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .cookie_store(true)
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(5))
            .build()?;
        Ok(match cfg.kind.as_str() {
            "qbittorrent" => Self::Qbittorrent(Qbittorrent::new(
                http,
                base(&cfg.url, &cfg.kind),
                &cfg.username,
                &cfg.password,
            )),
            "transmission" => Self::Transmission(Transmission::new(
                http,
                base(&cfg.url, &cfg.kind),
                &cfg.username,
                &cfg.password,
            )),
            other => anyhow::bail!("Unknown torrent client: {other}"),
        })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Qbittorrent(_) => "qBittorrent",
            Self::Transmission(_) => "Transmission",
        }
    }

    pub async fn version(&self) -> anyhow::Result<String> {
        match self {
            Self::Qbittorrent(c) => c.version().await,
            Self::Transmission(c) => c.version().await,
        }
    }

    pub async fn add(
        &self,
        url: &str,
        category: &str,
        save_path: &str,
    ) -> anyhow::Result<Option<String>> {
        match self {
            Self::Qbittorrent(c) => c.add(url, category, save_path).await,
            Self::Transmission(c) => c.add(url, category, save_path).await,
        }
    }

    pub async fn list(&self, category: &str) -> anyhow::Result<Vec<ClientTorrent>> {
        match self {
            Self::Qbittorrent(c) => c.list(category).await,
            Self::Transmission(c) => c.list(category).await,
        }
    }

    pub async fn pause(&self, hash: &str) -> anyhow::Result<()> {
        match self {
            Self::Qbittorrent(c) => c.pause(hash).await,
            Self::Transmission(c) => c
                .call("torrent-stop", serde_json::json!({ "ids": [hash] }))
                .await
                .map(|_| ()),
        }
    }

    pub async fn resume(&self, hash: &str) -> anyhow::Result<()> {
        match self {
            Self::Qbittorrent(c) => c.resume(hash).await,
            Self::Transmission(c) => c
                .call("torrent-start", serde_json::json!({ "ids": [hash] }))
                .await
                .map(|_| ()),
        }
    }

    pub async fn remove(&self, hash: &str, delete_files: bool) -> anyhow::Result<()> {
        match self {
            Self::Qbittorrent(c) => c.remove(hash, delete_files).await,
            Self::Transmission(c) => c
                .call(
                    "torrent-remove",
                    serde_json::json!({ "ids": [hash], "delete-local-data": delete_files }),
                )
                .await
                .map(|_| ()),
        }
    }
}
