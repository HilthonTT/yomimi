//! A small, streaming Matroska reader that only cares about subtitle tracks and font
//! attachments. Video and audio blocks are skipped with seeks, so it can run against a
//! torrent that is still downloading.

use std::io::{BufReader, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, bail};
use yomimi_core::SubtitleTrack;

use crate::subs::{self, SubtitleStore};

mod id {
    pub const EBML: u32 = 0x1A45_DFA3;
    pub const SEGMENT: u32 = 0x1853_8067;
    pub const SEEK_HEAD: u32 = 0x114D_9B74;
    pub const SEEK: u32 = 0x4DBB;
    pub const SEEK_ID: u32 = 0x53AB;
    pub const SEEK_POSITION: u32 = 0x53AC;
    pub const INFO: u32 = 0x1549_A966;
    pub const TIMESTAMP_SCALE: u32 = 0x2A_D7B1;
    pub const TRACKS: u32 = 0x1654_AE6B;
    pub const TRACK_ENTRY: u32 = 0xAE;
    pub const TRACK_NUMBER: u32 = 0xD7;
    pub const TRACK_TYPE: u32 = 0x83;
    pub const CODEC_ID: u32 = 0x86;
    pub const CODEC_PRIVATE: u32 = 0x63A2;
    pub const NAME: u32 = 0x536E;
    pub const LANGUAGE: u32 = 0x22_B59C;
    pub const LANGUAGE_BCP47: u32 = 0x22_B59D;
    pub const FLAG_DEFAULT: u32 = 0x88;
    pub const FLAG_FORCED: u32 = 0x55AA;
    pub const CONTENT_ENCODINGS: u32 = 0x6D80;
    pub const CONTENT_ENCODING: u32 = 0x6240;
    pub const CONTENT_COMPRESSION: u32 = 0x5034;
    pub const CONTENT_COMP_ALGO: u32 = 0x4254;
    pub const CONTENT_COMP_SETTINGS: u32 = 0x4255;
    pub const ATTACHMENTS: u32 = 0x1941_A469;
    pub const ATTACHED_FILE: u32 = 0x61A7;
    pub const FILE_NAME: u32 = 0x466E;
    pub const FILE_MIME: u32 = 0x4660;
    pub const FILE_DATA: u32 = 0x465C;
    pub const CLUSTER: u32 = 0x1F43_B675;
    pub const TIMESTAMP: u32 = 0xE7;
    pub const SIMPLE_BLOCK: u32 = 0xA3;
    pub const BLOCK_GROUP: u32 = 0xA0;
    pub const BLOCK: u32 = 0xA1;
    pub const BLOCK_DURATION: u32 = 0x9B;
    pub const CUES: u32 = 0x1C53_BB6B;
    pub const CHAPTERS: u32 = 0x1043_A770;
    pub const TAGS: u32 = 0x1254_C367;

    pub const TOP_LEVEL: [u32; 8] = [
        SEEK_HEAD,
        INFO,
        TRACKS,
        ATTACHMENTS,
        CLUSTER,
        CUES,
        CHAPTERS,
        TAGS,
    ];
}

const UNKNOWN: u64 = u64::MAX;
const MAX_BLOCK: u64 = 4 * 1024 * 1024;
const MAX_ATTACHMENT: u64 = 64 * 1024 * 1024;
const DEFAULT_DURATION_MS: i64 = 4000;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ass,
    Text,
}

#[derive(Clone)]
struct SubTrack {
    number: u64,
    kind: Kind,
    zlib: bool,
    strip: Vec<u8>,
}

struct Reader<R: Read + Seek> {
    r: BufReader<R>,
    scale_ns: u64,
    tracks: Vec<SubTrack>,
    segment_start: u64,
    attachments_at: Option<u64>,
    attachments_done: bool,
}

pub fn is_font(name: &str, mime: &str) -> bool {
    let n = name.to_ascii_lowercase();
    mime.contains("font")
        || mime.contains("opentype")
        || mime.contains("truetype")
        || [".ttf", ".otf", ".ttc", ".woff", ".woff2"]
            .iter()
            .any(|e| n.ends_with(e))
}

