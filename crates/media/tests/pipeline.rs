//! End-to-end check of probe → subtitles → fMP4 over the local server with real ffmpeg.
//! Needs the sidecars: `./scripts/fetch-ffmpeg.sh`, then
//! `cargo test -p yomimi-media --test pipeline -- --ignored`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use yomimi_core::SubtitleSnapshot;
use yomimi_media::pages::PageCache;
use yomimi_media::{Input, MediaHub, Tools, TorrentEngine};

fn tools() -> Tools {
    let triple = env!("TARGET_TRIPLE");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/binaries");
    Tools {
        ffmpeg: dir.join(format!("ffmpeg-{triple}")),
        ffprobe: dir.join(format!("ffprobe-{triple}")),
    }
}

const ASS: &str = "[Script Info]
ScriptType: v4.00+
PlayResX: 640
PlayResY: 360

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Test Font,24,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.50,0:00:02.00,Default,,0,0,0,,First line
Dialogue: 0,0:00:03.00,0:00:05.00,Default,,0,0,0,,{\\i1}Second{\\i0}, with comma
";

fn make_video(dir: &Path, vcodec: &[&str], name: &str) -> PathBuf {
    let ass = dir.join("subs.ass");
    std::fs::write(&ass, ASS).unwrap();
    let font = dir.join("TestFont.ttf");
    std::fs::write(&font, b"not really a font").unwrap();
    let out = dir.join(name);
    let mut args: Vec<String> = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=640x360:rate=24:duration=6",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=6",
    ]
    .map(String::from)
    .to_vec();
    args.extend(["-i".into(), ass.to_string_lossy().into_owned()]);
    args.extend(["-map", "0:v", "-map", "1:a", "-map", "2:s"].map(String::from));
    args.extend(vcodec.iter().map(|s| s.to_string()));
    args.extend(["-g", "24", "-c:a", "flac", "-c:s", "ass"].map(String::from));
    args.extend(["-attach".into(), font.to_string_lossy().into_owned()]);
    args.extend(["-metadata:s:t", "mimetype=application/x-truetype-font"].map(String::from));
    args.push(out.to_string_lossy().into_owned());
    let st = std::process::Command::new(&tools().ffmpeg)
        .args(&args)
        .status()
        .unwrap();
    assert!(st.success(), "ffmpeg failed to build the sample");
    out
}

async fn hub(dir: &Path) -> Arc<MediaHub> {
    let torrents = TorrentEngine::new(dir.join("dl"), dir.join("state"), reqwest::Client::new())
        .await
        .unwrap();
    let pages = PageCache::new(dir.join("pages"), 1 << 20, reqwest::Client::new());
    let hub = Arc::new(MediaHub::new(tools(), torrents, pages));
    hub.set_encoder(Some("libx264".into())).await;
    yomimi_media::server::start(hub.clone()).await.unwrap();
    hub
}

/// Serves one file with `Range: bytes=N-` support, like a direct-stream host.
async fn serve_file(path: PathBuf) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let data = Arc::new(std::fs::read(path).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let data = data.clone();
            tokio::spawn(async move {
                let mut req = vec![];
                let mut buf = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&req).to_ascii_lowercase();
                let start: usize = req
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes="))
                    .and_then(|r| r.split('-').next()?.parse().ok())
                    .unwrap_or(0)
                    .min(data.len());
                let head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: video/x-matroska\r\nAccept-Ranges: bytes\r\n\
                     Content-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    data.len().saturating_sub(1),
                    data.len(),
                    data.len() - start
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(&data[start..]).await;
            });
        }
    });
    format!("http://{addr}/episode.mkv")
}

