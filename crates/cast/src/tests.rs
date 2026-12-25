//! Runs the whole thing against a pretend device: a TLS server that speaks the same messages and
//! fetches the video and subtitles like a TV does.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;
use tokio_rustls::rustls::{self, ServerConfig};
use yomimi_core::{CastAction, CastDevice, CastState, CastStatus};

use crate::proto::Message;
use crate::{Client, Command, Item, Source, run};

struct Fake {
    lines: Mutex<(Vec<String>, bool)>,
    videos: Mutex<Vec<(String, f64, usize)>>,
}

#[async_trait::async_trait]
impl Source for Fake {
    async fn seek_start(&self, _: &str, t: f64) -> f64 {
        (t - 2.0).max(0.0)
    }

    async fn video(
        &self,
        session: &str,
        t: f64,
        audio: usize,
    ) -> anyhow::Result<BoxStream<'static, std::io::Result<Bytes>>> {
        self.videos.lock().unwrap().push((session.into(), t, audio));
        Ok(futures::stream::iter([Ok(Bytes::from_static(b"video"))]).boxed())
    }

    fn subtitles(&self, _: &str, _: u64) -> Option<(Vec<String>, bool)> {
        Some(self.lines.lock().unwrap().clone())
    }
}

fn line(start: u32, end: u32, text: &str) -> String {
    format!("Dialogue: 0,0:00:{start:02}.00,0:00:{end:02}.00,Default,,0,0,0,,{text}")
}

/// What the pretend TV got, and what it should say next.
#[derive(Default)]
struct Tv {
    seen: Mutex<Vec<Value>>,
    subs: Mutex<Vec<String>>,
    media: AtomicU32,
    /// State, idle reason and time of what's playing.
    now: Mutex<(String, String, f64)>,
}

impl Tv {
    fn play(&self, state: &str, reason: &str, time: f64) {
        *self.now.lock().unwrap() = (state.into(), reason.into(), time);
    }

    fn count(&self, kind: &str) -> usize {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|v| v["type"] == kind)
            .count()
    }

    fn last(&self, kind: &str) -> Value {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|v| v["type"] == kind)
            .cloned()
            .unwrap_or_default()
    }
}

async fn tv() -> (SocketAddr, Arc<Tv>) {
    let made = rcgen::generate_simple_self_signed(vec!["tv".to_string()]).unwrap();
    let key = PrivateKeyDer::try_from(made.signing_key.serialize_der()).unwrap();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key)
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let tv = Arc::new(Tv::default());
    let t = tv.clone();
    tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut s = TlsAcceptor::from(Arc::new(config))
            .accept(tcp)
            .await
            .unwrap();
        let mut tracks = json!([]);
        while let Ok(m) = Message::read(&mut s).await {
            let v: Value = serde_json::from_str(&m.payload).unwrap();
            let kind = v["type"].as_str().unwrap().to_string();
            if kind != "PING" && kind != "GET_STATUS" {
                t.seen.lock().unwrap().push(v.clone());
            }
            let receiver = |apps: Value| json!({ "type": "RECEIVER_STATUS", "status": { "volume": { "level": 0.4, "muted": false }, "applications": apps } });
            let app = json!([{ "appId": "CC1AD845", "sessionId": "S", "transportId": "T" }]);
            let media = |id: u32| {
                let (state, reason, time) = t.now.lock().unwrap().clone();
                json!({ "type": "MEDIA_STATUS", "status": [{ "mediaSessionId": id, "playerState": state, "idleReason": reason, "currentTime": time }] })
            };
            let mut answers = vec![];
            match (kind.as_str(), m.destination.as_str()) {
                ("PING", _) => answers.push(json!({ "type": "PONG" })),
                ("LAUNCH", _) => answers.extend([
                    json!({ "type": "LAUNCH_STATUS", "status": "USER_ALLOWED" }),
                    receiver(app),
                ]),
                ("GET_STATUS" | "SET_VOLUME", "receiver-0") => answers.push(receiver(app)),
                ("STOP", _) => answers.push(receiver(json!([]))),
                ("LOAD", "T") => {
                    let id = t.media.fetch_add(1, Ordering::Relaxed) + 1;
                    tracks = v["media"]["tracks"].clone();
                    let res = reqwest::get(v["media"]["contentId"].as_str().unwrap())
                        .await
                        .unwrap();
                    assert_eq!(res.headers()["access-control-allow-origin"], "*");
                    assert_eq!(res.text().await.unwrap(), "video");
                    t.play("PLAYING", "", 0.0);
                    answers.push(media(id));
                }
                ("PLAY" | "PAUSE" | "GET_STATUS", "T") => {
                    match kind.as_str() {
                        "PLAY" => t.now.lock().unwrap().0 = "PLAYING".into(),
                        "PAUSE" => t.now.lock().unwrap().0 = "PAUSED".into(),
                        _ => {}
                    }
                    answers.push(media(t.media.load(Ordering::Relaxed)));
                }
                _ => {}
            }
            // Like a TV, it reads a subtitle file when its track is turned on.
            for id in v["activeTrackIds"].as_array().into_iter().flatten() {
                let track = tracks
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|x| x["trackId"] == *id)
                    .unwrap();
                let body = reqwest::get(track["trackContentId"].as_str().unwrap())
                    .await
                    .unwrap()
                    .text()
                    .await
                    .unwrap();
                t.subs.lock().unwrap().push(body);
            }
            for mut a in answers {
                a["requestId"] = v["requestId"].clone();
                let reply = Message {
                    source: m.destination.clone(),
                    destination: m.source.clone(),
                    namespace: m.namespace.clone(),
                    payload: a.to_string(),
                };
                s.write_all(&reply.encode().unwrap()).await.unwrap();
            }
            s.flush().await.unwrap();
        }
    });
    (addr, tv)
}

