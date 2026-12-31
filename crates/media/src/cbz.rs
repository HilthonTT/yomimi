use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;

pub use crate::book::{BookChapter, PageBytes, bundle_folder};

pub struct ComicInfo<'a> {
    pub series: &'a str,
    pub number: f64,
    pub title: Option<&'a str>,
    pub summary: Option<&'a str>,
    pub genres: &'a [String],
    pub year: Option<i64>,
    pub page_count: usize,
    pub web: Option<&'a str>,
    pub manga_rtl: bool,
    pub translator: Option<&'a str>,
    pub volume: Option<&'a str>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl ComicInfo<'_> {
    pub fn to_xml(&self) -> String {
        let mut x = String::from(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\n",
        );
        let mut tag = |k: &str, v: &str| x.push_str(&format!("  <{k}>{}</{k}>\n", esc(v)));
        tag("Series", self.series);
        tag("Number", &trim_num(self.number));
        if let Some(t) = self.title {
            tag("Title", t);
        }
        if let Some(s) = self.summary {
            tag("Summary", s);
        }
        if !self.genres.is_empty() {
            tag("Genre", &self.genres.join(", "));
        }
        if let Some(y) = self.year {
            tag("Year", &y.to_string());
        }
        if let Some(v) = self.volume {
            tag("Volume", v);
        }
        if let Some(w) = self.web {
            tag("Web", w);
        }
        if let Some(t) = self.translator {
            tag("Translator", t);
            tag("ScanInformation", t);
        }
        tag("PageCount", &self.page_count.to_string());
        tag(
            "Manga",
            if self.manga_rtl {
                "YesAndRightToLeft"
            } else {
                "Yes"
            },
        );
        x.push_str("</ComicInfo>\n");
        x
    }
}

pub fn trim_num(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn image_ext(bytes: &[u8]) -> &'static str {
    match bytes {
        [0xFF, 0xD8, ..] => "jpg",
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'G', b'I', b'F', ..] => "gif",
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
        ] => "webp",
        [
            _,
            _,
            _,
            _,
            b'f',
            b't',
            b'y',
            b'p',
            b'a',
            b'v',
            b'i',
            b'f',
            ..,
        ] => "avif",
        _ => "jpg",
    }
}

pub fn looks_like_text(bytes: &[u8]) -> bool {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map_or(&[][..], |i| &bytes[i..]);
    matches!(start.first(), Some(b'<' | b'{' | b'['))
}

pub fn mime_for(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        _ => "image/jpeg",
    }
}

/// Writes to a temp file first so a crash never leaves a half-written CBZ behind.
pub fn write_cbz<P: PageBytes>(path: &Path, pages: &[P], comic_info: &str) -> anyhow::Result<()> {
    crate::book::write_atomic(path, |file| {
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (i, page) in pages.iter().enumerate() {
            let bytes = page.bytes()?;
            zip.start_file(format!("{:04}.{}", i + 1, image_ext(&bytes)), opts)?;
            zip.write_all(&bytes)?;
        }
        zip.start_file("ComicInfo.xml", opts)?;
        zip.write_all(comic_info.as_bytes())?;
        zip.finish()?.flush()?;
        Ok(())
    })
}

pub fn write_cbz_bundle<P: PageBytes>(
    path: &Path,
    chapters: &[BookChapter<P>],
    comic_info: &str,
) -> anyhow::Result<()> {
    crate::book::write_atomic(path, |file| {
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (c, chapter) in chapters.iter().enumerate() {
            let folder = bundle_folder(c, &chapter.title);
            for (i, page) in chapter.pages.iter().enumerate() {
                let bytes = page.bytes()?;
                zip.start_file(format!("{folder}/{:04}.{}", i + 1, image_ext(&bytes)), opts)?;
                zip.write_all(&bytes)?;
            }
        }
        zip.start_file("ComicInfo.xml", opts)?;
        zip.write_all(comic_info.as_bytes())?;
        zip.finish()?.flush()?;
        Ok(())
    })
}

fn in_folder(name: &str, folder: Option<&str>) -> bool {
    match folder {
        None => true,
        Some(f) => name
            .strip_prefix(f)
            .is_some_and(|rest| rest.starts_with('/') && !rest[1..].contains('/')),
    }
}

pub fn folder_page_count(path: &Path, folder: &str) -> anyhow::Result<usize> {
    let zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    Ok(sorted_images(&zip)
        .iter()
        .filter(|n| in_folder(n, Some(folder)))
        .count())
}