async fn subs(url: &str) -> SubtitleSnapshot {
    let mut snap: SubtitleSnapshot = Default::default();
    for _ in 0..50 {
        snap = reqwest::get(format!("{url}?track=3"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if snap.complete {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    snap
}

async fn fetch_bytes(url: &str, limit: usize) -> Vec<u8> {
    let mut res = reqwest::get(url).await.unwrap();
    assert!(res.status().is_success(), "{url}: {}", res.status());
    let mut out = vec![];
    while let Some(chunk) = res.chunk().await.unwrap() {
        out.extend_from_slice(&chunk);
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[tokio::test]
#[ignore]
async fn copy_and_transcode_pipeline() {
    let dir = std::env::temp_dir().join(format!("yomimi-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hub = hub(&dir).await;

    // 8-bit H.264 → copied.
    let h264 = make_video(
        &dir,
        &["-c:v", "libx264", "-pix_fmt", "yuv420p"],
        "h264.mkv",
    );
    let s = hub
        .open(Input::File(h264.clone()), "h264".into(), None, None, None)
        .await
        .unwrap();
    assert!(s.probe.copy_video, "{:?}", s.probe);
    assert!((s.probe.duration.unwrap() - 6.0).abs() < 0.5);
    assert_eq!(s.probe.audio.len(), 1);

    // Subtitles and fonts come from our own MKV reader.
    let snap = subs(&s.subs_url).await;
    assert_eq!(snap.tracks.len(), 1, "{snap:?}");
    assert!(
        snap.header
            .as_deref()
            .unwrap()
            .contains("Style: Default,Test Font")
    );
    assert_eq!(snap.events.len(), 2, "{snap:?}");
    assert!(
        snap.events[1].contains("{\\i1}Second{\\i0}, with comma"),
        "{:?}",
        snap.events
    );
    assert_eq!(snap.fonts, vec!["TestFont.ttf"]);
    let font = fetch_bytes(
        &format!("{}/fonts/{}/TestFont.ttf", hub.base(), s.id),
        1 << 20,
    )
    .await;
    assert_eq!(font, b"not really a font");

    // A direct stream gets the same subtitles, read over HTTP range requests.
    let url = serve_file(h264).await;
    let direct = hub
        .open(
            Input::Url {
                url,
                headers: Default::default(),
            },
            "direct".into(),
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let remote = subs(&direct.subs_url).await;
    assert!(remote.complete, "{remote:?}");
    assert_eq!(remote.events, snap.events);
    assert_eq!(remote.fonts, snap.fonts);
    hub.close(&direct.id);

    // A seek lands on a keyframe at or before the target.
    let start: serde_json::Value = reqwest::get(format!("{}/seek/{}?t=2.5", hub.base(), s.id))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let k = start["start"].as_f64().unwrap();
    assert!(
        (0.0..=2.5).contains(&k) && (k - 2.0).abs() < 0.05,
        "keyframe {k}"
    );

    let mp4 = fetch_bytes(&format!("{}?t={k}", s.play_url), 4096).await;
    assert_eq!(&mp4[4..8], b"ftyp", "not an MP4 stream");

    // It starts at that keyframe, not at the one before: 4 of the 6 seconds are left, at 24 fps.
    let rest = fetch_bytes(&format!("{}?t={k}", s.play_url), usize::MAX).await;
    let rest_path = dir.join("rest.mp4");
    std::fs::write(&rest_path, rest).unwrap();
    let count = std::process::Command::new(&tools().ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-count_packets"])
        .args(["-show_entries", "stream=nb_read_packets", "-of", "csv=p=0"])
        .arg(&rest_path)
        .output()
        .unwrap();
    let frames = String::from_utf8_lossy(&count.stdout);
    assert_eq!(frames.trim().trim_end_matches(','), "96");

    // People in a watch party share a session. Only the viewer's own stream is replaced.
    let video = hub.play(&s.id, Some("host"), 0.0, 0).await.unwrap();
    let guest = hub.play(&s.id, Some("guest"), 0.0, 0).await.unwrap();
    let replaced = hub.play(&s.id, Some("guest"), 0.0, 0).await.unwrap();
    let size = async |stream: std::pin::Pin<
        Box<dyn futures::Stream<Item = std::io::Result<bytes::Bytes>> + Send>,
    >| {
        use futures::StreamExt;
        stream
            .fold(0, async |n, chunk| n + chunk.unwrap().len())
            .await
    };
    let whole = size(Box::pin(video)).await;
    assert!(
        whole > 10_000,
        "the host's stream was cut off at {whole} bytes"
    );
    assert!(size(Box::pin(guest)).await < whole);
    assert_eq!(size(Box::pin(replaced)).await, whole);

    // 10-bit HEVC → transcoded to H.264.
    let hevc = make_video(
        &dir,
        &[
            "-c:v",
            "libx265",
            "-pix_fmt",
            "yuv420p10le",
            "-x265-params",
            "log-level=error",
        ],
        "hevc.mkv",
    );
    let s2 = hub
        .open(Input::File(hevc), "hevc".into(), None, None, None)
        .await
        .unwrap();
    assert!(!s2.probe.copy_video);
    assert_eq!(s2.encoder, "libx264");
    let mp4 = fetch_bytes(&format!("{}?t=1", s2.play_url), 1 << 30).await;
    assert_eq!(&mp4[4..8], b"ftyp");
    let out = dir.join("out.mp4");
    std::fs::write(&out, &mp4).unwrap();
    let probe = yomimi_media::transcode::probe(
        &tools().ffprobe,
        &out.to_string_lossy(),
        &Default::default(),
    )
    .await
    .unwrap();
    assert_eq!(probe.video_codec.as_deref(), Some("h264"));
    assert_eq!(probe.audio[0].codec, "aac");
    assert!(probe.copy_video, "output must be 8-bit H.264: {probe:?}");

    hub.close_all();
    std::fs::remove_dir_all(&dir).ok();
}
