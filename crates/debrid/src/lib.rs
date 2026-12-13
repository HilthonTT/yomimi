mod alldebrid;
mod realdebrid;
mod torbox;

#[cfg(test)]
mod tests;

use std::time::Duration;

use anyhow::bail;
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridTorrent};

pub use alldebrid::AllDebrid;
pub use realdebrid::RealDebrid;
pub use torbox::TorBox;

pub enum Debrid {
    RealDebrid(RealDebrid),
    TorBox(TorBox),
    AllDebrid(AllDebrid),
}

const RETRIES: u32 = 3;

pub fn provider_name(id: &str) -> &'static str {
    match id {
        "realdebrid" => realdebrid::SERVICE,
        "torbox" => torbox::SERVICE,
        "alldebrid" => alldebrid::SERVICE,
        _ => "debrid",
    }
}

fn http() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("yomimi")
        .build()?)
}

fn unreachable(e: reqwest::Error, service: &str) -> anyhow::Error {
    if e.is_timeout() {
        anyhow::anyhow!("{service} took too long to answer. Check your internet connection and try again.")
    } else {
        anyhow::anyhow!("Couldn't reach {service}. Check your internet connection and try again.")
    }
}

fn retry_after(res: &reqwest::Response, attempt: u32) -> Duration {
    res.headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| Duration::from_secs(s.min(10)))
        .unwrap_or(Duration::from_secs(u64::from(attempt)))
}

async fn send(req: reqwest::RequestBuilder, service: &str) -> anyhow::Result<reqwest::Response> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let Some(next) = req.try_clone() else {
            return req.send().await.map_err(|e| unreachable(e, service));
        };
        let res = next.send().await.map_err(|e| unreachable(e, service))?;
        if res.status() != reqwest::StatusCode::TOO_MANY_REQUESTS || attempt >= RETRIES {
            return Ok(res);
        }
        tokio::time::sleep(retry_after(&res, attempt)).await;
    }
}

async fn body(res: reqwest::Response, service: &str) -> anyhow::Result<(reqwest::StatusCode, Value)> {
    let status = res.status();
    let text = res.text().await.map_err(|_| anyhow::anyhow!("The connection to {service} dropped. Try again."))?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

async fn json(res: reqwest::Response, service: &str) -> anyhow::Result<Value> {
    let (status, v) = body(res, service).await?;
    check(status, v, service)
}

fn check(status: reqwest::StatusCode, v: Value, service: &str) -> anyhow::Result<Value> {
    if status.as_u16() == 401 {
        bail!("{service} rejected the API key.");
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        bail!("{service} is getting too many requests right now. Wait a minute and try again.");
    }
    if !status.is_success() {
        let msg = v["error"]["message"]
            .as_str()
            .or(v["error"].as_str())
            .or(v["detail"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("HTTP {status}"));
        bail!("{service}: {msg}");
    }
    Ok(v)
}

impl Debrid {
    pub fn new(provider: &str, key: &str) -> anyhow::Result<Self> {
        Self::with_base(provider, key, None)
    }

    pub fn with_base(provider: &str, key: &str, base: Option<&str>) -> anyhow::Result<Self> {
        if key.trim().is_empty() {
            bail!("Add your {} API key in Settings first.", provider_name(provider));
        }
        let http = http()?;
        let key = key.trim().to_string();
        Ok(match provider {
            "realdebrid" => Self::RealDebrid(RealDebrid::new(http, key, base)),
            "torbox" => Self::TorBox(TorBox::new(http, key, base)),
            "alldebrid" => Self::AllDebrid(AllDebrid::new(http, key, base)),
            other => bail!("Unknown debrid service: {other}"),
        })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::RealDebrid(_) => realdebrid::SERVICE,
            Self::TorBox(_) => torbox::SERVICE,
            Self::AllDebrid(_) => alldebrid::SERVICE,
        }
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        match self {
            Self::RealDebrid(c) => c.account().await,
            Self::TorBox(c) => c.account().await,
            Self::AllDebrid(c) => c.account().await,
        }
    }

    pub async fn add_magnet(&self, magnet: &str) -> anyhow::Result<String> {
        if !magnet.starts_with("magnet:") {
            bail!("Only magnet links can be sent to {}.", self.name());
        }
        match self {
            Self::RealDebrid(c) => c.add(magnet).await,
            Self::TorBox(c) => c.add(magnet).await,
            Self::AllDebrid(c) => c.add(magnet).await,
        }
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        match self {
            Self::RealDebrid(c) => c.info(id).await,
            Self::TorBox(c) => c.info(id).await,
            Self::AllDebrid(c) => c.info(id).await,
        }
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        match self {
            Self::RealDebrid(c) => c.list().await,
            Self::TorBox(c) => c.list().await,
            Self::AllDebrid(c) => c.list().await,
        }
    }

    pub async fn link(&self, torrent: &DebridTorrent, file_id: &str) -> anyhow::Result<String> {
        let Some(file) = torrent.files.iter().find(|f| f.id == file_id) else {
            bail!("That file isn't in the torrent.");
        };
        match self {
            Self::RealDebrid(c) => c.unrestrict(file.link.as_deref().unwrap_or("")).await,
            Self::TorBox(c) => c.link(&torrent.id, file_id).await,
            Self::AllDebrid(c) => c.unlock(file.link.as_deref().unwrap_or("")).await,
        }
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        match self {
            Self::RealDebrid(c) => c.delete(id).await,
            Self::TorBox(c) => c.delete(id).await,
            Self::AllDebrid(c) => c.delete(id).await,
        }
    }
}
