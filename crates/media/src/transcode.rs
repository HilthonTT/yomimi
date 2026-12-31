use std::collections::BTreeMap;
use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, bail};
use serde_json::Value;
use tokio::process::Command;
use yomimi_core::{AudioTrack, ProbeInfo};

/// Tried in order; the first one that encodes a test clip wins.
pub const ENCODER_CANDIDATES: &[&str] = &[
    #[cfg(target_os = "macos")]
    "h264_videotoolbox",
    "h264_nvenc",
    "h264_qsv",
    #[cfg(target_os = "windows")]
    "h264_amf",
    #[cfg(target_os = "linux")]
    "h264_vaapi",
    "libx264",
    "libopenh264",
];

const VAAPI_DEVICE: &str = "/dev/dri/renderD128";

pub fn command(bin: &Path) -> Command {
    let mut c = Command::new(bin);
    c.stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub async fn encoder_works(ffmpeg: &Path, encoder: &str) -> bool {
    let mut args: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into()];
    if encoder == "h264_vaapi" {
        args.extend(["-vaapi_device".into(), VAAPI_DEVICE.into()]);
    }
    args.extend(
        [
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x240:d=0.2",
            "-frames:v",
            "3",
        ]
        .map(String::from),
    );
    args.extend(video_encode_args(encoder));
    args.extend(["-f", "null", "-"].map(String::from));
    let status = command(ffmpeg)
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    matches!(
        tokio::time::timeout(std::time::Duration::from_secs(15), status).await,
        Ok(Ok(s)) if s.success()
    )
}

pub async fn detect_encoder(ffmpeg: &Path) -> Option<String> {
    for enc in ENCODER_CANDIDATES {
        if encoder_works(ffmpeg, enc).await {
            tracing::info!("using video encoder {enc}");
            return Some(enc.to_string());
        }
    }
    None
}

fn video_encode_args(encoder: &str) -> Vec<String> {
    let a: &[&str] = match encoder {
        "h264_vaapi" => &[
            "-vf",
            "format=nv12,hwupload",
            "-c:v",
            "h264_vaapi",
            "-b:v",
            "6M",
        ],
        "h264_qsv" => &["-pix_fmt", "nv12", "-c:v", "h264_qsv", "-b:v", "6M"],
        "h264_nvenc" => &[
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "h264_nvenc",
            "-preset",
            "p4",
            "-b:v",
            "6M",
        ],
        "libx264" => &[
            "-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20",
        ],
        other => {
            return vec![
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-c:v".into(),
                other.into(),
                "-b:v".into(),
                "6M".into(),
            ];
        }
    };
    a.iter().map(|s| s.to_string()).collect()
}

const KEYFRAME_MARGIN: f64 = 0.2;

pub struct PlayArgs<'a> {
    pub input: &'a str,
    pub headers: &'a BTreeMap<String, String>,
    pub start: f64,
    pub copy_video: bool,
    pub encoder: &'a str,
    pub audio: usize,
}

pub fn ffmpeg_args(p: &PlayArgs) -> Vec<String> {
    let mut a: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into()];
    if !p.copy_video && p.encoder == "h264_vaapi" {
        a.extend(["-vaapi_device".into(), VAAPI_DEVICE.into()]);
    }
    a.extend(header_args(p.headers));
    if p.input.starts_with("http") {
        a.extend(["-reconnect", "1", "-reconnect_streamed", "1"].map(String::from));
    }
    if p.start > 0.0 {
        // A copied stream starts at a keyframe. ffmpeg looks for it a little before the time it's
        // given, so asking for the exact time of a keyframe would start at the one before.
        let margin = if p.copy_video { KEYFRAME_MARGIN } else { 0.0 };
        a.extend(["-ss".into(), format!("{:.3}", p.start + margin)]);
    }
    a.extend([
        "-i".into(),
        p.input.into(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        format!("0:a:{}?", p.audio),
        "-sn".into(),
        "-dn".into(),
    ]);
    if p.copy_video {
        a.extend(["-c:v", "copy"].map(String::from));
    } else {
        a.extend(video_encode_args(p.encoder));
        a.extend(["-g", "48"].map(String::from));
    }
    a.extend(
        [
            "-c:a",
            "aac",
            "-ac",
            "2",
            "-b:a",
            "192k",
            "-f",
            "mp4",
            "-movflags",
            "frag_keyframe+empty_moov+default_base_moof",
            "pipe:1",
        ]
        .map(String::from),
    );
    a
}

fn header_args(headers: &BTreeMap<String, String>) -> Vec<String> {
    if headers.is_empty() {
        return vec![];
    }
    let h: String = headers
        .iter()
        .map(|(k, v)| format!("{k}: {v}\r\n"))
        .collect();
    vec!["-headers".into(), h]
}

pub async fn probe(
    ffprobe: &Path,
    input: &str,
    headers: &BTreeMap<String, String>,
) -> anyhow::Result<ProbeInfo> {
    let mut args = vec!["-v".to_string(), "error".into()];
    args.extend(header_args(headers));
    args.extend(["-print_format", "json", "-show_format", "-show_streams"].map(String::from));
    args.push(input.into());
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(120),
        command(ffprobe).args(&args).output(),
    )
    .await
    .context("The video didn't start within 2 minutes. If it's a torrent, it may have no seeders right now; try another release")??;
    if !out.status.success() {
        tracing::warn!(
            "ffprobe failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
        bail!(
            "This video couldn't be opened. The file may be incomplete, damaged or in a format yomimi can't play."
        );
    }
    parse_probe(&serde_json::from_slice(&out.stdout)?)
}

