use std::io::{Cursor, Write};
use std::sync::atomic::AtomicBool;

use super::*;

fn id_bytes(id: u32) -> Vec<u8> {
    let b = id.to_be_bytes();
    let skip = b.iter().position(|x| *x != 0).unwrap();
    b[skip..].to_vec()
}

fn el(id: u32, payload: &[u8]) -> Vec<u8> {
    let mut v = id_bytes(id);
    v.push(0x01); // 8-byte size
    v.extend_from_slice(&(payload.len() as u64).to_be_bytes()[1..]);
    v.extend_from_slice(payload);
    v
}

fn unknown(id: u32, payload: &[u8]) -> Vec<u8> {
    let mut v = id_bytes(id);
    v.push(0xFF);
    v.extend_from_slice(payload);
    v
}

fn uint(id: u32, n: u64) -> Vec<u8> {
    el(id, &n.to_be_bytes())
}

fn block(track: u8, rel: i16, data: &[u8]) -> Vec<u8> {
    let mut v = vec![0x80 | track];
    v.extend_from_slice(&rel.to_be_bytes());
    v.push(0);
    v.extend_from_slice(data);
    v
}

fn sample() -> Vec<u8> {
    let ass_private = b"[Script Info]\nTitle: t\n\n[V4+ Styles]\nStyle: Default,Arial\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
    let tracks = el(
        id::TRACKS,
        &[
            el(
                id::TRACK_ENTRY,
                &[
                    uint(id::TRACK_NUMBER, 1),
                    uint(id::TRACK_TYPE, 1),
                    el(id::CODEC_ID, b"V_MPEG4/ISO/AVC"),
                ]
                .concat(),
            ),
            el(
                id::TRACK_ENTRY,
                &[
                    uint(id::TRACK_NUMBER, 2),
                    uint(id::TRACK_TYPE, 0x11),
                    el(id::CODEC_ID, b"S_TEXT/ASS"),
                    el(id::CODEC_PRIVATE, ass_private),
                    el(id::LANGUAGE, b"eng"),
                    el(id::NAME, b"Full"),
                    uint(id::FLAG_DEFAULT, 1),
                ]
                .concat(),
            ),
            el(
                id::TRACK_ENTRY,
                &[
                    uint(id::TRACK_NUMBER, 3),
                    uint(id::TRACK_TYPE, 0x11),
                    el(id::CODEC_ID, b"S_TEXT/UTF8"),
                    el(
                        id::CONTENT_ENCODINGS,
                        &el(
                            id::CONTENT_ENCODING,
                            &el(id::CONTENT_COMPRESSION, &uint(id::CONTENT_COMP_ALGO, 0)),
                        ),
                    ),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );

    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(b"<i>Hello</i>\nthere").unwrap();
    let srt = z.finish().unwrap();

    let cluster = unknown(
        id::CLUSTER,
        &[
            uint(id::TIMESTAMP, 1000),
            el(id::SIMPLE_BLOCK, &block(1, 0, &[0xAB; 5000])),
            el(
                id::BLOCK_GROUP,
                &[
                    el(id::BLOCK, &block(2, 500, b"7,0,Default,,0,0,0,,Hi, you")),
                    uint(id::BLOCK_DURATION, 2000),
                ]
                .concat(),
            ),
            el(
                id::BLOCK_GROUP,
                &[
                    el(id::BLOCK, &block(3, -250, &srt)),
                    uint(id::BLOCK_DURATION, 1000),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );
    let cues = el(id::CUES, &[0u8; 64]);
    let attachments = el(
        id::ATTACHMENTS,
        &el(
            id::ATTACHED_FILE,
            &[
                el(id::FILE_NAME, b"Font/One.ttf"),
                el(id::FILE_MIME, b"application/x-truetype-font"),
                el(id::FILE_DATA, b"FONTDATA"),
            ]
            .concat(),
        ),
    );

    let info = el(id::INFO, &uint(id::TIMESTAMP_SCALE, 1_000_000));
    // SeekHead has a fixed size, so compute the attachments offset after building it once.
    let seek_head = |pos: u64| {
        el(
            id::SEEK_HEAD,
            &el(
                id::SEEK,
                &[
                    el(id::SEEK_ID, &id_bytes(id::ATTACHMENTS)),
                    uint(id::SEEK_POSITION, pos),
                ]
                .concat(),
            ),
        )
    };
    let pre = seek_head(0).len() + info.len() + tracks.len() + cluster.len() + cues.len();
    let segment_body = [
        seek_head(pre as u64),
        info,
        tracks,
        cluster,
        cues,
        attachments,
    ]
    .concat();
    [
        el(id::EBML, &el(0x4282, b"matroska")),
        unknown(id::SEGMENT, &segment_body),
    ]
    .concat()
}

#[test]
fn extracts_tracks_events_and_fonts() {
    let store = SubtitleStore::default();
    extract(Cursor::new(sample()), &store, &AtomicBool::new(false)).unwrap();

    let s = store.snapshot(Some(2), 0);
    assert_eq!(s.tracks.len(), 2);
    assert_eq!(s.tracks[0].language.as_deref(), Some("eng"));
    assert_eq!(s.tracks[0].title.as_deref(), Some("Full"));
    assert!(s.header.unwrap().contains("Style: Default,Arial"));
    assert_eq!(
        s.events,
        vec!["Dialogue: 0,0:00:01.50,0:00:03.50,Default,,0,0,0,,Hi, you"]
    );
    assert_eq!(s.fonts, vec!["Font_One.ttf"]);
    assert_eq!(store.font("Font_One.ttf").unwrap().as_slice(), b"FONTDATA");
    assert!(s.complete);

    let s = store.snapshot(Some(3), 0);
    assert_eq!(
        s.events,
        vec!["Dialogue: 0,0:00:00.75,0:00:01.75,Default,,0,0,0,,{\\i1}Hello{\\i0}\\Nthere"]
    );
}

#[test]
fn rejects_non_matroska() {
    let store = SubtitleStore::default();
    assert!(
        extract(
            Cursor::new(b"not a video file".to_vec()),
            &store,
            &AtomicBool::new(false)
        )
        .is_err()
    );
}

#[test]
fn rejects_unknown_size_tracks() {
    let store = SubtitleStore::default();
    let file = [
        el(id::EBML, &el(0x4282, b"matroska")),
        unknown(id::SEGMENT, &unknown(id::TRACKS, &[0u8; 16])),
    ]
    .concat();
    assert!(extract(Cursor::new(file), &store, &AtomicBool::new(false)).is_err());
    assert!(store.snapshot(None, 0).complete);
}

#[test]
fn survives_damaged_files() {
    for (i, file) in crate::mutate::variants(&sample(), 3000)
        .into_iter()
        .enumerate()
    {
        let store = SubtitleStore::default();
        let res = std::panic::catch_unwind(|| {
            extract(Cursor::new(file), &store, &AtomicBool::new(false))
        });
        assert!(res.is_ok(), "variant {i} panicked");
    }
}
