use std::io::Write;
use std::path::{Path, PathBuf};

use crate::book::{Book, PageBytes, write_atomic, xml_escape};
use crate::cbz::{image_ext, mime_for};
use crate::imgsize::dimensions;
use crate::novel::IMAGE_MARK;

const FALLBACK_SIZE: (u32, u32) = (800, 1200);

fn utc_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

const CONTAINER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n  <rootfiles>\n    <rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n  </rootfiles>\n</container>\n";

/// `title` and `toc`, the list items, are already escaped.
fn nav_xhtml(title: &str, toc: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head><title>{title}</title></head>\n<body>\n  <nav epub:type=\"toc\" id=\"toc\">\n    <h1>{title}</h1>\n    <ol>\n{toc}    </ol>\n  </nav>\n</body>\n</html>\n"
    )
}

struct Page {
    image: String,
    xhtml: String,
    mime: &'static str,
    width: u32,
    height: u32,
}

fn page_xhtml(title: &str, image: &str, w: u32, h: u32) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head>\n<title>{}</title>\n<meta name=\"viewport\" content=\"width={w}, height={h}\"/>\n<style>html, body {{ margin: 0; padding: 0; width: {w}px; height: {h}px; overflow: hidden; }} img {{ display: block; width: {w}px; height: {h}px; }}</style>\n</head>\n<body>\n<img src=\"../images/{image}\" alt=\"\"/>\n</body>\n</html>\n",
        xml_escape(title)
    )
}

pub fn write_epub<P: PageBytes>(path: &Path, book: &Book<P>) -> anyhow::Result<()> {
    let mut pages: Vec<(usize, Page)> = vec![];
    let mut n = 0;
    for (c, chapter) in book.chapters.iter().enumerate() {
        for page in &chapter.pages {
            let bytes = page.bytes()?;
            n += 1;
            let ext = image_ext(&bytes);
            let (width, height) = dimensions(&bytes).unwrap_or(FALLBACK_SIZE);
            pages.push((
                c,
                Page {
                    image: format!("{n:05}.{ext}"),
                    xhtml: format!("p{n:05}.xhtml"),
                    mime: mime_for(ext),
                    width,
                    height,
                },
            ));
        }
    }
    if pages.is_empty() {
        anyhow::bail!("nothing to write: the chapters have no pages");
    }
    let id = uuid::Uuid::new_v4();
    let title = xml_escape(book.title);
    let direction = if book.rtl { "rtl" } else { "ltr" };
    let (first_w, first_h) = (pages[0].1.width, pages[0].1.height);

    let mut manifest = String::from(
        "    <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n",
    );
    let mut spine = String::new();
    for (i, (_, p)) in pages.iter().enumerate() {
        let cover = if i == 0 {
            " properties=\"cover-image\""
        } else {
            ""
        };
        manifest.push_str(&format!(
            "    <item id=\"img{}\" href=\"images/{}\" media-type=\"{}\"{cover}/>\n    <item id=\"page{}\" href=\"pages/{}\" media-type=\"application/xhtml+xml\"/>\n",
            i + 1, p.image, p.mime, i + 1, p.xhtml
        ));
        spine.push_str(&format!("    <itemref idref=\"page{}\"/>\n", i + 1));
    }
    let writing_mode = if book.rtl {
        "horizontal-rl"
    } else {
        "horizontal-lr"
    };
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\" prefix=\"rendition: http://www.idpf.org/vocab/rendition/#\">\n  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n    <dc:identifier id=\"bookid\">urn:uuid:{id}</dc:identifier>\n    <dc:title>{title}</dc:title>\n    <dc:language>{}</dc:language>\n    <meta property=\"dcterms:modified\">{}</meta>\n    <meta property=\"rendition:layout\">pre-paginated</meta>\n    <meta property=\"rendition:orientation\">auto</meta>\n    <meta property=\"rendition:spread\">landscape</meta>\n    <meta name=\"cover\" content=\"img1\"/>\n    <meta name=\"fixed-layout\" content=\"true\"/>\n    <meta name=\"original-resolution\" content=\"{first_w}x{first_h}\"/>\n    <meta name=\"primary-writing-mode\" content=\"{writing_mode}\"/>\n  </metadata>\n  <manifest>\n{manifest}  </manifest>\n  <spine page-progression-direction=\"{direction}\">\n{spine}  </spine>\n</package>\n",
        xml_escape(book.language),
        utc_timestamp()
    );

    let mut toc = String::new();
    for (c, chapter) in book.chapters.iter().enumerate() {
        if let Some((_, p)) = pages.iter().find(|(pc, _)| *pc == c) {
            toc.push_str(&format!(
                "      <li><a href=\"pages/{}\">{}</a></li>\n",
                p.xhtml,
                xml_escape(&chapter.title)
            ));
        }
    }
    let nav = nav_xhtml(&title, &toc);

    write_atomic(path, |file| {
        let mut zip = zip::ZipWriter::new(file);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("mimetype", stored)?;
        zip.write_all(b"application/epub+zip")?;
        zip.start_file("META-INF/container.xml", deflated)?;
        zip.write_all(CONTAINER.as_bytes())?;
        zip.start_file("OEBPS/content.opf", deflated)?;
        zip.write_all(opf.as_bytes())?;
        zip.start_file("OEBPS/nav.xhtml", deflated)?;
        zip.write_all(nav.as_bytes())?;
        let images = book.chapters.iter().flat_map(|c| c.pages.iter());
        for (i, ((c, p), image)) in pages.iter().zip(images).enumerate() {
            let page_title = format!("{} · {}", book.chapters[*c].title, i + 1);
            zip.start_file(format!("OEBPS/pages/{}", p.xhtml), deflated)?;
            zip.write_all(page_xhtml(&page_title, &p.image, p.width, p.height).as_bytes())?;
            zip.start_file(format!("OEBPS/images/{}", p.image), stored)?;
            zip.write_all(&image.bytes()?)?;
        }
        zip.finish()?.flush()?;
        Ok(())
    })
}