struct Cast {
    tv: Arc<Tv>,
    source: Arc<Fake>,
    tx: mpsc::UnboundedSender<Command>,
    updates: mpsc::UnboundedReceiver<CastStatus>,
}

async fn cast(item: Item, lines: Vec<String>, complete: bool) -> Cast {
    let (addr, tv) = tv().await;
    let source = Arc::new(Fake {
        lines: Mutex::new((lines, complete)),
        videos: Mutex::default(),
    });
    let (client, events) = Client::connect(addr).await.unwrap();
    client.launch().await.unwrap();
    let (tx, commands) = mpsc::unbounded_channel();
    let (up, updates) = mpsc::unbounded_channel();
    let device = CastDevice {
        id: "1".into(),
        name: "TV".into(),
        model: String::new(),
    };
    let s = source.clone();
    tokio::spawn(async move {
        run(client, events, s, device, item, commands, up)
            .await
            .unwrap()
    });
    Cast {
        tv,
        source,
        tx,
        updates,
    }
}

impl Cast {
    async fn until(&mut self, f: impl Fn(&CastStatus) -> bool) -> CastStatus {
        let next = async {
            loop {
                let s = self.updates.recv().await.expect("ended early");
                if f(&s) {
                    return s;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(15), next)
            .await
            .expect("no such update")
    }

    fn act(&self, a: CastAction) {
        self.tx.send(Command::Act(a)).unwrap();
    }
}

fn item(session: &str, position: f64) -> Item {
    Item {
        session: session.into(),
        title: "Ep 1".into(),
        duration: 1400.0,
        position,
        track: Some(1),
        ..Default::default()
    }
}

#[tokio::test]
async fn plays_seeks_and_stops() {
    let mut c = cast(item("a", 10.0), vec![line(12, 14, "hello")], true).await;
    c.until(|s| s.state == CastState::Playing && s.position == 8.0 && s.volume == 0.4)
        .await;
    assert_eq!(c.tv.last("LOAD")["media"]["metadata"]["title"], "Ep 1");
    assert_eq!(
        c.tv.subs.lock().unwrap()[0],
        "WEBVTT\n\n00:00:04.000 --> 00:00:06.000\nhello\n"
    );

    c.act(CastAction::Pause);
    c.until(|s| s.state == CastState::Paused).await;
    c.act(CastAction::Seek { to: 600.0 });
    c.until(|s| s.position == 598.0).await;
    assert_eq!(c.tv.last("LOAD")["autoplay"], false, "stays paused");
    c.act(CastAction::Play);
    c.act(CastAction::Audio { index: 1 });
    c.until(|s| s.state == CastState::Playing && s.position == 596.0)
        .await;
    c.act(CastAction::Volume { level: 0.7 });
    c.act(CastAction::Subtitles {
        track: None,
        delay: 0.0,
    });
    c.act(CastAction::Subtitles {
        track: Some(2),
        delay: 1.0,
    });
    c.until(|s| s.volume == 0.7).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while c.tv.count("EDIT_TRACKS_INFO") < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(c.tv.last("EDIT_TRACKS_INFO")["activeTrackIds"], json!([2]));

    c.tx.send(Command::Open(item("b", 0.0))).unwrap();
    c.until(|s| s.session == "b" && s.state == CastState::Playing)
        .await;
    c.tx.send(Command::Stop).unwrap();
    c.until(|s| s.state == CastState::Ended && s.session == "b")
        .await;
    assert_eq!(c.tv.count("STOP"), 1);
    let videos = c.source.videos.lock().unwrap().clone();
    assert_eq!(
        videos,
        [
            ("a".into(), 8.0, 0),
            ("a".into(), 598.0, 0),
            ("a".into(), 596.0, 1),
            ("b".into(), 0.0, 0)
        ]
    );
}

#[tokio::test]
async fn lines_that_arrive_later_reach_the_tv() {
    let mut c = cast(item("a", 0.0), vec![line(1, 4, "one")], false).await;
    c.until(|s| s.state == CastState::Playing).await;
    c.source.lines.lock().unwrap().0.push(line(30, 40, "two"));
    tokio::time::timeout(Duration::from_secs(5), async {
        while c.tv.subs.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert!(c.tv.subs.lock().unwrap()[1].contains("two"));
    assert_eq!(c.tv.count("LOAD"), 1, "without stopping the video");
}

#[tokio::test]
async fn tells_the_end_from_a_break() {
    let mut c = cast(item("a", 100.0), vec![], true).await;
    c.until(|s| s.state == CastState::Playing).await;
    c.tv.play("PLAYING", "", 400.0);
    c.until(|s| s.position == 498.0).await;
    c.tv.play("IDLE", "ERROR", 0.0);
    c.until(|s| s.state == CastState::Playing && s.position == 496.0)
        .await;
    c.tv.play("IDLE", "ERROR", 0.0);
    c.until(|s| s.state == CastState::Failed).await;
    assert_eq!(
        c.tv.count("LOAD"),
        2,
        "it doesn't keep trying what never played"
    );
    c.act(CastAction::Seek { to: 1395.0 });
    c.until(|s| s.position == 1393.0 && s.state == CastState::Playing)
        .await;
    c.tv.play("IDLE", "FINISHED", 0.0);
    c.until(|s| s.state == CastState::Finished && s.position == 1400.0)
        .await;
}

/// Needs multicast, which build machines may not have: `cargo test -p yomimi-cast -- --ignored`.
#[tokio::test]
#[ignore]
async fn finds_screens_and_not_speakers() {
    let daemon = mdns_sd::ServiceDaemon::new().unwrap();
    for (id, name, ca) in [
        ("yomimi-test-tv", "Living room", "465413"),
        ("yomimi-test-speaker", "Kitchen", "199172"),
    ] {
        let txt = [("id", id), ("fn", name), ("md", "Chromecast"), ("ca", ca)];
        let info = mdns_sd::ServiceInfo::new(
            "_googlecast._tcp.local.",
            id,
            &format!("{id}.local."),
            "",
            8009,
            &txt[..],
        )
        .unwrap()
        .enable_addr_auto();
        daemon.register(info).unwrap();
    }
    let found = crate::discover(Duration::from_secs(4)).await.unwrap();
    let ours: Vec<_> = found
        .iter()
        .filter(|f| f.device.id.starts_with("yomimi-test"))
        .collect();
    assert_eq!(ours.len(), 1, "{found:?}");
    assert_eq!(
        (ours[0].device.name.as_str(), ours[0].addr.port()),
        ("Living room", 8009)
    );
}

#[tokio::test]
async fn only_the_tv_can_fetch() {
    let source = Arc::new(Fake {
        lines: Mutex::default(),
        videos: Mutex::default(),
    });
    let s = crate::server::Server::start(
        source.clone(),
        "127.0.0.1".parse().unwrap(),
        "192.0.2.7".parse().unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(reqwest::get(s.video_url(0)).await.unwrap().status(), 403);
    let s = crate::server::Server::start(
        source.clone(),
        "127.0.0.1".parse().unwrap(),
        "127.0.0.1".parse().unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        reqwest::get(s.video_url(7)).await.unwrap().status(),
        404,
        "an old stream"
    );
    assert_eq!(
        reqwest::Client::new()
            .head(s.video_url(0))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert!(source.videos.lock().unwrap().is_empty());
    assert_eq!(reqwest::get(s.video_url(0)).await.unwrap().status(), 200);
}
