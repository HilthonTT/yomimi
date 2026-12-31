use std::borrow::Cow;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, bail};

use crate::book::{Book, PageBytes, write_atomic};
use crate::cbz::image_ext;
use crate::imgsize::jpeg_info;

struct PdfImage<'a> {
    width: u32,
    height: u32,
    color: &'static str,
    filter: &'static str,
    decode: Option<&'static str>,
    data: Cow<'a, [u8]>,
}

fn flatten(c: u8, a: u8) -> u8 {
    ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8
}

fn deflate(raw: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut enc = flate2::write::ZlibEncoder::new(
        Vec::with_capacity(raw.len() / 2),
        flate2::Compression::default(),
    );
    enc.write_all(raw)?;
    Ok(enc.finish()?)
}

fn encode_image(bytes: &[u8]) -> anyhow::Result<PdfImage<'_>> {
    match image_ext(bytes) {
        "jpg" => {
            let info = jpeg_info(bytes).context("unreadable JPEG header")?;
            let (color, decode) = match info.components {
                1 => ("/DeviceGray", None),
                3 => ("/DeviceRGB", None),
                4 => ("/DeviceCMYK", info.adobe.then_some("[1 0 1 0 1 0 1 0]")),
                n => bail!("JPEG with {n} colour channels"),
            };
            Ok(PdfImage {
                width: info.width,
                height: info.height,
                color,
                filter: "/DCTDecode",
                decode,
                data: Cow::Borrowed(bytes),
            })
        }
        "avif" => bail!(
            "AVIF images can't be put in a PDF without native decoders; download this as CBZ, EPUB or images instead"
        ),
        _ => {
            let img = image::load_from_memory(bytes).context("couldn't decode the image")?;
            let (width, height) = (img.width(), img.height());
            let gray = !img.color().has_color();
            let alpha = img.color().has_alpha();
            let (raw, color) = if gray {
                let la = img.to_luma_alpha8();
                let raw: Vec<u8> = la
                    .pixels()
                    .map(|p| {
                        if alpha {
                            flatten(p.0[0], p.0[1])
                        } else {
                            p.0[0]
                        }
                    })
                    .collect();
                (raw, "/DeviceGray")
            } else {
                let rgba = img.to_rgba8();
                let mut raw = Vec::with_capacity((width * height * 3) as usize);
                for p in rgba.pixels() {
                    let [r, g, b, a] = p.0;
                    if alpha {
                        raw.extend([flatten(r, a), flatten(g, a), flatten(b, a)]);
                    } else {
                        raw.extend([r, g, b]);
                    }
                }
                (raw, "/DeviceRGB")
            };
            Ok(PdfImage {
                width,
                height,
                color,
                filter: "/FlateDecode",
                decode: None,
                data: Cow::Owned(deflate(&raw)?),
            })
        }
    }
}

fn text(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out.push('>');
    out
}

struct Writer<W: Write> {
    out: W,
    pos: usize,
    offsets: Vec<usize>,
}

impl<W: Write> Writer<W> {
    fn raw(&mut self, b: &[u8]) -> anyhow::Result<()> {
        self.out.write_all(b)?;
        self.pos += b.len();
        Ok(())
    }

    fn obj(&mut self, id: usize, body: &str) -> anyhow::Result<()> {
        self.offsets[id] = self.pos;
        self.raw(format!("{id} 0 obj\n{body}\nendobj\n").as_bytes())
    }

    fn stream(&mut self, id: usize, dict: &str, data: &[u8]) -> anyhow::Result<()> {
        self.offsets[id] = self.pos;
        self.raw(format!("{id} 0 obj\n<< {dict} /Length {} >>\nstream\n", data.len()).as_bytes())?;
        self.raw(data)?;
        self.raw(b"\nendstream\nendobj\n")
    }
}