pub fn parse_probe(v: &Value) -> anyhow::Result<ProbeInfo> {
    let streams = v["streams"]
        .as_array()
        .context("ffprobe output has no streams")?;
    let video = streams.iter().find(|s| {
        s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0
    });
    let audio = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .enumerate()
        .map(|(index, s)| AudioTrack {
            index,
            codec: s["codec_name"].as_str().unwrap_or("?").into(),
            language: s["tags"]["language"].as_str().map(String::from),
            title: s["tags"]["title"].as_str().map(String::from),
            channels: s["channels"].as_i64(),
        })
        .collect();
    let codec = video
        .and_then(|s| s["codec_name"].as_str())
        .map(String::from);
    let pix_fmt = video.and_then(|s| s["pix_fmt"].as_str()).map(String::from);
    let profile = video.and_then(|s| s["profile"].as_str()).unwrap_or("");
    let copy_video = codec.as_deref() == Some("h264")
        && matches!(pix_fmt.as_deref(), Some("yuv420p" | "yuvj420p"))
        && !profile.contains("10");
    Ok(ProbeInfo {
        duration: v["format"]["duration"]
            .as_str()
            .and_then(|d| d.parse().ok()),
        video_codec: codec,
        pix_fmt,
        width: video.and_then(|s| s["width"].as_i64()),
        height: video.and_then(|s| s["height"].as_i64()),
        audio,
        copy_video,
    })
}

/// With `-c:v copy` the output can only start on a keyframe. Find the last one at or
/// before `t` so audio, video and the UI offset all agree.
pub async fn keyframe_before(
    ffprobe: &Path,
    input: &str,
    headers: &BTreeMap<String, String>,
    t: f64,
) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    let from = (t - 12.0).max(0.0);
    let mut args = vec!["-v".to_string(), "error".into()];
    args.extend(header_args(headers));
    args.extend([
        "-select_streams".into(),
        "v:0".into(),
        "-skip_frame".into(),
        "nokey".into(),
        "-read_intervals".into(),
        format!("{from:.3}%{:.3}", t + 0.001),
        "-show_entries".into(),
        "frame=pts_time,best_effort_timestamp_time".into(),
        "-of".into(),
        "csv=p=0".into(),
        input.into(),
    ]);
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        command(ffprobe).args(&args).output(),
    )
    .await;
    let Ok(Ok(out)) = out else { return t };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split(',').find_map(|f| f.trim().parse::<f64>().ok()))
        .filter(|k| *k <= t + 0.001)
        .fold(None, |acc: Option<f64>, k| {
            Some(acc.map_or(k, |a| a.max(k)))
        })
        .unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn copy_only_for_8bit_h264() {
        let mk = |codec: &str, pix: &str, profile: &str| {
            json!({ "format": { "duration": "1420.5" }, "streams": [
                { "codec_type": "video", "codec_name": codec, "pix_fmt": pix, "profile": profile, "width": 1920, "height": 1080 },
                { "codec_type": "audio", "codec_name": "flac", "channels": 2, "tags": { "language": "jpn" } },
                { "codec_type": "audio", "codec_name": "aac", "channels": 6, "tags": { "language": "eng" } }
            ]})
        };
        let p = parse_probe(&mk("h264", "yuv420p", "High")).unwrap();
        assert!(p.copy_video);
        assert_eq!(p.duration, Some(1420.5));
        assert_eq!(p.audio.len(), 2);
        assert_eq!(p.audio[1].language.as_deref(), Some("eng"));
        assert!(
            !parse_probe(&mk("h264", "yuv420p10le", "High 10"))
                .unwrap()
                .copy_video
        );
        assert!(
            !parse_probe(&mk("hevc", "yuv420p", "Main"))
                .unwrap()
                .copy_video
        );
    }

    #[test]
    fn args_for_copy_and_transcode() {
        let h = BTreeMap::new();
        let a = ffmpeg_args(&PlayArgs {
            input: "http://x",
            headers: &h,
            start: 12.5,
            copy_video: true,
            encoder: "libx264",
            audio: 1,
        });
        let s = a.join(" ");
        assert!(s.contains("-ss 12.700 -i http://x"));
        assert!(s.contains("-map 0:a:1?"));
        assert!(s.contains("-c:v copy"));
        assert!(s.ends_with("frag_keyframe+empty_moov+default_base_moof pipe:1"));
        let a = ffmpeg_args(&PlayArgs {
            input: "/f.mkv",
            headers: &h,
            start: 0.0,
            copy_video: false,
            encoder: "h264_vaapi",
            audio: 0,
        });
        let s = a.join(" ");
        assert!(s.starts_with("-hide_banner -loglevel error -vaapi_device"));
        assert!(s.contains("hwupload -c:v h264_vaapi"));
        assert!(!s.contains("-ss"));
    }
}
