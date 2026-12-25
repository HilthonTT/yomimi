fn be16(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as u32)
}

fn le16(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as u32)
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn le24(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(i)?,
        *b.get(i + 1)?,
        *b.get(i + 2)?,
        0,
    ]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JpegInfo {
    pub width: u32,
    pub height: u32,
    pub components: u8,
    pub adobe: bool,
}

pub fn jpeg_info(b: &[u8]) -> Option<JpegInfo> {
    if b.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    let mut adobe = false;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if matches!(marker, 0xD0..=0xD9 | 0x01) {
            i += 2;
            continue;
        }
        let len = be16(b, i + 2)? as usize;
        if marker == 0xEE && b.get(i + 4..i + 9) == Some(b"Adobe") {
            adobe = true;
        }
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some(JpegInfo {
                height: be16(b, i + 5)?,
                width: be16(b, i + 7)?,
                components: *b.get(i + 9)?,
                adobe,
            });
        }
        i += 2 + len;
    }
    None
}

fn webp(b: &[u8]) -> Option<(u32, u32)> {
    match b.get(12..16)? {
        b"VP8 " => {
            if b.get(23..26)? != [0x9D, 0x01, 0x2A] {
                return None;
            }
            Some((le16(b, 26)? & 0x3FFF, le16(b, 28)? & 0x3FFF))
        }
        b"VP8L" => {
            if *b.get(20)? != 0x2F {
                return None;
            }
            let bits = u32::from_le_bytes(b.get(21..25)?.try_into().ok()?);
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
        _ => None,
    }
}

fn avif(b: &[u8]) -> Option<(u32, u32)> {
    let limit = b.len().min(64 * 1024);
    let pos = b[..limit].windows(4).position(|w| w == b"ispe")?;
    Some((be32(b, pos + 8)?, be32(b, pos + 12)?))
}

pub fn dimensions(b: &[u8]) -> Option<(u32, u32)> {
    let dims = match b {
        [0xFF, 0xD8, ..] => jpeg_info(b).map(|j| (j.width, j.height)),
        [0x89, b'P', b'N', b'G', ..] => Some((be32(b, 16)?, be32(b, 20)?)),
        [b'G', b'I', b'F', b'8', ..] => Some((le16(b, 6)?, le16(b, 8)?)),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => webp(b),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => avif(b),
        _ => None,
    };
    dims.filter(|(w, h)| *w > 0 && *h > 0)
}

#[cfg(test)]
pub(crate) mod fixtures {
    pub fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        v.extend(w.to_be_bytes());
        v.extend(h.to_be_bytes());
        v.extend([8, 2, 0, 0, 0]);
        v
    }

    pub fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        v.extend(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        v.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
        v.extend(h.to_be_bytes());
        v.extend(w.to_be_bytes());
        v.extend([0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        v.extend([0xFF, 0xD9]);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_png_and_jpeg() {
        assert_eq!(dimensions(&fixtures::png(800, 1200)), Some((800, 1200)));
        assert_eq!(dimensions(&fixtures::jpeg(640, 960)), Some((640, 960)));
        let info = jpeg_info(&fixtures::jpeg(640, 960)).unwrap();
        assert_eq!(info.components, 3);
        assert!(!info.adobe);
    }

    #[test]
    fn reads_gif() {
        let mut g = b"GIF89a".to_vec();
        g.extend(300u16.to_le_bytes());
        g.extend(200u16.to_le_bytes());
        assert_eq!(dimensions(&g), Some((300, 200)));
    }

    #[test]
    fn reads_webp_variants() {
        let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0".to_vec();
        lossy.extend([0x9D, 0x01, 0x2A]);
        lossy.extend(400u16.to_le_bytes());
        lossy.extend(600u16.to_le_bytes());
        assert_eq!(dimensions(&lossy), Some((400, 600)));

        let mut lossless = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2F".to_vec();
        let bits: u32 = (99) | (199 << 14);
        lossless.extend(bits.to_le_bytes());
        assert_eq!(dimensions(&lossless), Some((100, 200)));

        let mut ext = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0".to_vec();
        ext.extend(&(1023u32.to_le_bytes()[..3]));
        ext.extend(&(767u32.to_le_bytes()[..3]));
        assert_eq!(dimensions(&ext), Some((1024, 768)));
    }

    #[test]
    fn reads_avif_ispe() {
        let mut a = b"\0\0\0\x1cftypavif".to_vec();
        a.extend([0; 16]);
        a.extend(b"\0\0\0\x14ispe\0\0\0\0");
        a.extend(500u32.to_be_bytes());
        a.extend(700u32.to_be_bytes());
        assert_eq!(dimensions(&a), Some((500, 700)));
    }

    #[test]
    fn rejects_unknown() {
        assert_eq!(dimensions(b"hello world"), None);
        assert_eq!(dimensions(&[0xFF, 0xD8]), None);
    }

    #[test]
    fn survives_damaged_headers() {
        use super::fixtures::{jpeg, png};
        for valid in [png(640, 480), jpeg(800, 1200)] {
            for b in crate::mutate::variants(&valid, 5000) {
                let _ = dimensions(&b);
                let _ = jpeg_info(&b);
            }
        }
    }
}
