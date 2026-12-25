use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use serde::Deserialize;
use yomimi_core::Dns;

pub fn endpoint(dns: &Dns) -> Option<String> {
    match dns.provider.as_str() {
        "cloudflare" => Some("https://1.1.1.1/dns-query".into()),
        "google" => Some("https://dns.google/resolve".into()),
        "adguard" => Some("https://dns.adguard-dns.com/resolve".into()),
        "custom" => {
            let url = dns.custom.trim();
            url.starts_with("https://").then(|| url.to_string())
        }
        _ => None,
    }
}

#[derive(Deserialize)]
struct Answer {
    #[serde(rename = "type")]
    kind: u16,
    data: String,
    #[serde(rename = "TTL", default)]
    ttl: u64,
}

#[derive(Deserialize)]
struct Reply {
    #[serde(rename = "Status", default)]
    status: u32,
    #[serde(rename = "Answer", default)]
    answer: Vec<Answer>,
}

type Cache = Arc<Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>>;

#[derive(Clone)]
pub struct DohResolver {
    client: reqwest::Client,
    endpoint: String,
    cache: Cache,
}

impl DohResolver {
    pub fn new(endpoint: String) -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("yomimi/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(5))
            .build()?;
        Ok(Self {
            client,
            endpoint,
            cache: Arc::default(),
        })
    }

    async fn query(&self, host: &str, kind: &str) -> anyhow::Result<(Vec<IpAddr>, u64)> {
        let reply: Reply = self
            .client
            .get(&self.endpoint)
            .query(&[("name", host), ("type", kind)])
            .header(reqwest::header::ACCEPT, "application/dns-json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        if reply.status != 0 && reply.status != 3 {
            anyhow::bail!("DNS server answered with status {}", reply.status);
        }
        let ips: Vec<IpAddr> = reply
            .answer
            .iter()
            .filter(|a| a.kind == 1 || a.kind == 28)
            .filter_map(|a| a.data.parse().ok())
            .collect();
        let ttl = reply.answer.iter().map(|a| a.ttl).min().unwrap_or(300);
        Ok((ips, ttl))
    }

    pub async fn lookup(&self, host: &str) -> anyhow::Result<Vec<IpAddr>> {
        if let Some((ips, until)) = self.cache.lock().ok().and_then(|c| c.get(host).cloned())
            && until > Instant::now()
        {
            return Ok(ips);
        }
        let (v4, v6) = tokio::join!(self.query(host, "A"), self.query(host, "AAAA"));
        if let (Err(e), Err(_)) = (&v4, &v6) {
            anyhow::bail!(
                "Couldn't look up {host}: {e:#}. Check your internet connection, or try another DNS provider."
            );
        }
        let mut ips = vec![];
        let mut ttl = u64::MAX;
        for (list, t) in [v4, v6].into_iter().flatten() {
            if !list.is_empty() {
                ttl = ttl.min(t);
            }
            ips.extend(list);
        }
        if ips.is_empty() {
            anyhow::bail!("no address found for {host}");
        }
        let ttl = Duration::from_secs(ttl.clamp(60, 3600));
        if let Ok(mut c) = self.cache.lock() {
            c.insert(host.to_string(), (ips.clone(), Instant::now() + ttl));
        }
        Ok(ips)
    }
}

async fn system(host: &str) -> std::io::Result<Vec<SocketAddr>> {
    Ok(tokio::net::lookup_host((host, 0)).await?.collect())
}

impl Resolve for DohResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let this = self.clone();
        Box::pin(async move {
            let host = name.as_str().to_string();
            if host.parse::<IpAddr>().is_ok() || host == "localhost" || host.ends_with(".local") {
                let addrs = system(&host).await?;
                return Ok(Box::new(addrs.into_iter()) as Addrs);
            }
            match this.lookup(&host).await {
                Ok(ips) => Ok(Box::new(ips.into_iter().map(|ip| SocketAddr::new(ip, 0))) as Addrs),
                Err(e) => {
                    tracing::debug!(
                        "DNS-over-HTTPS failed for {host}, using the system resolver: {e:#}"
                    );
                    let addrs = system(&host).await?;
                    Ok(Box::new(addrs.into_iter()) as Addrs)
                }
            }
        })
    }
}

fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(concat!("yomimi/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
}

fn resolver(dns: &Dns) -> anyhow::Result<Option<Arc<dyn Resolve>>> {
    Ok(match endpoint(dns) {
        Some(url) => Some(Arc::new(DohResolver::new(url)?)),
        None => None,
    })
}

pub fn client(dns: &Dns) -> anyhow::Result<reqwest::Client> {
    let mut builder = builder();
    if let Some(url) = endpoint(dns) {
        builder = builder.dns_resolver(Arc::new(DohResolver::new(url)?));
    }
    Ok(builder.build()?)
}

/// The client Lua extensions use. It can only reach public addresses, unless
/// `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1` is set for developing an extension against a local server.
pub fn extension_client(dns: &Dns) -> anyhow::Result<yomimi_sources::Http> {
    if std::env::var("YOMIMI_EXTENSIONS_ALLOW_LOCAL").is_ok_and(|v| v == "1") {
        tracing::warn!(
            "YOMIMI_EXTENSIONS_ALLOW_LOCAL is set: extensions can reach this computer and your network"
        );
        return Ok(yomimi_sources::Http::unguarded(client(dns)?));
    }
    Ok(yomimi_sources::Http::guarded(builder(), resolver(dns)?)?)
}