pub fn read_folder_page(path: &Path, folder: &str, index: usize) -> anyhow::Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let name = sorted_images(&zip)
        .into_iter()
        .filter(|n| in_folder(n, Some(folder)))
        .nth(index)
        .context("page out of range")?;
    let mut f = zip.by_name(&name)?;
    let mut v = Vec::with_capacity(f.size().min(64 * 1024 * 1024) as usize);
    f.read_to_end(&mut v)?;
    Ok(v)
}

fn is_image(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !n.starts_with("__macosx")
        && [".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif"]
            .iter()
            .any(|e| n.ends_with(e))
}

fn sorted_images<R: Read + std::io::Seek>(zip: &zip::ZipArchive<R>) -> Vec<String> {
    let mut names: Vec<String> = zip
        .file_names()
        .flatten()
        .filter(|n| is_image(n))
        .map(|n| n.into_owned())
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names
}

pub fn dir_pages(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut pages: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(is_image))
        .collect();
    pages.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    Ok(pages)
}

pub fn page_count(path: &Path) -> anyhow::Result<usize> {
    let zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    Ok(sorted_images(&zip).len())
}

pub fn read_page(path: &Path, index: usize) -> anyhow::Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let name = sorted_images(&zip)
        .into_iter()
        .nth(index)
        .context("page out of range")?;
    let mut f = zip.by_name(&name)?;
    let mut v = Vec::with_capacity(f.size().min(64 * 1024 * 1024) as usize);
    f.read_to_end(&mut v)?;
    Ok(v)
}

/// Orders `2.jpg` before `10.jpg`.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let mut parts: Vec<(String, u64)> = vec![];
        let mut text = String::new();
        let mut num = String::new();
        for c in s.chars() {
            if c.is_ascii_digit() {
                num.push(c);
            } else {
                if !num.is_empty() {
                    parts.push((std::mem::take(&mut text), num.parse().unwrap_or(0)));
                    num.clear();
                }
                text.push(c);
            }
        }
        parts.push((text, num.parse().unwrap_or(0)));
        parts
    };
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("yomimi-cbz-{}", std::process::id()));
        let path = dir.join("ch.cbz");
        let png = b"\x89PNG\r\n\x1a\nxx".to_vec();
        let jpg = vec![0xFF, 0xD8, 1, 2];
        let info = ComicInfo {
            series: "A & B",
            number: 3.5,
            title: None,
            summary: Some("<x>"),
            genres: &["Action".into()],
            year: Some(2020),
            page_count: 2,
            web: None,
            manga_rtl: true,
            translator: Some("G & H"),
            volume: None,
        };
        let xml = info.to_xml();
        assert!(xml.contains("<Series>A &amp; B</Series>"));
        assert!(xml.contains("<Number>3.5</Number>"));
        assert!(xml.contains("<Translator>G &amp; H</Translator>"));
        write_cbz(&path, &[jpg.clone(), png.clone()], &xml).unwrap();
        assert_eq!(page_count(&path).unwrap(), 2);
        assert_eq!(read_page(&path, 1).unwrap(), png);
        assert_eq!(read_page(&path, 0).unwrap(), jpg);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bundle_has_one_folder_per_chapter() {
        let dir = std::env::temp_dir().join(format!("yomimi-cbz-bundle-{}", std::process::id()));
        let path = dir.join("bundle.cbz");
        let jpg = vec![0xFF, 0xD8, 1, 2];
        let png = b"\x89PNG\r\n\x1a\nxx".to_vec();
        let chapters = vec![
            BookChapter {
                title: "Chapter 1".into(),
                pages: vec![jpg.clone(), jpg.clone()],
            },
            BookChapter {
                title: "Chapter 2: A/B".into(),
                pages: vec![png.clone()],
            },
        ];
        write_cbz_bundle(&path, &chapters, "<ComicInfo/>").unwrap();
        let zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut names: Vec<_> = zip.file_names().flatten().collect();
        names.sort();
        assert_eq!(
            names,
            [
                "001 - Chapter 1/0001.jpg",
                "001 - Chapter 1/0002.jpg",
                "002 - Chapter 2_ A_B/0001.png",
                "ComicInfo.xml"
            ]
        );
        assert_eq!(page_count(&path).unwrap(), 3);
        let f2 = bundle_folder(1, "Chapter 2: A/B");
        assert_eq!(folder_page_count(&path, &f2).unwrap(), 1);
        assert_eq!(read_folder_page(&path, &f2, 0).unwrap(), png);
        assert_eq!(
            folder_page_count(&path, &bundle_folder(0, "Chapter 1")).unwrap(),
            2
        );
        assert!(
            !dir.read_dir().unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".part"))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["p10.jpg", "p2.jpg", "p1.jpg"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["p1.jpg", "p2.jpg", "p10.jpg"]);
    }
}