/// Reads the whole file, filling `store`. Returns early when `cancel` is set.
pub fn extract<R: Read + Seek>(
    reader: R,
    store: &SubtitleStore,
    cancel: &AtomicBool,
) -> anyhow::Result<()> {
    let mut m = Reader {
        r: BufReader::with_capacity(64 * 1024, reader),
        scale_ns: 1_000_000,
        tracks: vec![],
        segment_start: 0,
        attachments_at: None,
        attachments_done: false,
    };
    let res = m.run(store, cancel);
    store.set_complete();
    res
}

impl<R: Read + Seek> Reader<R> {
    fn pos(&mut self) -> anyhow::Result<u64> {
        Ok(self.r.stream_position()?)
    }

    fn skip(&mut self, n: u64) -> anyhow::Result<()> {
        if n < 64 * 1024 {
            self.r.seek_relative(n as i64)?;
        } else {
            self.r.seek(SeekFrom::Current(n as i64))?;
        }
        Ok(())
    }

    fn byte(&mut self) -> std::io::Result<u8> {
        let mut b = [0u8; 1];
        self.r.read_exact(&mut b)?;
        Ok(b[0])
    }

    /// EBML variable-length integer. `keep_marker` for element IDs.
    fn vint(&mut self, keep_marker: bool) -> std::io::Result<(u64, usize)> {
        let first = self.byte()?;
        let len = first.leading_zeros() as usize + 1;
        if len > 8 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid EBML vint",
            ));
        }
        let mut v = if keep_marker {
            first as u64
        } else {
            (first as u64) & (0xFF >> len)
        };
        let mut all_ones = v == (0xFF >> len) as u64;
        for _ in 1..len {
            let b = self.byte()?;
            all_ones &= b == 0xFF;
            v = (v << 8) | b as u64;
        }
        if !keep_marker && all_ones {
            return Ok((UNKNOWN, len));
        }
        Ok((v, len))
    }

    fn header(&mut self) -> std::io::Result<(u32, u64)> {
        let (id, _) = self.vint(true)?;
        let (size, _) = self.vint(false)?;
        Ok((id as u32, size))
    }

    fn bytes(&mut self, size: u64, max: u64) -> anyhow::Result<Vec<u8>> {
        if size > max {
            bail!("element too large ({size} bytes)");
        }
        let mut v = vec![0u8; size as usize];
        self.r.read_exact(&mut v)?;
        Ok(v)
    }

    fn uint(&mut self, size: u64) -> anyhow::Result<u64> {
        Ok(self
            .bytes(size, 8)?
            .into_iter()
            .fold(0u64, |a, b| (a << 8) | b as u64))
    }

    fn string(&mut self, size: u64) -> anyhow::Result<String> {
        let b = self.bytes(size, 1024 * 1024)?;
        Ok(String::from_utf8_lossy(&b)
            .trim_end_matches('\0')
            .to_string())
    }

    /// Calls `f(id, size)` for each child until `end`. `f` must consume exactly `size` bytes.
    fn children(
        &mut self,
        end: u64,
        mut f: impl FnMut(&mut Self, u32, u64) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        while self.pos()? < end {
            let (id, size) = self.header()?;
            if size == UNKNOWN {
                bail!("unknown-size child element {id:#x}");
            }
            f(self, id, size)?;
        }
        Ok(())
    }

    fn run(&mut self, store: &SubtitleStore, cancel: &AtomicBool) -> anyhow::Result<()> {
        let (id, size) = self.header()?;
        if id != id::EBML {
            bail!("not a Matroska file");
        }
        if size == UNKNOWN {
            bail!("unknown-size EBML header");
        }
        self.skip(size)?;
        let (id, seg_size) = self.header()?;
        if id != id::SEGMENT {
            bail!("missing Segment");
        }
        self.segment_start = self.pos()?;
        let seg_end = if seg_size == UNKNOWN {
            UNKNOWN
        } else {
            self.segment_start + seg_size
        };

        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let start = self.pos()?;
            if start >= seg_end {
                return Ok(());
            }
            let (id, size) = match self.header() {
                Ok(h) => h,
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            let body = self.pos()?;
            if size == UNKNOWN && id != id::CLUSTER {
                bail!("unknown-size element {id:#x}");
            }
            match id {
                id::SEEK_HEAD => self.seek_head(body + size)?,
                id::INFO => self.info(body + size)?,
                id::TRACKS => self.tracks(body + size, store)?,
                id::ATTACHMENTS => {
                    self.attachments(body + size, store)?;
                    self.attachments_done = true;
                }
                id::CLUSTER => {
                    if self.tracks.is_empty() && self.attachments_done {
                        // Nothing to extract from the clusters.
                        return Ok(());
                    }
                    self.fetch_attachments_early(store)?;
                    self.cluster(size, cancel, store)?;
                    continue;
                }
                _ => {}
            }
            let end = body + size;
            if self.pos()? != end {
                self.r.seek(SeekFrom::Start(end))?;
            }
        }
    }

    fn seek_head(&mut self, end: u64) -> anyhow::Result<()> {
        self.children(end, |m, id, size| {
            if id != id::SEEK {
                return m.skip(size);
            }
            let (mut target, mut pos) = (0u64, None);
            let e = m.pos()? + size;
            m.children(e, |m, id, size| {
                match id {
                    id::SEEK_ID => target = m.uint(size)?,
                    id::SEEK_POSITION => pos = Some(m.uint(size)?),
                    _ => m.skip(size)?,
                }
                Ok(())
            })?;
            if target == id::ATTACHMENTS as u64 {
                m.attachments_at = pos;
            }
            Ok(())
        })
    }

    /// Fonts are often stored after the clusters; jump there once so subtitles render
    /// with the right fonts from the start.
    fn fetch_attachments_early(&mut self, store: &SubtitleStore) -> anyhow::Result<()> {
        if self.attachments_done {
            return Ok(());
        }
        self.attachments_done = true;
        let Some(rel) = self.attachments_at else {
            return Ok(());
        };
        let here = self.pos()?;
        let at = self.segment_start + rel;
        if at <= here {
            return Ok(());
        }
        self.r.seek(SeekFrom::Start(at))?;
        let res = (|| {
            let (id, size) = self.header()?;
            if id == id::ATTACHMENTS && size != UNKNOWN {
                let body = self.pos()?;
                self.attachments(body + size, store)?;
            }
            anyhow::Ok(())
        })();
        if let Err(e) = res {
            tracing::debug!("could not read attachments early: {e:#}");
        }
        self.r.seek(SeekFrom::Start(here))?;
        Ok(())
    }

    fn info(&mut self, end: u64) -> anyhow::Result<()> {
        self.children(end, |m, id, size| {
            if id == id::TIMESTAMP_SCALE {
                m.scale_ns = m.uint(size)?.max(1);
                Ok(())
            } else {
                m.skip(size)
            }
        })
    }

    fn tracks(&mut self, end: u64, store: &SubtitleStore) -> anyhow::Result<()> {
        self.children(end, |m, id, size| {
            if id != id::TRACK_ENTRY {
                return m.skip(size);
            }
            let e = m.pos()? + size;
            // FlagDefault is 1 when absent, and muxers usually leave it out for default tracks.
            let mut t = RawTrack {
                default: true,
                ..RawTrack::default()
            };
            m.children(e, |m, id, size| {
                match id {
                    id::TRACK_NUMBER => t.number = m.uint(size)?,
                    id::TRACK_TYPE => t.kind = m.uint(size)?,
                    id::CODEC_ID => t.codec = m.string(size)?,
                    id::CODEC_PRIVATE => t.private = m.bytes(size, 4 * 1024 * 1024)?,
                    id::NAME => t.name = Some(m.string(size)?),
                    id::LANGUAGE => t.language = t.language.take().or(Some(m.string(size)?)),
                    id::LANGUAGE_BCP47 => t.language = Some(m.string(size)?),
                    id::FLAG_DEFAULT => t.default = m.uint(size)? != 0,
                    id::FLAG_FORCED => t.forced = m.uint(size)? != 0,
                    id::CONTENT_ENCODINGS => {
                        let e = m.pos()? + size;
                        m.encodings(e, &mut t)?
                    }
                    _ => m.skip(size)?,
                }
                Ok(())
            })?;
            if t.kind != 0x11 {
                return Ok(());
            }
            let kind = match t.codec.as_str() {
                "S_TEXT/ASS" | "S_TEXT/SSA" | "S_ASS" | "S_SSA" => Kind::Ass,
                "S_TEXT/UTF8" | "S_TEXT/WEBVTT" | "S_TEXT/ASCII" => Kind::Text,
                other => {
                    tracing::debug!("skipping unsupported subtitle codec {other}");
                    return Ok(());
                }
            };
            let header = match kind {
                Kind::Ass => String::from_utf8_lossy(&t.private).into_owned(),
                Kind::Text => subs::default_header(),
            };
            store.add_track(
                SubtitleTrack {
                    id: t.number,
                    codec: if kind == Kind::Ass {
                        "ass".into()
                    } else {
                        "text".into()
                    },
                    language: t.language.filter(|l| l != "und"),
                    title: t.name,
                    default: t.default,
                    forced: t.forced,
                },
                header,
            );
            m.tracks.push(SubTrack {
                number: t.number,
                kind,
                zlib: t.zlib,
                strip: t.strip,
            });
            Ok(())
        })
    }

    fn encodings(&mut self, end: u64, t: &mut RawTrack) -> anyhow::Result<()> {
        self.children(end, |m, id, size| {
            if id != id::CONTENT_ENCODING {
                return m.skip(size);
            }
            let e = m.pos()? + size;
            m.children(e, |m, id, size| {
                if id != id::CONTENT_COMPRESSION {
                    return m.skip(size);
                }
                let e = m.pos()? + size;
                let mut algo = 0;
                let mut settings = vec![];
                m.children(e, |m, id, size| {
                    match id {
                        id::CONTENT_COMP_ALGO => algo = m.uint(size)?,
                        id::CONTENT_COMP_SETTINGS => settings = m.bytes(size, 4096)?,
                        _ => m.skip(size)?,
                    }
                    Ok(())
                })?;
                match algo {
                    0 => t.zlib = true,
                    3 => t.strip = settings,
                    _ => {}
                }
                Ok(())
            })
        })
    }

    fn attachments(&mut self, end: u64, store: &SubtitleStore) -> anyhow::Result<()> {
        self.children(end, |m, id, size| {
            if id != id::ATTACHED_FILE {
                return m.skip(size);
            }
            let e = m.pos()? + size;
            let (mut name, mut mime, mut data) = (String::new(), String::new(), None);
            m.children(e, |m, id, size| {
                match id {
                    id::FILE_NAME => name = m.string(size)?,
                    id::FILE_MIME => mime = m.string(size)?,
                    id::FILE_DATA if size <= MAX_ATTACHMENT => {
                        data = Some(m.bytes(size, MAX_ATTACHMENT)?)
                    }
                    _ => m.skip(size)?,
                }
                Ok(())
            })?;
            if let Some(data) = data
                && is_font(&name, &mime)
            {
                let safe: String = name
                    .chars()
                    .map(|c| {
                        if c.is_alphanumeric() || ".-_ ".contains(c) {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                store.add_font(safe, data);
            }
            Ok(())
        })
    }

    fn cluster(
        &mut self,
        size: u64,
        cancel: &AtomicBool,
        store: &SubtitleStore,
    ) -> anyhow::Result<()> {
        let end = if size == UNKNOWN {
            UNKNOWN
        } else {
            self.pos()? + size
        };
        let mut cluster_ts: u64 = 0;
        while self.pos()? < end {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let start = self.pos()?;
            let (id, size) = match self.header() {
                Ok(h) => h,
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            if end == UNKNOWN && (id::TOP_LEVEL.contains(&id) || id == id::SEGMENT) {
                // The next top-level element ends an unknown-size cluster.
                self.r.seek(SeekFrom::Start(start))?;
                return Ok(());
            }
            if size == UNKNOWN {
                bail!("unknown-size element {id:#x} inside cluster");
            }
            match id {
                id::TIMESTAMP => cluster_ts = self.uint(size)?,
                id::SIMPLE_BLOCK => self.block(size, cluster_ts, None, store)?,
                id::BLOCK_GROUP => {
                    let e = self.pos()? + size;
                    let mut block: Option<(u64, Vec<u8>, i16)> = None;
                    let mut duration = None;
                    self.children(e, |m, id, size| {
                        match id {
                            id::BLOCK => block = m.read_block(size)?,
                            id::BLOCK_DURATION => duration = Some(m.uint(size)?),
                            _ => m.skip(size)?,
                        }
                        Ok(())
                    })?;
                    if let Some((track, data, rel)) = block {
                        self.emit(track, data, cluster_ts, rel, duration, store);
                    }
                }
                _ => self.skip(size)?,
            }
        }
        Ok(())
    }

    fn block(
        &mut self,
        size: u64,
        cluster_ts: u64,
        duration: Option<u64>,
        store: &SubtitleStore,
    ) -> anyhow::Result<()> {
        if let Some((track, data, rel)) = self.read_block(size)? {
            self.emit(track, data, cluster_ts, rel, duration, store);
        }
        Ok(())
    }

    /// Returns the block payload only for subtitle tracks; skips everything else.
    fn read_block(&mut self, size: u64) -> anyhow::Result<Option<(u64, Vec<u8>, i16)>> {
        let (track, n) = self.vint(false)?;
        let rest = size.checked_sub(n as u64 + 3).context("block too short")?;
        let mut hdr = [0u8; 3];
        self.r.read_exact(&mut hdr)?;
        let wanted = self.tracks.iter().any(|t| t.number == track);
        let laced = hdr[2] & 0x06 != 0;
        if !wanted || laced || rest > MAX_BLOCK {
            self.skip(rest)?;
            return Ok(None);
        }
        let rel = i16::from_be_bytes([hdr[0], hdr[1]]);
        Ok(Some((track, self.bytes(rest, MAX_BLOCK)?, rel)))
    }

    fn emit(
        &self,
        track: u64,
        mut data: Vec<u8>,
        cluster_ts: u64,
        rel: i16,
        duration: Option<u64>,
        store: &SubtitleStore,
    ) {
        let Some(t) = self.tracks.iter().find(|t| t.number == track) else {
            return;
        };
        if !t.strip.is_empty() {
            let mut v = t.strip.clone();
            v.extend_from_slice(&data);
            data = v;
        }
        if t.zlib {
            let mut out = Vec::new();
            if flate2::read::ZlibDecoder::new(&data[..])
                .read_to_end(&mut out)
                .is_err()
            {
                return;
            }
            data = out;
        }
        let to_ms = |ticks: i64| (ticks as i128 * self.scale_ns as i128 / 1_000_000) as i64;
        let start = to_ms(cluster_ts as i64 + rel as i64);
        let dur = duration
            .map(|d| to_ms(d as i64))
            .unwrap_or(DEFAULT_DURATION_MS);
        let text = String::from_utf8_lossy(&data);
        match t.kind {
            Kind::Ass => {
                if let Some((order, line)) = subs::mkv_ass_block(&text, start, dur) {
                    store.push_event(track, order, line);
                }
            }
            Kind::Text => {
                store.push_event(
                    track,
                    format!("{start}:{text}"),
                    subs::text_dialogue(&text, start, start + dur),
                );
            }
        }
    }
}

#[derive(Default)]
struct RawTrack {
    number: u64,
    kind: u64,
    codec: String,
    private: Vec<u8>,
    name: Option<String>,
    language: Option<String>,
    default: bool,
    forced: bool,
    zlib: bool,
    strip: Vec<u8>,
}

#[cfg(test)]
mod tests;
