//! The connection to one device.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, bail};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{self, ClientConfig, DigitallySignedStruct, SignatureScheme};

use crate::proto::Message;

const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";

/// Google's own player app. Every device has it, and it needs no registration.
const PLAYER_APP: &str = "CC1AD845";

const SENDER: &str = "sender-yomimi";
const DEVICE: &str = "receiver-0";

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Media {
        id: i64,
        state: String,
        idle_reason: String,
        time: Option<f64>,
    },
    Volume {
        level: f64,
        muted: bool,
    },
    /// The connection or the player app on the device ended.
    Closed,
}

/// The player app running on the device.
#[derive(Clone, Debug, PartialEq)]
struct Running {
    session: String,
    transport: String,
}

type Waiting = Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>>;

pub struct Client {
    out: mpsc::Sender<Message>,
    waiting: Waiting,
    next: AtomicI64,
    app: Arc<OnceLock<Running>>,
    tasks: [AbortHandle; 2],
    /// This computer's address on the network the device is on.
    pub local: IpAddr,
    pub peer: IpAddr,
}

impl Drop for Client {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
    }
}

/// Devices sign their own certificate, so there is nothing to check it against.
#[derive(Debug)]
struct AnyCertificate(rustls::crypto::CryptoProvider);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &CertificateDer,
        _: &[CertificateDer],
        _: &ServerName,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn tls() -> anyhow::Result<TlsConnector> {
    // The same provider as the rest of the app; see src-tauri/src/remote/tls.rs.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = ClientConfig::builder_with_provider(Arc::new(provider.clone()))
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn player_app(status: &Value) -> Option<Running> {
    let app = status["applications"]
        .as_array()?
        .iter()
        .find(|a| a["appId"] == PLAYER_APP)?;
    let running = Running {
        session: text(&app["sessionId"]),
        transport: text(&app["transportId"]),
    };
    (!running.session.is_empty() && !running.transport.is_empty()).then_some(running)
}

impl Client {
    pub async fn connect(addr: SocketAddr) -> anyhow::Result<(Self, mpsc::Receiver<Event>)> {
        let connect = async {
            let tcp = TcpStream::connect(addr).await?;
            tcp.set_nodelay(true)?;
            let (local, peer) = (tcp.local_addr()?.ip(), tcp.peer_addr()?.ip());
            let stream = tls()?.connect(ServerName::from(addr.ip()), tcp).await?;
            anyhow::Ok((stream, local, peer))
        };
        let (stream, local, peer) = tokio::time::timeout(Duration::from_secs(8), connect)
            .await
            .context("It didn't answer")??;
        let (read, write) = tokio::io::split(stream);
        let (out, outbox) = mpsc::channel(64);
        let (events, inbox) = mpsc::channel(64);
        let waiting = Waiting::default();
        let app = Arc::new(OnceLock::new());
        let reader = tokio::spawn(read_all(
            read,
            out.clone(),
            events,
            waiting.clone(),
            app.clone(),
        ));
        let writer = tokio::spawn(write_all(write, outbox));
        let client = Self {
            out,
            waiting,
            next: AtomicI64::new(1),
            app,
            tasks: [reader.abort_handle(), writer.abort_handle()],
            local,
            peer,
        };
        client
            .send(DEVICE, CONNECTION, json!({ "type": "CONNECT" }))
            .await?;
        Ok((client, inbox))
    }

    async fn send(&self, to: &str, namespace: &str, payload: Value) -> anyhow::Result<()> {
        let m = Message {
            source: SENDER.into(),
            destination: to.into(),
            namespace: namespace.into(),
            payload: payload.to_string(),
        };
        self.out
            .send(m)
            .await
            .ok()
            .context("The connection to the TV was lost")
    }

    /// Sends a request and waits for the answer to it.
    async fn request(
        &self,
        to: &str,
        namespace: &str,
        mut payload: Value,
        wait: Duration,
    ) -> anyhow::Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        payload["requestId"] = id.into();
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().unwrap().insert(id, tx);
        let res = async {
            self.send(to, namespace, payload).await?;
            tokio::time::timeout(wait, rx)
                .await
                .context("The TV didn't answer")?
                .context("The connection to the TV was lost")
        }
        .await;
        self.waiting.lock().unwrap().remove(&id);
        res
    }

    /// Starts the player app, or joins it when it's already open.
    pub async fn launch(&self) -> anyhow::Result<()> {
        let wait = Duration::from_secs(30);
        let mut answer = self
            .request(
                DEVICE,
                RECEIVER,
                json!({ "type": "LAUNCH", "appId": PLAYER_APP }),
                wait,
            )
            .await?;
        for _ in 0..20 {
            if answer["type"] == "LAUNCH_ERROR" {
                bail!(
                    "The TV couldn't open its player ({}).",
                    answer["reason"].as_str().unwrap_or("no reason given")
                );
            }
            if let Some(app) = player_app(&answer["status"]) {
                self.send(&app.transport, CONNECTION, json!({ "type": "CONNECT" }))
                    .await?;
                let _ = self.app.set(app);
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
            answer = self
                .request(DEVICE, RECEIVER, json!({ "type": "GET_STATUS" }), wait)
                .await?;
        }
        bail!("The TV couldn't open its player.")
    }

    fn app(&self) -> anyhow::Result<&Running> {
        self.app.get().context("The TV's player isn't open")
    }

    /// Loads a video and returns the ID the device gives it.
    pub async fn load(
        &self,
        media: Value,
        active_tracks: &[u32],
        autoplay: bool,
    ) -> anyhow::Result<i64> {
        let app = self.app()?;
        let payload = json!({
            "type": "LOAD", "sessionId": app.session, "media": media, "autoplay": autoplay,
            "currentTime": 0, "activeTrackIds": active_tracks,
        });
        // A torrent may need a while to send its first part.
        let answer = self
            .request(&app.transport, MEDIA, payload, Duration::from_secs(120))
            .await?;
        match answer["status"][0]["mediaSessionId"].as_i64() {
            Some(id) if answer["type"] == "MEDIA_STATUS" => Ok(id),
            _ => bail!("The TV answered {}", answer["type"]),
        }
    }

    pub async fn media(&self, kind: &str, id: i64) -> anyhow::Result<()> {
        let request = self.next.fetch_add(1, Ordering::Relaxed);
        self.send(
            &self.app()?.transport,
            MEDIA,
            json!({ "type": kind, "mediaSessionId": id, "requestId": request }),
        )
        .await
    }

    pub async fn set_tracks(&self, id: i64, active: &[u32]) -> anyhow::Result<()> {
        let request = self.next.fetch_add(1, Ordering::Relaxed);
        let payload = json!({ "type": "EDIT_TRACKS_INFO", "mediaSessionId": id, "activeTrackIds": active, "requestId": request });
        self.send(&self.app()?.transport, MEDIA, payload).await
    }

    /// Asks for the volume, which arrives as an [`Event`].
    pub async fn device_status(&self) -> anyhow::Result<()> {
        let request = self.next.fetch_add(1, Ordering::Relaxed);
        self.send(
            DEVICE,
            RECEIVER,
            json!({ "type": "GET_STATUS", "requestId": request }),
        )
        .await
    }

    pub async fn set_volume(&self, volume: Value) -> anyhow::Result<()> {
        let request = self.next.fetch_add(1, Ordering::Relaxed);
        self.send(
            DEVICE,
            RECEIVER,
            json!({ "type": "SET_VOLUME", "volume": volume, "requestId": request }),
        )
        .await
    }

    /// Closes the player app, so the TV goes back to its home screen.
    pub async fn stop(&self) {
        if let Some(app) = self.app.get() {
            let _ = self
                .request(
                    DEVICE,
                    RECEIVER,
                    json!({ "type": "STOP", "sessionId": app.session }),
                    Duration::from_secs(2),
                )
                .await;
        }
    }
}

async fn write_all<W: AsyncWrite + Unpin>(mut w: W, mut outbox: mpsc::Receiver<Message>) {
    let mut beat = tokio::time::interval(Duration::from_secs(5));
    loop {
        let m = tokio::select! {
            m = outbox.recv() => match m {
                Some(m) => m,
                None => return,
            },
            _ = beat.tick() => Message { source: SENDER.into(), destination: DEVICE.into(), namespace: HEARTBEAT.into(), payload: r#"{"type":"PING"}"#.into() },
        };
        let bytes = match m.encode() {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("cast message not sent: {e:#}");
                continue;
            }
        };
        if w.write_all(&bytes).await.is_err() || w.flush().await.is_err() {
            return;
        }
    }
}

async fn read_all<R: AsyncRead + Unpin>(
    mut r: R,
    out: mpsc::Sender<Message>,
    events: mpsc::Sender<Event>,
    waiting: Waiting,
    app: Arc<OnceLock<Running>>,
) {
    // The device answers a ping every 5 seconds, so a longer silence means it's gone.
    while let Ok(Ok(m)) = tokio::time::timeout(Duration::from_secs(20), Message::read(&mut r)).await
    {
        let Ok(v) = serde_json::from_str::<Value>(&m.payload) else {
            continue;
        };
        let kind = v["type"].as_str().unwrap_or_default();
        // Some devices first say that the person has to allow it; the real answer follows.
        if kind != "LAUNCH_STATUS"
            && let Some(id) = v["requestId"].as_i64().filter(|id| *id > 0)
            && let Some(tx) = waiting.lock().unwrap().remove(&id)
        {
            let _ = tx.send(v.clone());
        }
        let mut found = vec![];
        match (m.namespace.as_str(), kind) {
            (HEARTBEAT, "PING") => {
                let pong = Message {
                    source: SENDER.into(),
                    destination: m.source,
                    namespace: HEARTBEAT.into(),
                    payload: r#"{"type":"PONG"}"#.into(),
                };
                let _ = out.send(pong).await;
            }
            (CONNECTION, "CLOSE") if app.get().is_none_or(|a| a.transport == m.source) => break,
            (RECEIVER, "RECEIVER_STATUS") => {
                let status = &v["status"];
                if let Some(level) = status["volume"]["level"].as_f64() {
                    found.push(Event::Volume {
                        level,
                        muted: status["volume"]["muted"].as_bool().unwrap_or(false),
                    });
                }
                if let Some(ours) = app.get()
                    && player_app(status).is_none_or(|a| a.session != ours.session)
                {
                    break;
                }
            }
            (MEDIA, "MEDIA_STATUS") => {
                for s in v["status"].as_array().into_iter().flatten() {
                    let Some(id) = s["mediaSessionId"].as_i64() else {
                        continue;
                    };
                    found.push(Event::Media {
                        id,
                        state: text(&s["playerState"]),
                        idle_reason: text(&s["idleReason"]),
                        time: s["currentTime"].as_f64(),
                    });
                }
            }
            _ => {}
        }
        for e in found {
            if events.send(e).await.is_err() {
                return;
            }
        }
    }
    waiting.lock().unwrap().clear();
    let _ = events.send(Event::Closed).await;
}
