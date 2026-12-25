//! HTTPS for remote access, with a self-signed certificate that yomimi makes and keeps in
//! its data folder. Browsers warn about it the first time; the fingerprint shown in Settings
//! lets the person check they're talking to this computer before accepting it.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::{self, ServerConfig};
use tokio_rustls::server::TlsStream;

const CERT: &str = "remote-cert.pem";
const KEY: &str = "remote-key.pem";
const HOSTS: &str = "remote-cert-hosts.txt";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Certificate {
    pub acceptor: TlsAcceptor,
    /// SHA-256 of the certificate, as colon-separated hex.
    pub fingerprint: String,
}

/// Loads the saved certificate, or makes a new one when there is none or it was made for
/// other addresses (the computer moved to another network).
pub fn load_or_create(dir: &Path, hosts: &[String]) -> anyhow::Result<Certificate> {
    let wanted = hosts.join("\n");
    let saved = (|| -> std::io::Result<_> {
        Ok((
            std::fs::read_to_string(dir.join(CERT))?,
            std::fs::read_to_string(dir.join(KEY))?,
            std::fs::read_to_string(dir.join(HOSTS))?,
        ))
    })();
    let (cert_pem, key_pem) = match saved {
        Ok((c, k, h)) if h == wanted => (c, k),
        _ => {
            let made = rcgen::generate_simple_self_signed(hosts.to_vec())
                .context("couldn't make a certificate for remote access")?;
            let (c, k) = (made.cert.pem(), made.signing_key.serialize_pem());
            crate::token::write_private(&dir.join(KEY), &k)?;
            std::fs::write(dir.join(CERT), &c)?;
            std::fs::write(dir.join(HOSTS), &wanted)?;
            tracing::info!(
                "made a new remote access certificate for {}",
                hosts.join(", ")
            );
            (c, k)
        }
    };
    from_pem(&cert_pem, &key_pem)
}

fn from_pem(cert_pem: &str, key_pem: &str) -> anyhow::Result<Certificate> {
    let cert = CertificateDer::from_pem_slice(cert_pem.as_bytes())
        .context("the saved remote access certificate is broken")?;
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes())
        .context("the saved remote access key is broken")?;
    let fingerprint = fingerprint(&cert);
    // ring is the provider reqwest already uses everywhere in the app; turning on aws-lc-rs in
    // rustls too would make crates that rely on a single built-in provider fail at runtime.
    // rustls deprecates it only for lacking post-quantum key exchange.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Certificate {
        acceptor: TlsAcceptor::from(Arc::new(config)),
        fingerprint,
    })
}

pub fn fingerprint(cert: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(cert)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Accepts TCP connections and runs each TLS handshake in its own task, so one slow or
/// broken client can't hold up the others.
pub struct TlsListener {
    local: SocketAddr,
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    task: tokio::task::JoinHandle<()>,
}

impl TlsListener {
    pub fn new(listener: TcpListener, acceptor: TlsAcceptor) -> std::io::Result<Self> {
        let local = listener.local_addr()?;
        let (tx, ready) = mpsc::channel(64);
        let task = tokio::spawn(async move {
            loop {
                let (stream, addr) = match listener.accept().await {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::debug!("remote access: accept failed: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let (acceptor, tx) = (acceptor.clone(), tx.clone());
                tokio::spawn(async move {
                    match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                        Ok(Ok(tls)) => {
                            let _ = tx.send((tls, addr)).await;
                        }
                        Ok(Err(e)) => {
                            tracing::debug!("remote access: TLS handshake with {addr} failed: {e}")
                        }
                        Err(_) => {
                            tracing::debug!("remote access: TLS handshake with {addr} timed out")
                        }
                    }
                });
            }
        });
        Ok(Self { local, ready, task })
    }
}

impl Drop for TlsListener {
    fn drop(&mut self) {
        // Frees the port, so remote access can start again on it right away.
        self.task.abort();
    }
}

/// The address of the device on the other end, for both plain and HTTPS connections.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);

impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, TlsListener>> for Peer {
    fn connect_info(stream: axum::serve::IncomingStream<'_, TlsListener>) -> Self {
        Peer(*stream.remote_addr())
    }
}

impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, TcpListener>> for Peer {
    fn connect_info(stream: axum::serve::IncomingStream<'_, TcpListener>) -> Self {
        Peer(*stream.remote_addr())
    }
}

impl axum::serve::Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(c) => c,
            // The accept task only ends when aborted, which happens on drop.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(self.local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_keeps_and_renews_the_certificate() {
        let dir = std::env::temp_dir().join(format!("yomimi-tls-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let hosts = vec!["localhost".to_string(), "192.168.1.20".to_string()];
        let a = load_or_create(&dir, &hosts).unwrap();
        let b = load_or_create(&dir, &hosts).unwrap();
        assert_eq!(
            a.fingerprint, b.fingerprint,
            "the saved certificate is reused"
        );
        assert_eq!(a.fingerprint.len(), 32 * 3 - 1);
        let c = load_or_create(&dir, &["localhost".to_string(), "10.0.0.5".to_string()]).unwrap();
        assert_ne!(
            a.fingerprint, c.fingerprint,
            "a new address gets a new certificate"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn serves_https() {
        let dir = std::env::temp_dir().join(format!("yomimi-tls-serve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cert = load_or_create(&dir, &["localhost".to_string()]).unwrap();
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = tcp.local_addr().unwrap().port();
        let listener = TlsListener::new(tcp, cert.acceptor).unwrap();
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "hello" }));
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        // A client that refuses the certificate doesn't stop the next one.
        let strict = reqwest::Client::builder().build().unwrap();
        assert!(
            strict
                .get(format!("https://localhost:{port}/"))
                .send()
                .await
                .is_err()
        );
        let trusting = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();
        let body = trusting
            .get(format!("https://localhost:{port}/"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(body, "hello");
        let _ = std::fs::remove_dir_all(dir);
    }
}
