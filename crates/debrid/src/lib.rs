mod alldebrid;
mod debridlink;
mod premiumize;
mod realdebrid;
mod torbox;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::time::Duration;

use anyhow::bail;
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridTorrent};

pub use alldebrid::AllDebrid;
pub use debridlink::DebridLink;
pub use premiumize::Premiumize;
pub use realdebrid::RealDebrid;
pub use torbox::TorBox;

pub enum Debrid {
    RealDebrid(RealDebrid),
    TorBox(TorBox),
    AllDebrid(AllDebrid),
    Premiumize(Premiumize),
    DebridLink(DebridLink),
}

const RETRIES: u32 = 3;

pub fn provider_name(id: &str) -> &'static str {
    match id {
        "realdebrid" => realdebrid::SERVICE,
        "torbox" => torbox::SERVICE,
        "alldebrid" => alldebrid::SERVICE,
        "premiumize" => premiumize::SERVICE,
        "debridlink" => debridlink::SERVICE,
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
        anyhow::anyhow!(
            "{service} took too long to answer. Check your internet connection and try again."
        )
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

async fn body(
    res: reqwest::Response,
    service: &str,
) -> anyhow::Result<(reqwest::StatusCode, Value)> {
    let status = res.status();
    let text = res
        .text()
        .await
        .map_err(|_| anyhow::anyhow!("The connection to {service} dropped. Try again."))?;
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
            bail!(
                "Add your {} API key in Settings first.",
                provider_name(provider)
            );
        }
        let http = http()?;
        let key = key.trim().to_string();
        Ok(match provider {
            "realdebrid" => Self::RealDebrid(RealDebrid::new(http, key, base)),
            "torbox" => Self::TorBox(TorBox::new(http, key, base)),
            "alldebrid" => Self::AllDebrid(AllDebrid::new(http, key, base)),
            "premiumize" => Self::Premiumize(Premiumize::new(http, key, base)),
            "debridlink" => Self::DebridLink(DebridLink::new(http, key, base)),
            other => bail!("Unknown debrid service: {other}"),
        })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::RealDebrid(_) => realdebrid::SERVICE,
            Self::TorBox(_) => torbox::SERVICE,
            Self::AllDebrid(_) => alldebrid::SERVICE,
            Self::Premiumize(_) => premiumize::SERVICE,
            Self::DebridLink(_) => debridlink::SERVICE,
        }
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        match self {
            Self::RealDebrid(c) => c.account().await,
            Self::TorBox(c) => c.account().await,
            Self::AllDebrid(c) => c.account().await,
            Self::Premiumize(c) => c.account().await,
            Self::DebridLink(c) => c.account().await,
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
            Self::Premiumize(c) => c.add(magnet).await,
            Self::DebridLink(c) => c.add(magnet).await,
        }
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        match self {
            Self::RealDebrid(c) => c.info(id).await,
            Self::TorBox(c) => c.info(id).await,
            Self::AllDebrid(c) => c.info(id).await,
            Self::Premiumize(c) => c.info(id).await,
            Self::DebridLink(c) => c.info(id).await,
        }
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        match self {
            Self::RealDebrid(c) => c.list().await,
            Self::TorBox(c) => c.list().await,
            Self::AllDebrid(c) => c.list().await,
            Self::Premiumize(c) => c.list().await,
            Self::DebridLink(c) => c.list().await,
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
            Self::Premiumize(_) | Self::DebridLink(_) => match &file.link {
                Some(l) => Ok(l.clone()),
                None => bail!("{} hasn't finished this file yet.", self.name()),
            },
        }
    }

    pub fn checks_cache(&self) -> bool {
        matches!(self, Self::TorBox(_) | Self::Premiumize(_))
    }

    pub async fn cached(&self, magnets: &[String]) -> anyhow::Result<HashSet<String>> {
        match self {
            Self::TorBox(c) => c.cached(magnets).await,
            Self::Premiumize(c) => c.cached(magnets).await,
            _ => Ok(HashSet::new()),
        }
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        match self {
            Self::RealDebrid(c) => c.delete(id).await,
            Self::TorBox(c) => c.delete(id).await,
            Self::AllDebrid(c) => c.delete(id).await,
            Self::Premiumize(c) => c.delete(id).await,
            Self::DebridLink(c) => c.delete(id).await,
        }
    }
}

pub(crate) fn date(unix: i64) -> String {
    let z = unix.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn info_hash(magnet: &str) -> Option<String> {
    let start = magnet.find("xt=urn:btih:")? + "xt=urn:btih:".len();
    let raw = magnet[start..].split('&').next()?;
    match raw.len() {
        40 if raw.chars().all(|c| c.is_ascii_hexdigit()) => Some(raw.to_ascii_lowercase()),
        32 => {
            let mut bits = 0u64;
            let mut count = 0;
            let mut out = String::with_capacity(40);
            for c in raw.chars() {
                let v = match c.to_ascii_uppercase() {
                    c @ 'A'..='Z' => c as u64 - 'A' as u64,
                    c @ '2'..='7' => c as u64 - '2' as u64 + 26,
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