/// A chapter of a novel: a file with XHTML from `novel::web_to_xhtml`, and the images it uses that
/// could be fetched, by number.
pub struct TextChapter {
    pub title: String,
    pub text: PathBuf,
    pub images: Vec<(usize, PathBuf)>,
}

const TEXT_STYLE: &str = "body { margin: 5%; line-height: 1.5; }\nh2 { margin: 1em 0 1.5em; }\nimg { max-width: 100%; height: auto; }\n";

/// Puts the images' addresses in the text, and takes out the ones without an address.
fn place_images(text: &str, address: impl Fn(usize) -> Option<String>) -> String {
    let mark = format!("src=\"{IMAGE_MARK}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<img ") {
        out.push_str(&rest[..at]);
        // Text and attributes are escaped, so the next `>` is the end of the tag.
        let end = rest[at..].find('>').map_or(rest.len(), |i| at + i + 1);
        let tag = &rest[at..end];
        match tag
            .split_once(&mark)
            .and_then(|(a, b)| Some((a, b.split_once('"')?)))
        {
            None => out.push_str(tag),
            Some((before, (n, after))) => {
                if let Some(src) = n.parse().ok().and_then(&address) {
                    out.push_str(&format!("{before}src=\"{src}\"{after}"));
                }
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Writes a novel as an EPUB whose text adapts to the screen. Chapter `i` is item `i` of its spine.
pub fn write_text_epub(
    path: &Path,
    title: &str,
    language: &str,
    chapters: &[TextChapter],
) -> anyhow::Result<()> {
    if chapters.is_empty() {
        anyhow::bail!("nothing to write: there are no chapters");
    }
    let id = uuid::Uuid::new_v4();
    let (title, language) = (xml_escape(title), xml_escape(language));
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut toc = String::new();
    let mut images: Vec<Vec<(usize, String)>> = vec![];
    for (c, chapter) in chapters.iter().enumerate() {
        let n = c + 1;
        manifest.push_str(&format!("    <item id=\"chapter{n}\" href=\"text/c{n:05}.xhtml\" media-type=\"application/xhtml+xml\"/>\n"));
        spine.push_str(&format!("    <itemref idref=\"chapter{n}\"/>\n"));
        toc.push_str(&format!(
            "      <li><a href=\"text/c{n:05}.xhtml\">{}</a></li>\n",
            xml_escape(&chapter.title)
        ));
        let mut names = vec![];
        for (i, file) in &chapter.images {
            let ext = image_ext(&file.bytes()?);
            let name = format!("c{n:05}-{i:04}.{ext}");
            manifest.push_str(&format!(
                "    <item id=\"image{n}-{i}\" href=\"images/{name}\" media-type=\"{}\"/>\n",
                mime_for(ext)
            ));
            names.push((*i, name));
        }
        images.push(names);
    }
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:uuid:{id}</dc:identifier>
    <dc:title>{title}</dc:title>
    <dc:language>{language}</dc:language>
    <meta property="dcterms:modified">{}</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="style" href="style.css" media-type="text/css"/>
{manifest}  </manifest>
  <spine>
{spine}  </spine>
</package>
"#,
        utc_timestamp()
    );

    write_atomic(path, |file| {
        let mut zip = zip::ZipWriter::new(file);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("mimetype", stored)?;
        zip.write_all(b"application/epub+zip")?;
        for (name, body) in [
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf),
            ("OEBPS/nav.xhtml", &nav_xhtml(&title, &toc)),
            ("OEBPS/style.css", TEXT_STYLE),
        ] {
            zip.start_file(name, deflated)?;
            zip.write_all(body.as_bytes())?;
        }
        for (c, (chapter, names)) in chapters.iter().zip(&images).enumerate() {
            let text = String::from_utf8(chapter.text.bytes()?.into_owned())?;
            let text = place_images(&text, |i| {
                names
                    .iter()
                    .find(|(n, _)| *n == i)
                    .map(|(_, name)| format!("../images/{name}"))
            });
            let name = xml_escape(&chapter.title);
            // Many sites already start the text with the chapter's title.
            let heading = if ["<h1", "<h2", "<h3"].iter().any(|h| text.contains(h)) {
                String::new()
            } else {
                format!("<h2>{name}</h2>\n")
            };
            zip.start_file(format!("OEBPS/text/c{:05}.xhtml", c + 1), deflated)?;
            zip.write_all(
                format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="{language}" lang="{language}">
<head><title>{name}</title><link rel="stylesheet" type="text/css" href="../style.css"/></head>
<body>
{heading}{text}
</body>
</html>
"#
                )
                .as_bytes(),
            )?;
            for ((_, file), (_, name)) in chapter.images.iter().zip(names) {
                zip.start_file(format!("OEBPS/images/{name}"), stored)?;
                zip.write_all(&file.bytes()?)?;
            }
        }
        zip.finish()?.flush()?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;
    use crate::book::BookChapter;
    use crate::imgsize::fixtures::{jpeg, png};

    fn parse(s: &str) -> roxmltree::Document<'_> {
        roxmltree::Document::parse_with_options(
            s,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn read(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> String {
        let mut s = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn writes_a_valid_fixed_layout_epub() {
        let dir = std::env::temp_dir().join(format!("yomimi-epub-{}", std::process::id()));
        let path = dir.join("book.epub");
        let chapters = vec![
            BookChapter {
                title: "Chapter 1".into(),
                pages: vec![jpeg(600, 900), png(700, 1000)],
            },
            BookChapter {
                title: "Chapter 2 & more".into(),
                pages: vec![jpeg(640, 960)],
            },
        ];
        write_epub(
            &path,
            &Book {
                title: "Series <1>",
                language: "en",
                rtl: true,
                chapters: &chapters,
            },
        )
        .unwrap();

        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        {
            let first = zip.by_index(0).unwrap();
            assert_eq!(first.name().unwrap(), "mimetype");
            assert_eq!(first.compression(), zip::CompressionMethod::Stored);
        }
        assert_eq!(read(&mut zip, "mimetype"), "application/epub+zip");
        let raw = std::fs::read(&path).unwrap();
        assert_eq!(&raw[30..38], b"mimetype");
        assert_eq!(&raw[38..58], b"application/epub+zip");

        let container = read(&mut zip, "META-INF/container.xml");
        parse(&container);

        let opf = read(&mut zip, "OEBPS/content.opf");
        let doc = parse(&opf);
        let spine = doc.descendants().find(|n| n.has_tag_name("spine")).unwrap();
        assert_eq!(spine.attribute("page-progression-direction"), Some("rtl"));
        let order: Vec<&str> = spine
            .children()
            .filter(|n| n.is_element())
            .map(|n| n.attribute("idref").unwrap())
            .collect();
        assert_eq!(order, ["page1", "page2", "page3"]);
        let layout = doc
            .descendants()
            .find(|n| n.attribute("property") == Some("rendition:layout"))
            .unwrap();
        assert_eq!(layout.text(), Some("pre-paginated"));
        let hrefs: Vec<&str> = doc
            .descendants()
            .filter(|n| {
                n.has_tag_name("item") && n.attribute("id").is_some_and(|i| i.starts_with("page"))
            })
            .map(|n| n.attribute("href").unwrap())
            .collect();
        assert_eq!(
            hrefs,
            [
                "pages/p00001.xhtml",
                "pages/p00002.xhtml",
                "pages/p00003.xhtml"
            ]
        );

        let page2 = read(&mut zip, "OEBPS/pages/p00002.xhtml");
        parse(&page2);
        assert!(page2.contains("width=700, height=1000"), "{page2}");
        assert!(page2.contains("../images/00002.png"));

        let nav = read(&mut zip, "OEBPS/nav.xhtml");
        let nav_doc = parse(&nav);
        let links: Vec<(&str, String)> = nav_doc
            .descendants()
            .filter(|n| n.has_tag_name("a"))
            .map(|n| {
                (
                    n.attribute("href").unwrap(),
                    n.text().unwrap_or_default().to_string(),
                )
            })
            .collect();
        assert_eq!(
            links,
            [
                ("pages/p00001.xhtml", "Chapter 1".to_string()),
                ("pages/p00003.xhtml", "Chapter 2 & more".to_string())
            ]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writes_novels_the_reader_can_open() {
        use crate::novel::{chapter_html, is_fixed_layout, open_book, read_resource, web_to_xhtml};
        let dir = std::env::temp_dir().join(format!(
            "yomimi-epub-text-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let one = web_to_xhtml(
            "<p>Hi &amp; <i>you</i><br><img src=/a.png><img src=/gone.png>end <a href=/x>x</a>",
            Some("https://example.com/"),
        )
        .0;
        let two = web_to_xhtml("<h2>Two</h2><p>\u{d6}k", None).0;
        let chapters = [
            TextChapter {
                title: "Chapter 1: A <b>".into(),
                text: save("1", one.as_bytes()),
                images: vec![(0, save("a", &png(4, 4)))],
            },
            TextChapter {
                title: "Chapter 2".into(),
                text: save("2", two.as_bytes()),
                images: vec![],
            },
        ];
        let path = dir.join("novel.epub");
        write_text_epub(&path, "A & B", "und", &chapters).unwrap();

        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(zip.by_index(0).unwrap().name().unwrap(), "mimetype");
        for i in 0..zip.len() {
            let name = zip.by_index(i).unwrap().name().unwrap().to_string();
            if name.ends_with("ml") || name.ends_with(".opf") {
                parse(&read(&mut zip, &name));
            }
        }

        let book = open_book(&path).unwrap();
        assert!(!is_fixed_layout(&path));
        assert_eq!(
            (
                book.title.as_deref(),
                book.language.as_deref(),
                book.spine.len()
            ),
            (Some("A & B"), None, 2)
        );
        let toc: Vec<_> = book
            .toc
            .iter()
            .map(|t| (t.title.as_str(), t.chapter))
            .collect();
        assert_eq!(toc, [("Chapter 1: A <b>", 0), ("Chapter 2", 1)]);
        let html = chapter_html(&path, &book, 0, "/r/").unwrap();
        assert!(
            html.contains("<h2>Chapter 1: A &lt;b&gt;</h2>")
                && html.contains("data-external=\"https://example.com/x\""),
            "{html}"
        );
        assert_eq!(
            html.matches("<img").count(),
            1,
            "the image that couldn't be fetched is left out: {html}"
        );
        assert!(
            html.contains("src=\"/r/OEBPS/images/c00001-0000.png\""),
            "{html}"
        );
        assert_eq!(
            read_resource(&path, "OEBPS/images/c00001-0000.png").unwrap(),
            (png(4, 4), "image/png")
        );
        let html = chapter_html(&path, &book, 1, "/r/").unwrap();
        assert_eq!(html.matches("<h2>").count(), 1, "{html}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ltr_spine() {
        let dir = std::env::temp_dir().join(format!("yomimi-epub-ltr-{}", std::process::id()));
        let path = dir.join("book.epub");
        let chapters = vec![BookChapter {
            title: "One".into(),
            pages: vec![jpeg(10, 10)],
        }];
        write_epub(
            &path,
            &Book {
                title: "T",
                language: "en",
                rtl: false,
                chapters: &chapters,
            },
        )
        .unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        assert!(read(&mut zip, "OEBPS/content.opf").contains("page-progression-direction=\"ltr\""));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn timestamp_shape() {
        let t = utc_timestamp();
        assert_eq!(t.len(), 20);
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T');
    }
}