pub fn write_pdf<P: PageBytes>(path: &Path, book: &Book<P>) -> anyhow::Result<()> {
    let total: usize = book.chapters.iter().map(|c| c.pages.len()).sum();
    if total == 0 {
        bail!("nothing to write: the chapters have no pages");
    }
    let (catalog, pages_id, info, outlines) = (1, 2, 3, 4);
    let outline_base = 5;
    let chapters: Vec<usize> = (0..book.chapters.len())
        .filter(|&c| !book.chapters[c].pages.is_empty())
        .collect();
    let page_base = outline_base + chapters.len();
    let count = page_base + total * 3;

    write_atomic(path, |file| {
        let mut w = Writer {
            out: file,
            pos: 0,
            offsets: vec![0; count],
        };
        w.raw(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n")?;
        let mut kids = Vec::with_capacity(total);
        let mut first_page = vec![0usize; book.chapters.len()];
        let mut k = 0;
        for (c, chapter) in book.chapters.iter().enumerate() {
            for (i, source) in chapter.pages.iter().enumerate() {
                let (page, content, image) = (
                    page_base + 3 * k,
                    page_base + 3 * k + 1,
                    page_base + 3 * k + 2,
                );
                if i == 0 {
                    first_page[c] = page;
                }
                let bytes = source.bytes()?;
                let img = encode_image(&bytes)
                    .with_context(|| format!("{}, page {}", chapter.title, i + 1))?;
                let mut dict = format!(
                    "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {} /BitsPerComponent 8 /Filter {}",
                    img.width, img.height, img.color, img.filter
                );
                if let Some(d) = img.decode {
                    dict.push_str(&format!(" /Decode {d}"));
                }
                w.stream(image, &dict, &img.data)?;
                let (width, height) = page_size(img.width as f64, img.height as f64);
                let draw = format!("q {width} 0 0 {height} 0 0 cm /Im0 Do Q");
                w.stream(content, "", draw.as_bytes())?;
                w.obj(page, &format!(
                    "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {width} {height}] /Resources << /XObject << /Im0 {image} 0 R >> >> /Contents {content} 0 R >>"
                ))?;
                kids.push(format!("{page} 0 R"));
                k += 1;
            }
        }
        for (n, &c) in chapters.iter().enumerate() {
            let id = outline_base + n;
            let mut body = format!(
                "<< /Title {} /Parent {outlines} 0 R /Dest [{} 0 R /Fit]",
                text(&book.chapters[c].title),
                first_page[c]
            );
            if n > 0 {
                body.push_str(&format!(" /Prev {} 0 R", id - 1));
            }
            if n + 1 < chapters.len() {
                body.push_str(&format!(" /Next {} 0 R", id + 1));
            }
            body.push_str(" >>");
            w.obj(id, &body)?;
        }
        w.obj(
            outlines,
            &format!(
                "<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>",
                outline_base,
                outline_base + chapters.len() - 1,
                chapters.len()
            ),
        )?;
        w.obj(
            pages_id,
            &format!(
                "<< /Type /Pages /Kids [{}] /Count {total} >>",
                kids.join(" ")
            ),
        )?;
        w.obj(
            info,
            &format!("<< /Title {} /Producer (yomimi) >>", text(book.title)),
        )?;
        let direction = if book.rtl { "/R2L" } else { "/L2R" };
        w.obj(catalog, &format!(
            "<< /Type /Catalog /Pages {pages_id} 0 R /Outlines {outlines} 0 R /ViewerPreferences << /Direction {direction} >> >>"
        ))?;
        let xref = w.pos;
        let mut table = format!("xref\n0 {count}\n0000000000 65535 f \n");
        for off in &w.offsets[1..] {
            table.push_str(&format!("{off:010} 00000 n \n"));
        }
        table.push_str(&format!("trailer\n<< /Size {count} /Root {catalog} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
        w.raw(table.as_bytes())?;
        w.out.flush()?;
        Ok(())
    })
}

/// PDF readers only have to show pages up to 14400 units on a side. Long strips are scaled down to
/// that; the image itself keeps every pixel.
fn page_size(width: f64, height: f64) -> (f64, f64) {
    let scale = (14_400.0 / width.max(height)).min(1.0);
    let side = |n: f64| (n * scale * 1000.0).round() / 1000.0;
    (side(width), side(height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookChapter;
    use crate::imgsize::fixtures::jpeg;

    fn png_rgba(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, _| image::Rgba([x as u8, 0, 0, 128]));
        let mut out = std::io::Cursor::new(vec![]);
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn count(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).filter(|w| *w == needle).count()
    }

    #[test]
    fn long_strips_fit_in_a_pdf_page() {
        assert_eq!(page_size(800.0, 1200.0), (800.0, 1200.0));
        assert_eq!(page_size(800.0, 28_800.0), (400.0, 14_400.0));
    }

    #[test]
    fn writes_one_page_per_image() {
        let dir = std::env::temp_dir().join(format!("yomimi-pdf-{}", std::process::id()));
        let path = dir.join("book.pdf");
        let chapters = vec![
            BookChapter {
                title: "Chapter 1".into(),
                pages: vec![jpeg(600, 900), png_rgba(4, 6)],
            },
            BookChapter {
                title: "第2話".into(),
                pages: vec![jpeg(640, 960)],
            },
        ];
        write_pdf(
            &path,
            &Book {
                title: "Series",
                language: "en",
                rtl: true,
                chapters: &chapters,
            },
        )
        .unwrap();
        let pdf = std::fs::read(&path).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.7"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        assert_eq!(count(&pdf, b"/Type /Page "), 3);
        assert_eq!(count(&pdf, b"/Count 3 >>"), 1);
        assert_eq!(count(&pdf, b"/Direction /R2L"), 1);
        assert_eq!(count(&pdf, b"/MediaBox [0 0 600 900]"), 1);
        assert_eq!(count(&pdf, b"/MediaBox [0 0 4 6]"), 1);
        assert_eq!(count(&pdf, b"/Filter /DCTDecode"), 2);
        assert_eq!(count(&pdf, b"/Filter /FlateDecode"), 1);

        let text = String::from_utf8_lossy(&pdf);
        let startxref: usize = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(pdf[startxref..].starts_with(b"xref\n"));
        let tail = String::from_utf8(pdf[startxref..].to_vec()).unwrap();
        let entries: Vec<&str> = tail
            .lines()
            .skip(3)
            .take_while(|l| !l.starts_with("trailer"))
            .collect();
        assert_eq!(entries.len(), 4 + 2 + 9);
        for (i, e) in entries.iter().enumerate() {
            let off: usize = e[..10].parse().unwrap();
            assert!(
                pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
                "object {}",
                i + 1
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ltr_and_avif() {
        let dir = std::env::temp_dir().join(format!("yomimi-pdf-avif-{}", std::process::id()));
        let path = dir.join("book.pdf");
        let chapters = vec![BookChapter {
            title: "One".into(),
            pages: vec![jpeg(10, 10)],
        }];
        write_pdf(
            &path,
            &Book {
                title: "T",
                language: "en",
                rtl: false,
                chapters: &chapters,
            },
        )
        .unwrap();
        assert_eq!(count(&std::fs::read(&path).unwrap(), b"/Direction /L2R"), 1);

        let avif = b"\0\0\0\x1cftypavif\0\0\0\0".to_vec();
        let chapters = vec![BookChapter {
            title: "One".into(),
            pages: vec![avif],
        }];
        let err = write_pdf(
            &dir.join("avif.pdf"),
            &Book {
                title: "T",
                language: "en",
                rtl: true,
                chapters: &chapters,
            },
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("CBZ"), "{err:#}");
        assert!(!dir.join("avif.pdf").exists());
        assert!(
            !std::fs::read_dir(&dir).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".part"))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn utf16_text() {
        assert_eq!(text("A"), "<FEFF0041>");
    }
}
