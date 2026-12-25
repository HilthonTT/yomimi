//! Keeps extensions on the public internet.
//!
//! An extension is someone else's code. Without this, it could send requests to this computer
//! (the torrent client's Web UI, yomimi's own servers) or to other devices on the network. Every
//! address a host name resolves to is checked, so a public name that points at a private address
//! is refused too, and every redirect is checked again.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// The HTTP client extensions use, and whether it may reach private addresses.
#[derive(Clone)]
pub struct Http {
    pub(crate) client: reqwest::Client,
    pub(crate) allow_private: bool,
    resolver: Option<Arc<dyn Resolve>>,
}

impl Http {
    /// A client that refuses loopback, private, link-local and other non-public addresses.
    /// `resolver` is the resolver to check, or `None` for the system one.
    pub fn guarded(
        builder: reqwest::ClientBuilder,
        resolver: Option<Arc<dyn Resolve>>,
    ) -> reqwest::Result<Self> {
        let client = builder
            .dns_resolver(Arc::new(PublicOnly {
                inner: resolver.clone(),
            }))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 10 {
                    attempt.error("too many redirects")
                } else if let Err(e) = check_url(attempt.url()) {
                    attempt.error(e)
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self {
            client,
            allow_private: false,
            resolver,
        })
    }

    /// A client that can reach any address. Only for tests and local extension development.
    pub fn unguarded(client: reqwest::Client) -> Self {
        Self {
            client,
            allow_private: true,
            resolver: None,
        }
    }

    pub(crate) fn check(&self, url: &url::Url) -> Result<(), String> {
        if self.allow_private {
            Ok(())
        } else {
            check_url(url)
        }
    }

    /// Checks a link an extension hands back (a page image, a stream), which yomimi or a
    /// player fetches later with other clients. Only http and https are allowed (and magnet
    /// links when `magnet` is set), and, unless private addresses are allowed, the host must
    /// resolve to public addresses. `seen` caches answers per host for one batch of links.
    pub(crate) async fn check_link(
        &self,
        link: &str,
        magnet: bool,
        seen: &mut HashMap<String, Result<(), String>>,
    ) -> Result<(), String> {
        let url = url::Url::parse(link).map_err(|e| format!("not a valid link ({e})"))?;
        match url.scheme() {
            "http" | "https" => {}
            "magnet" if magnet => return Ok(()),
            other => return Err(format!("links starting with {other}: aren't allowed")),
        }
        if self.allow_private {
            return Ok(());
        }
        check_url(&url)?;
        let Some(url::Host::Domain(host)) = url.host() else {
            return Ok(());
        };
        if let Some(known) = seen.get(host) {
            return known.clone();
        }
        let name: Name = host
            .parse()
            .map_err(|_| format!("not a valid host name ({host})"))?;
        let res = PublicOnly {
            inner: self.resolver.clone(),
        }
        .resolve(name)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string());
        seen.insert(host.to_string(), res.clone());
        res
    }
}

const BLOCKED: &str = "extensions can't connect to this computer or to devices on your network";

/// Refuses URLs whose host is a literal non-public IP address. Host names are checked when
/// they are resolved.
fn check_url(url: &url::Url) -> Result<(), String> {
    let ip = match url.host() {
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip),
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            if d == "localhost" || d.ends_with(".localhost") {
                return Err(format!("{BLOCKED} ({d})"));
            }
            return Ok(());
        }
        None => return Err("URL has no host".into()),
    };
    if is_public(ip) {
        Ok(())
    } else {
        Err(format!("{BLOCKED} ({ip})"))
    }
}

/// Whether `ip` is a globally reachable unicast address.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = ip.segments();
            // NAT64 (64:ff9b::/96) carries an IPv4 address in its last 32 bits.
            if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                return is_public_v4(Ipv4Addr::new(
                    (s[6] >> 8) as u8,
                    s[6] as u8,
                    (s[7] >> 8) as u8,
                    s[7] as u8,
                ));
            }
            !(
                ip.is_unspecified()
                || ip.is_loopback()
                || ip.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link-local
                || (s[0] & 0xffc0) == 0xfec0 // site-local (deprecated)
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || s[0] == 0x2002 // 6to4, can wrap a private IPv4 address
                || ip == Ipv6Addr::from([0u16, 0, 0, 0, 0, 0, s[6], s[7]])
                // IPv4-compatible
            )
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0 // "this network"
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || (a == 100 && (b & 0xc0) == 64) // shared address space (CGNAT)
        || (a == 192 && b == 0 && c == 0) // IETF protocol assignments
        || (a == 198 && (b & 0xfe) == 18) // benchmarking
        || a >= 240) // reserved
}

struct PublicOnly {
    inner: Option<Arc<dyn Resolve>>,
}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let inner = self.inner.clone();
        Box::pin(async move {
            let host = name.as_str().to_string();
            let addrs: Vec<SocketAddr> = match inner {
                Some(r) => r.resolve(name).await?.collect(),
                None => tokio::net::lookup_host((host.as_str(), 0)).await?.collect(),
            };
            let public: Vec<SocketAddr> = addrs.into_iter().filter(|a| is_public(a.ip())).collect();
            if public.is_empty() {
                return Err(format!("{BLOCKED} ({host})").into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_addresses() {
        for ip in [
            "1.1.1.1",
            "8.8.8.8",
            "2606:4700::1111",
            "::ffff:1.1.1.1",
            "64:ff9b::808:808",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip} should be public");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "198.18.0.1",
            "240.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.1.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "::127.0.0.1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip} should be blocked");
        }
    }

    #[test]
    fn checks_literal_hosts() {
        let ok = |u: &str| check_url(&url::Url::parse(u).unwrap()).is_ok();
        assert!(ok("https://example.com/a"));
        assert!(ok("http://1.1.1.1/"));
        assert!(!ok("http://127.0.0.1:8080/api"));
        assert!(!ok("http://[::1]/"));
        assert!(!ok("http://localhost:8080/"));
        assert!(!ok("http://LOCALHOST./"));
        assert!(!ok("http://foo.localhost/"));
        assert!(!ok("http://2130706433/")); // 127.0.0.1 written as a number
        assert!(!ok("http://0x7f.1/"));
    }
}
