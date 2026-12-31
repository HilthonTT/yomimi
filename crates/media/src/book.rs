use std::borrow::Cow;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::Context;

/// A page image, in memory or on disk. Writers load one page at a time, so a long book
/// made of files never has to fit in memory.
pub trait PageBytes {
    fn bytes(&self) -> anyhow::Result<Cow<'_, [u8]>>;
}

impl PageBytes for Vec<u8> {
    fn bytes(&self) -> anyhow::Result<Cow<'_, [u8]>> {
        Ok(Cow::Borrowed(self))
    }
}

impl PageBytes for PathBuf {
    fn bytes(&self) -> anyhow::Result<Cow<'_, [u8]>> {
        Ok(Cow::Owned(std::fs::read(self).with_context(|| {
            format!("couldn't read the saved page {}", self.display())
        })?))
    }
}

pub struct BookChapter<P = Vec<u8>> {
    pub title: String,
    pub pages: Vec<P>,
}

pub struct Book<'a, P = Vec<u8>> {
    pub title: &'a str,
    pub language: &'a str,
    pub rtl: bool,
    pub chapters: &'a [BookChapter<P>],
}

/// A chapter's folder inside an archive.
pub fn bundle_folder(index: usize, title: &str) -> String {
    format!("{:03} - {}", index + 1, yomimi_core::archive_name(title))
}

/// A chapter's folder on disk, where names can't be as long.
pub fn bundle_dir(index: usize, title: &str) -> String {
    format!("{:03} - {}", index + 1, yomimi_core::safe_name(title))
}

pub(crate) fn part_path(path: &Path) -> PathBuf {
    // Not the real name: a long one would no longer fit with more added to it.
    path.with_file_name(format!(".{}.part", uuid::Uuid::new_v4().simple()))
}

pub(crate) fn write_atomic(
    path: &Path,
    f: impl FnOnce(BufWriter<std::fs::File>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let dir = path.parent().context("output path has no folder")?;
    std::fs::create_dir_all(dir)?;
    let tmp = part_path(path);
    let res = std::fs::File::create(&tmp)
        .map_err(anyhow::Error::from)
        .and_then(|file| f(BufWriter::new(file)));
    if let Err(e) = res.and_then(|_| std::fs::rename(&tmp, path).map_err(Into::into)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// XML has no way to write most control characters.
pub(crate) fn xml_char(c: &char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.chars()
        .filter(xml_char)
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imgsize::fixtures::jpeg;

    #[test]
    fn xml_drops_control_characters() {
        assert_eq!(xml_escape("a\u{8}b & \"c\"\n"), "ab &amp; &quot;c&quot;\n");
    }

    #[test]
    fn every_format_writes_the_same_from_files_as_from_memory() {
        let dir =
            std::env::temp_dir().join(format!("yomimi-book-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let images = [jpeg(600, 900), jpeg(640, 960)];
        // Saved pages have no extension; the format comes from their content.
        let files: Vec<PathBuf> = (0..images.len())
            .map(|i| dir.join(format!("{i:06}")))
            .collect();
        for (path, bytes) in files.iter().zip(&images) {
            std::fs::write(path, bytes).unwrap();
        }
        let memory = [BookChapter {
            title: "One".into(),
            pages: images.to_vec(),
        }];
        let disk = [BookChapter {
            title: "One".into(),
            pages: files.clone(),
        }];
        let same = |a: &str, b: &str| {
            assert_eq!(
                std::fs::read(dir.join(a)).unwrap(),
                std::fs::read(dir.join(b)).unwrap(),
                "{a}"
            )
        };

        crate::cbz::write_cbz_bundle(&dir.join("m.cbz"), &memory, "<ComicInfo/>").unwrap();
        crate::cbz::write_cbz_bundle(&dir.join("d.cbz"), &disk, "<ComicInfo/>").unwrap();
        for (i, image) in images.iter().enumerate() {
            assert_eq!(
                &crate::cbz::read_page(&dir.join("m.cbz"), i).unwrap(),
                image
            );
            assert_eq!(
                &crate::cbz::read_page(&dir.join("d.cbz"), i).unwrap(),
                image
            );
        }

        crate::pdf::write_pdf(
            &dir.join("m.pdf"),
            &Book {
                title: "T",
                language: "en",
                rtl: true,
                chapters: &memory,
            },
        )
        .unwrap();
        crate::pdf::write_pdf(
            &dir.join("d.pdf"),
            &Book {
                title: "T",
                language: "en",
                rtl: true,
                chapters: &disk,
            },
        )
        .unwrap();
        same("m.pdf", "d.pdf");

        crate::raw::write_raw(&dir.join("raw"), &disk, false).unwrap();
        assert_eq!(std::fs::read(dir.join("raw/001.jpg")).unwrap(), images[1]);

        crate::epub::write_epub(
            &dir.join("d.epub"),
            &Book {
                title: "T",
                language: "en",
                rtl: true,
                chapters: &disk,
            },
        )
        .unwrap();
        let mut zip =
            zip::ZipArchive::new(std::fs::File::open(dir.join("d.epub")).unwrap()).unwrap();
        assert_eq!(
            zip.by_name("OEBPS/images/00002.jpg").unwrap().size(),
            images[1].len() as u64
        );

        std::fs::remove_file(&files[1]).unwrap();
        assert!(crate::cbz::write_cbz(&dir.join("broken.cbz"), &files, "").is_err());
        assert!(
            !dir.join("broken.cbz").exists(),
            "a missing page must not leave a half-written book"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
