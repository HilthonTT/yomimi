use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, bail};
use scraper::{ElementRef, Html, Node};
use serde::{Deserialize, Serialize};

const MAX_ENTRY: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TocEntry {
    pub title: String,
    pub chapter: usize,
    pub depth: usize,
    pub anchor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookIndex {
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
    pub spine: Vec<String>,
    pub toc: Vec<TocEntry>,
    pub cover: Option<String>,
}

fn archive(path: &Path) -> anyhow::Result<zip::ZipArchive<File>> {
    let f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    zip::ZipArchive::new(f).context("this file isn't a valid EPUB (not a zip archive)")
}

fn read_entry(zip: &mut zip::ZipArchive<File>, name: &str) -> anyhow::Result<Vec<u8>> {
    let mut e = zip
        .by_name(name)
        .with_context(|| format!("{name} is missing from the EPUB"))?;
    if e.size() > MAX_ENTRY {
        bail!("{name} is too large");
    }
    let mut buf = Vec::with_capacity(e.size() as usize);
    e.read_to_end(&mut buf)?;
    Ok(buf)
}

fn text(bytes: Vec<u8>) -> String {
    let s = String::from_utf8(bytes)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    s.trim_start_matches('\u{feff}').to_string()
}

fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(s.replace('+', "%2B").as_bytes())
        .map(|(k, v)| {
            if v.is_empty() {
                k.into_owned()
            } else {
                format!("{k}={v}")
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

pub fn resolve(base_dir: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or_default();
    let href = percent_decode(href);
    let mut parts: Vec<&str> = if href.starts_with('/') {
        vec![]
    } else {
        base_dir.split('/').filter(|p| !p.is_empty()).collect()
    };
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn local_name(n: &roxmltree::Node) -> String {
    n.tag_name().name().to_ascii_lowercase()
}

pub fn open_book(path: &Path) -> anyhow::Result<BookIndex> {
    let mut zip = archive(path)?;
    let container = text(read_entry(&mut zip, "META-INF/container.xml")?);
    let doc = parse_xml(&container).context("the EPUB's container.xml is broken")?;
    let opf_path = doc
        .descendants()
        .find(|n| local_name(n) == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .context("the EPUB doesn't say where its content is")?
        .to_string();
    let opf_text = text(read_entry(&mut zip, &opf_path)?);
    let opf = parse_xml(&opf_text).context("the EPUB's package file is broken")?;
    let base = dir_of(&opf_path);

    let meta = |name: &str| {
        opf.descendants()
            .find(|n| local_name(n) == name && n.text().is_some_and(|t| !t.trim().is_empty()))
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
    };
    let title = meta("title");
    let author = meta("creator");
    // "und" is how a book says its language isn't known.
    let language = meta("language").filter(|l| l != "und");

    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    for item in opf.descendants().filter(|n| local_name(n) == "item") {
        let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) else {
            continue;
        };
        manifest.insert(
            id.to_string(),
            (
                resolve(base, href),
                item.attribute("media-type").unwrap_or_default().to_string(),
                item.attribute("properties").unwrap_or_default().to_string(),
            ),
        );
    }

    let spine_node = opf.descendants().find(|n| local_name(n) == "spine");
    let spine: Vec<String> = spine_node
        .iter()
        .flat_map(|s| s.children().filter(|n| local_name(n) == "itemref"))
        .filter(|n| n.attribute("linear") != Some("no"))
        .filter_map(|n| manifest.get(n.attribute("idref")?))
        .filter(|(_, mt, _)| mt.contains("html") || mt.is_empty())
        .map(|(href, _, _)| href.clone())
        .collect();
    if spine.is_empty() {
        bail!("this EPUB has no readable chapters");
    }

    let cover = manifest
        .values()
        .find(|(_, mt, props)| {
            props.split_whitespace().any(|p| p == "cover-image") && mt.starts_with("image/")
        })
        .map(|(h, _, _)| h.clone())
        .or_else(|| {
            let id = opf
                .descendants()
                .find(|n| local_name(n) == "meta" && n.attribute("name") == Some("cover"))?
                .attribute("content")?;
            manifest
                .get(id)
                .filter(|(_, mt, _)| mt.starts_with("image/"))
                .map(|(h, _, _)| h.clone())
        });

    let index_of: HashMap<&str, usize> = spine
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut toc = vec![];
    if let Some((nav, _, _)) = manifest
        .values()
        .find(|(_, _, props)| props.split_whitespace().any(|p| p == "nav"))
        && let Ok(bytes) = read_entry(&mut zip, nav)
    {
        toc = nav_toc(&text(bytes), dir_of(nav), &index_of);
    }
    if toc.is_empty() {
        let ncx = spine_node
            .and_then(|s| s.attribute("toc"))
            .and_then(|id| manifest.get(id))
            .or_else(|| {
                manifest
                    .values()
                    .find(|(_, mt, _)| mt == "application/x-dtbncx+xml")
            })
            .map(|(h, _, _)| h.clone());
        if let Some(ncx) = ncx
            && let Ok(bytes) = read_entry(&mut zip, &ncx)
        {
            toc = ncx_toc(&text(bytes), dir_of(&ncx), &index_of);
        }
    }
    Ok(BookIndex {
        title,
        author,
        language,
        spine,
        toc,
        cover,
    })
}

/// Writes `<title/>` as `<title></title>`. EPUB chapters are XHTML, where any empty element can
/// close itself, but the HTML parser ignores the slash: an empty title or script would swallow
/// the rest of the chapter.
fn expand_self_closing(xhtml: &str) -> String {
    const HTML_VOID: &[&str] = &[
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
        "source", "track", "wbr",
    ];
    let mut out = String::with_capacity(xhtml.len() + 64);
    let mut rest = xhtml;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|i| i + 3)
        } else if rest.starts_with("<![CDATA[") {
            rest.find("]]>").map(|i| i + 3)
        } else if rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            let mut quote = None;
            rest.char_indices().find_map(|(i, c)| {
                match (quote, c) {
                    (None, '"' | '\'') => quote = Some(c),
                    (None, '>') => return Some(i + 1),
                    (Some(q), c) if c == q => quote = None,
                    _ => {}
                }
                None
            })
        } else {
            Some(1)
        };
        let Some(end) = end else { break };
        let tag = &rest[..end];
        let name = tag[1..]
            .split(|c: char| c.is_whitespace() || matches!(c, '/' | '>'))
            .next()
            .unwrap_or_default();
        match tag.strip_suffix("/>") {
            Some(open)
                if !name.is_empty()
                    && !tag.starts_with("<!")
                    && !HTML_VOID.contains(&name.to_ascii_lowercase().as_str()) =>
            {
                out.push_str(&format!("{open}></{name}>"));
            }
            _ => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn nav_toc(html: &str, base: &str, index_of: &HashMap<&str, usize>) -> Vec<TocEntry> {
    let doc = Html::parse_document(&expand_self_closing(html));
    let nav_sel = scraper::Selector::parse("nav").expect("static selector");
    let navs: Vec<ElementRef> = doc.select(&nav_sel).collect();
    let toc_nav = navs
        .iter()
        .find(|n| {
            n.value()
                .attrs()
                .any(|(k, v)| k.ends_with("type") && v.split_whitespace().any(|t| t == "toc"))
        })
        .or(navs.first());
    let Some(nav) = toc_nav else { return vec![] };
    let a_sel = scraper::Selector::parse("a[href]").expect("static selector");
    nav.select(&a_sel)
        .filter_map(|a| {
            let href = a.value().attr("href")?;
            let chapter = *index_of.get(resolve(base, href).as_str())?;
            let title = a
                .text()
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let depth = a
                .ancestors()
                .filter(|n| {
                    n.value()
                        .as_element()
                        .is_some_and(|e| e.name() == "ol" || e.name() == "ul")
                })
                .count()
                .saturating_sub(1);
            (!title.is_empty()).then_some(TocEntry {
                title,
                chapter,
                depth,
                anchor: fragment(href),
            })
        })
        .collect()
}

fn fragment(href: &str) -> Option<String> {
    href.split_once('#')
        .map(|(_, f)| percent_decode(f))
        .filter(|f| !f.is_empty())
}

/// Older EPUBs start their files with a DOCTYPE, which roxmltree refuses by default.
fn parse_xml(xml: &str) -> Result<roxmltree::Document<'_>, roxmltree::Error> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    roxmltree::Document::parse_with_options(xml, options)
}

fn ncx_toc(xml: &str, base: &str, index_of: &HashMap<&str, usize>) -> Vec<TocEntry> {
    let Ok(doc) = parse_xml(xml) else {
        return vec![];
    };
    doc.descendants()
        .filter(|n| local_name(n) == "navpoint")
        .filter_map(|p| {
            let title = p
                .children()
                .find(|c| local_name(c) == "navlabel")?
                .descendants()
                .find(|c| local_name(c) == "text")?
                .text()?
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let src = p
                .children()
                .find(|c| local_name(c) == "content")?
                .attribute("src")?;
            let chapter = *index_of.get(resolve(base, src).as_str())?;
            let depth = p
                .ancestors()
                .filter(|a| local_name(a) == "navpoint")
                .count()
                .saturating_sub(1);
            (!title.is_empty()).then_some(TocEntry {
                title,
                chapter,
                depth,
                anchor: fragment(src),
            })
        })
        .collect()
}

const DROP: &[&str] = &[
    "script", "style", "iframe", "object", "embed", "form", "input", "button", "select",
    "textarea", "link", "meta", "head", "title", "noscript", "template", "audio", "video",
    "canvas", "math", "frame", "frameset", "base",
];
const KEEP: &[&str] = &[
    "p",
    "div",
    "span",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "em",
    "strong",
    "b",
    "i",
    "u",
    "s",
    "sub",
    "sup",
    "br",
    "hr",
    "blockquote",
    "pre",
    "code",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "th",
    "td",
    "caption",
    "figure",
    "figcaption",
    "img",
    "a",
    "section",
    "article",
    "aside",
    "header",
    "footer",
    "ruby",
    "rt",
    "rp",
    "small",
    "big",
    "center",
    "cite",
    "q",
    "abbr",
    "mark",
    "del",
    "ins",
    "nav",
    "main",
];
const VOID: &[&str] = &["br", "hr", "img"];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

struct Ctx<'a> {
    doc_dir: &'a str,
    doc_path: &'a str,
    resources: &'a str,
    index_of: HashMap<&'a str, usize>,
    /// Set for a chapter from a website instead of a book.
    web: Option<Web>,
    /// Writes XHTML with ordinary links, for a new book, instead of HTML for the reader.
    xhtml: bool,
}

struct Web {
    page: Option<url::Url>,
    images: RefCell<Vec<String>>,
}

impl Web {
    fn link(&self, href: &str) -> Option<url::Url> {
        let href = href.trim();
        let url = match &self.page {
            Some(p) => p.join(href),
            None => url::Url::parse(href),
        };
        url.ok().filter(|u| matches!(u.scheme(), "http" | "https"))
    }
}

/// Stands for the address of an image until it's known.
pub const IMAGE_MARK: &str = "yomimi-image:";

/// Sites put the real address of an image that loads late in one of these.
const LAZY_IMAGE: &[&str] = &["data-src", "data-lazy-src", "data-original"];

impl Ctx<'_> {
    fn image_url(&self, href: &str) -> Option<String> {
        if href.starts_with("data:image/") {
            return Some(href.to_string());
        }
        if let Some(web) = &self.web {
            let url = web.link(href)?.to_string();
            let mut images = web.images.borrow_mut();
            let i = images.iter().position(|u| *u == url).unwrap_or_else(|| {
                images.push(url);
                images.len() - 1
            });
            return Some(format!("{}{i}", self.resources));
        }
        if href.contains("://") || href.starts_with("javascript:") {
            return None;
        }
        let p = resolve(self.doc_dir, href);
        let encoded: Vec<String> = p
            .split('/')
            .map(|s| {
                url::form_urlencoded::byte_serialize(s.as_bytes())
                    .collect::<String>()
                    .replace('+', "%20")
            })
            .collect();
        Some(format!("{}{}", self.resources, encoded.join("/")))
    }

    fn void_end(&self) -> &'static str {
        if self.xhtml { "/>" } else { ">" }
    }

    fn book_link(&self, href: &str) -> Option<String> {
        let href = href.trim();
        if href.len() > 1 && href.starts_with('#') {
            return Some(href.to_string());
        }
        self.web.as_ref()?.link(href).map(String::from)
    }

    fn link_attrs(&self, href: &str) -> String {
        let href = href.trim();
        if href.starts_with("http://") || href.starts_with("https://") {
            return format!(" data-external=\"{}\"", escape(href));
        }
        if let Some(anchor) = href.strip_prefix('#') {
            return format!(" data-anchor=\"{}\"", escape(&percent_decode(anchor)));
        }
        if let Some(web) = &self.web {
            return web
                .link(href)
                .map(|u| format!(" data-external=\"{}\"", escape(u.as_str())))
                .unwrap_or_default();
        }
        if href.contains("://") || href.starts_with("javascript:") || href.starts_with("mailto:") {
            return String::new();
        }
        let target = resolve(self.doc_dir, href);
        let anchor = href
            .split_once('#')
            .map(|(_, a)| percent_decode(a))
            .unwrap_or_default();
        if target == self.doc_path {
            return if anchor.is_empty() {
                String::new()
            } else {
                format!(" data-anchor=\"{}\"", escape(&anchor))
            };
        }
        match self.index_of.get(target.as_str()) {
            Some(i) if anchor.is_empty() => format!(" data-chapter=\"{i}\""),
            Some(i) => format!(" data-chapter=\"{i}\" data-anchor=\"{}\"", escape(&anchor)),
            None => String::new(),
        }
    }

    fn walk(&self, node: ego_tree::NodeRef<Node>, out: &mut String) {
        match node.value() {
            Node::Text(t) => out.push_str(&escape(t)),
            Node::Element(e) => {
                let name = e.name().to_ascii_lowercase();
                if DROP.contains(&name.as_str()) {
                    return;
                }
                if name == "svg" {
                    let href = node
                        .descendants()
                        .filter_map(|d| d.value().as_element())
                        .find(|d| d.name().eq_ignore_ascii_case("image"))
                        .and_then(|img| {
                            img.attrs()
                                .find(|(k, _)| {
                                    *k == "href" || k.ends_with(":href") || k.ends_with("href")
                                })
                                .map(|(_, v)| v.to_string())
                        });
                    if let Some(src) = href.and_then(|h| self.image_url(&h)) {
                        out.push_str(&format!(
                            "<img src=\"{}\" alt=\"\"{}",
                            escape(&src),
                            self.void_end()
                        ));
                    }
                    return;
                }
                if !KEEP.contains(&name.as_str()) {
                    for c in node.children() {
                        self.walk(c, out);
                    }
                    return;
                }
                let mut attrs = String::new();
                if let Some(id) = e.attr("id") {
                    attrs.push_str(&format!(" id=\"{}\"", escape(id)));
                }
                for k in ["lang", "dir", "colspan", "rowspan", "alt", "title"] {
                    if let Some(v) = e.attr(k) {
                        attrs.push_str(&format!(" {k}=\"{}\"", escape(v)));
                    }
                }
                if name == "img" {
                    let lazy = LAZY_IMAGE
                        .iter()
                        .filter(|_| self.web.is_some())
                        .filter_map(|k| e.attr(k));
                    match lazy.chain(e.attr("src")).find_map(|s| self.image_url(s)) {
                        Some(src) if self.xhtml => {
                            if e.attr("alt").is_none() {
                                attrs.push_str(" alt=\"\"");
                            }
                            attrs.push_str(&format!(" src=\"{}\"", escape(&src)));
                        }
                        Some(src) => {
                            attrs.push_str(&format!(" src=\"{}\" loading=\"lazy\"", escape(&src)))
                        }
                        None => return,
                    }
                }
                let tag = match name.as_str() {
                    // EPUB doesn't have these two.
                    "center" if self.xhtml => "div",
                    "big" if self.xhtml => "span",
                    "a" if !self.xhtml => "span",
                    n => n,
                };
                if name == "a" && self.xhtml {
                    if let Some(href) = e.attr("href").and_then(|h| self.book_link(h)) {
                        attrs.push_str(&format!(" href=\"{}\"", escape(&href)));
                    }
                } else if name == "a"
                    && let Some(href) = e.attr("href")
                {
                    let link = self.link_attrs(href);
                    if !link.is_empty() {
                        attrs.push_str(&link);
                        attrs.push_str(" class=\"novel-link\" role=\"link\" tabindex=\"0\"");
                    }
                }
                if VOID.contains(&tag) {
                    out.push_str(&format!("<{tag}{attrs}{}", self.void_end()));
                    return;
                }
                out.push_str(&format!("<{tag}{attrs}>"));
                for c in node.children() {
                    self.walk(c, out);
                }
                out.push_str(&format!("</{tag}>"));
            }
            _ => {
                for c in node.children() {
                    self.walk(c, out);
                }
            }
        }
    }
}

pub fn chapter_html(
    path: &Path,
    book: &BookIndex,
    index: usize,
    resources: &str,
) -> anyhow::Result<String> {
    let doc_path = book
        .spine
        .get(index)
        .context("that chapter doesn't exist")?;
    let mut zip = archive(path)?;
    let raw = text(read_entry(&mut zip, doc_path)?);
    Ok(sanitize(&raw, doc_path, &book.spine, resources))
}

pub fn sanitize(raw: &str, doc_path: &str, spine: &[String], resources: &str) -> String {
    let ctx = Ctx {
        doc_dir: dir_of(doc_path),
        doc_path,
        resources,
        index_of: spine
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i))
            .collect(),
        web: None,
        xhtml: false,
    };
    clean(raw, &ctx)
}

/// A chapter from a website made safe to show, and the images it uses. Image `i` is expected at
/// `resources` followed by `i`.
pub fn sanitize_web(raw: &str, page: Option<&str>, resources: &str) -> (String, Vec<String>) {
    clean_web(raw, page, resources, false)
}

/// The same, as XHTML for a book that `epub::write_text_epub` makes. Image `i` is at `IMAGE_MARK`
/// followed by `i`.
pub fn web_to_xhtml(raw: &str, page: Option<&str>) -> (String, Vec<String>) {
    let (html, images) = clean_web(raw, page, IMAGE_MARK, true);
    (html.chars().filter(crate::book::xml_char).collect(), images)
}

/// Whether there's anything to read besides tags and spaces.
pub fn has_text(xhtml: &str) -> bool {
    Html::parse_fragment(xhtml)
        .root_element()
        .text()
        .any(|t| !t.trim().is_empty())
}

fn clean_web(raw: &str, page: Option<&str>, resources: &str, xhtml: bool) -> (String, Vec<String>) {
    let web = Web {
        page: page.and_then(|p| url::Url::parse(p).ok()),
        images: RefCell::default(),
    };
    let ctx = Ctx {
        doc_dir: "",
        doc_path: "",
        resources,
        index_of: HashMap::new(),
        web: Some(web),
        xhtml,
    };
    let html = if raw.contains('<') {
        clean(raw, &ctx)
    } else {
        let lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());
        clean(
            &lines.map(|l| format!("<p>{l}</p>")).collect::<String>(),
            &ctx,
        )
    };
    (
        html,
        ctx.web.map(|w| w.images.into_inner()).unwrap_or_default(),
    )
}

fn clean(raw: &str, ctx: &Ctx) -> String {
    let doc = Html::parse_document(&expand_self_closing(raw));
    let body_sel = scraper::Selector::parse("body").expect("static selector");
    let mut out = String::new();
    match doc.select(&body_sel).next() {
        Some(body) => {
            for c in body.children() {
                ctx.walk(c, &mut out);
            }
        }
        None => ctx.walk(doc.tree.root(), &mut out),
    }
    out
}

pub fn read_resource(path: &Path, inner: &str) -> anyhow::Result<(Vec<u8>, &'static str)> {
    let mut zip = archive(path)?;
    let bytes = read_entry(&mut zip, inner)?;
    let ext = inner
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    };
    Ok((bytes, mime))
}

pub fn is_fixed_layout(path: &Path) -> bool {
    let Ok(mut zip) = archive(path) else {
        return false;
    };
    let Ok(container) = read_entry(&mut zip, "META-INF/container.xml").map(text) else {
        return false;
    };
    let Some(opf) = parse_xml(&container).ok().and_then(|d| {
        d.descendants()
            .find(|n| local_name(n) == "rootfile")
            .and_then(|n| n.attribute("full-path"))
            .map(String::from)
    }) else {
        return false;
    };
    read_entry(&mut zip, &opf)
        .map(text)
        .is_ok_and(|t| t.contains("pre-paginated"))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn build(dir: &Path, files: &[(&str, &str)]) -> std::path::PathBuf {
        let path = dir.join("book.epub");
        let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        path
    }

    const CONTAINER: &str = r#"<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("yomimi-novel-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn reads_a_table_of_contents_with_a_doctype() {
        let ncx = r#"<?xml version="1.0"?><!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd"><ncx><navMap><navPoint><navLabel><text>One</text></navLabel><content src="a.xhtml"/></navPoint></navMap></ncx>"#;
        let toc = ncx_toc(ncx, "", &HashMap::from([("a.xhtml", 0)]));
        assert_eq!(toc.len(), 1);
    }

    #[test]
    fn cleans_chapters_from_websites() {
        let raw = r##"<div class="c" onclick="x()"><script>bad()</script><p>One</p><img src="data:image/gif;base64,R0" data-src="/img/a.png"><img src="//cdn.example.com/b.png"><img src="/img/a.png"><img src="javascript:x"><a href="/c/2">next</a><a href="#n1">1</a><a href="javascript:x()">js</a></div>"##;
        let (html, images) = sanitize_web(raw, Some("https://example.com/c/1"), "http://h/page/k/");
        assert_eq!(
            images,
            [
                "https://example.com/img/a.png",
                "https://cdn.example.com/b.png"
            ]
        );
        assert_eq!(html.matches("http://h/page/k/0").count(), 2);
        assert_eq!(html.matches("<img").count(), 3);
        assert!(
            html.contains("data-external=\"https://example.com/c/2\"")
                && html.contains("data-anchor=\"n1\"")
        );
        assert!(
            !html.contains("script") && !html.contains("onclick") && !html.contains("bad"),
            "{html}"
        );
        // Without the page's address, relative links lead nowhere.
        assert!(sanitize_web(raw, None, "/").1.is_empty());
        assert_eq!(
            sanitize_web("One\n\n Two &amp; three", None, "/").0,
            "<p>One</p><p>Two &amp; three</p>"
        );
    }

    #[test]
    fn makes_xhtml_for_books() {
        let raw = "<center>One<br>two&nbsp;&amp; <big>three</big></center>\u{b}<p>open<img data-src=/a.png src=x.gif><img src=https://o.example/b.png alt='\"b\"'><hr><a href='/c/2?a=1&b=2'>next</a><a href='#n'>1</a><a href='javascript:x()'>js</a><script>bad()</script>";
        let (html, images) = web_to_xhtml(raw, Some("https://example.com/c/1"));
        assert_eq!(
            images,
            ["https://example.com/a.png", "https://o.example/b.png"]
        );
        let doc = format!("<body>{html}</body>");
        let doc = roxmltree::Document::parse(&doc).unwrap_or_else(|e| panic!("{e}: {html}"));
        let links: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("a"))
            .map(|n| n.attribute("href"))
            .collect();
        assert_eq!(
            links,
            [Some("https://example.com/c/2?a=1&b=2"), Some("#n"), None]
        );
        assert!(
            html.contains("<div>One<br/>two\u{a0}&amp; <span>three</span></div>")
                && !html.contains("bad"),
            "{html}"
        );
        assert!(
            html.contains("src=\"yomimi-image:0\"/>")
                && doc
                    .descendants()
                    .filter(|n| n.has_tag_name("img"))
                    .all(|n| n.attribute("alt").is_some())
        );
    }

    #[test]
    fn reads_epub3_books() {
        let dir = tmp("epub3");
        let opf = r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>The Lantern Keeper</dc:title><dc:creator>A. Writer</dc:creator><dc:language>en</dc:language></metadata>
<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="c1" href="text/ch%201.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/><item id="cov" href="img/cover.jpg" media-type="image/jpeg" properties="cover-image"/><item id="notes" href="text/notes.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/><itemref idref="notes" linear="no"/></spine></package>"#;
        let nav = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="landmarks"><ol><li><a href="text/ch2.xhtml">Skip</a></li></ol></nav><nav epub:type="toc"><ol><li><a href="text/ch%201.xhtml">Chapter  One</a><ol><li><a href="text/ch%201.xhtml#part">Part</a></li></ol></li><li><a href="text/ch2.xhtml">Chapter Two</a></li></ol></nav></body></html>"#;
        let c1 = r##"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>x</title><style>p{color:red}</style><script>alert(1)</script></head>
<body onload="evil()"><h1 class="t" style="x">One &amp; only</h1><p>Hello <em>world</em><script>bad()</script></p><img src="../img/cover.jpg" onerror="x()"/><a href="ch2.xhtml#top">next</a><a href="#part" id="part">self</a><a href="https://example.com/a">site</a><a href="javascript:alert(1)">js</a><svg><image xlink:href="../img/cover.jpg"/></svg><unknown><b>kept</b></unknown><iframe src="x">gone</iframe></body></html>"##;
        let path = build(
            &dir,
            &[
                ("mimetype", "application/epub+zip"),
                ("META-INF/container.xml", CONTAINER),
                ("OEBPS/content.opf", opf),
                ("OEBPS/nav.xhtml", nav),
                ("OEBPS/text/ch 1.xhtml", c1),
                (
                    "OEBPS/text/ch2.xhtml",
                    "<html><body><p>Two</p></body></html>",
                ),
                ("OEBPS/text/notes.xhtml", "<html><body>n</body></html>"),
                ("OEBPS/img/cover.jpg", "JPEG"),
            ],
        );
        let book = open_book(&path).unwrap();
        assert_eq!(book.title.as_deref(), Some("The Lantern Keeper"));
        assert_eq!(book.author.as_deref(), Some("A. Writer"));
        assert_eq!(
            book.spine,
            vec!["OEBPS/text/ch 1.xhtml", "OEBPS/text/ch2.xhtml"]
        );
        assert_eq!(book.cover.as_deref(), Some("OEBPS/img/cover.jpg"));
        assert_eq!(
            book.toc,
            vec![
                TocEntry {
                    title: "Chapter One".into(),
                    chapter: 0,
                    depth: 0,
                    anchor: None
                },
                TocEntry {
                    title: "Part".into(),
                    chapter: 0,
                    depth: 1,
                    anchor: Some("part".into())
                },
                TocEntry {
                    title: "Chapter Two".into(),
                    chapter: 1,
                    depth: 0,
                    anchor: None
                },
            ]
        );

        let html = chapter_html(&path, &book, 0, "http://h/book/k/").unwrap();
        assert!(html.contains("<h1>One &amp; only</h1>"), "{html}");
        assert!(html.contains("<p>Hello <em>world</em></p>"), "{html}");
        assert!(
            html.contains(r#"<img src="http://h/book/k/OEBPS/img/cover.jpg" loading="lazy">"#),
            "{html}"
        );
        assert!(
            html.contains(r#"data-chapter="1" data-anchor="top""#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span id="part" data-anchor="part""#),
            "{html}"
        );
        assert!(
            html.contains(r#"data-external="https://example.com/a""#),
            "{html}"
        );
        assert!(html.contains("<span>js</span>"), "{html}");
        assert!(
            html.contains(r#"<img src="http://h/book/k/OEBPS/img/cover.jpg" alt="">"#),
            "{html}"
        );
        assert!(html.contains("<b>kept</b>"), "{html}");
        for bad in [
            "script",
            "alert",
            "evil",
            "onerror",
            "style",
            "iframe",
            "gone",
            "class=\"t\"",
            "javascript",
        ] {
            assert!(!html.contains(bad), "{bad} leaked: {html}");
        }
        assert_eq!(
            read_resource(&path, "OEBPS/img/cover.jpg").unwrap(),
            (b"JPEG".to_vec(), "image/jpeg")
        );
        assert!(!is_fixed_layout(&path));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_epub2_tables_of_contents() {
        let dir = tmp("epub2");
        let opf = r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Old</dc:title><meta name="cover" content="c"/></metadata>
<manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="a" href="a.html" media-type="application/xhtml+xml"/><item id="b" href="b.html" media-type="application/xhtml+xml"/><item id="c" href="c.png" media-type="image/png"/></manifest>
<spine toc="ncx"><itemref idref="a"/><itemref idref="b"/></spine></package>"#;
        let ncx = r#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint id="1"><navLabel><text>First</text></navLabel><content src="a.html"/><navPoint id="2"><navLabel><text>Inner</text></navLabel><content src="a.html#x"/></navPoint></navPoint><navPoint id="3"><navLabel><text>Second</text></navLabel><content src="b.html"/></navPoint></navMap></ncx>"#;
        let path = build(
            &dir,
            &[
                ("META-INF/container.xml", CONTAINER),
                ("OEBPS/content.opf", opf),
                ("OEBPS/toc.ncx", ncx),
                ("OEBPS/a.html", "<p>A</p>"),
                ("OEBPS/b.html", "<p>B</p>"),
            ],
        );
        let book = open_book(&path).unwrap();
        assert_eq!(book.cover.as_deref(), Some("OEBPS/c.png"));
        let titles: Vec<(&str, usize, usize, Option<&str>)> = book
            .toc
            .iter()
            .map(|t| (t.title.as_str(), t.chapter, t.depth, t.anchor.as_deref()))
            .collect();
        assert_eq!(
            titles,
            vec![
                ("First", 0, 0, None),
                ("Inner", 0, 1, Some("x")),
                ("Second", 1, 0, None)
            ]
        );
        assert_eq!(chapter_html(&path, &book, 1, "/r/").unwrap(), "<p>B</p>");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn self_closing_tags_do_not_swallow_the_chapter() {
        let page = |head: &str, body: &str| {
            let raw = format!(
                r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head>{head}</head><body>{body}</body></html>"#
            );
            sanitize(&raw, "a.xhtml", &["a.xhtml".to_string()], "/r/")
        };
        assert_eq!(page("<title/>", "<p>Text</p>"), "<p>Text</p>");
        assert_eq!(
            page(r#"<script src="x.js" />"#, "<p>Text</p>"),
            "<p>Text</p>"
        );
        assert_eq!(page("<style/>", "<p>Text</p>"), "<p>Text</p>");
        assert_eq!(
            page("", r#"<h1><a id="c1"/>One</h1><p>Two</p>"#),
            r#"<h1><span id="c1"></span>One</h1><p>Two</p>"#
        );
        assert_eq!(
            page("", r#"<div/><p title="a/>b">x<br/>y</p><hr/>"#),
            r#"<div></div><p title="a/&gt;b">x<br>y</p><hr>"#
        );
        assert_eq!(page("<!-- <title/> -->", "<p>Text</p>"), "<p>Text</p>");

        let index = HashMap::from([("a.xhtml", 0)]);
        let nav = r#"<html><head><title/></head><body><nav><ol><li><a href="a.xhtml">One</a></li></ol></nav></body></html>"#;
        assert_eq!(nav_toc(nav, "", &index).len(), 1);
    }

    #[test]
    fn rejects_broken_files() {
        let dir = tmp("broken");
        let p = dir.join("x.epub");
        std::fs::write(&p, b"not a zip").unwrap();
        assert!(open_book(&p).unwrap_err().to_string().contains("not a zip"));
        let path = build(
            &dir,
            &[
                ("META-INF/container.xml", CONTAINER),
                (
                    "OEBPS/content.opf",
                    "<package><manifest/><spine/></package>",
                ),
            ],
        );
        assert!(
            open_book(&path)
                .unwrap_err()
                .to_string()
                .contains("no readable chapters")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resolves_paths() {
        assert_eq!(
            resolve("OEBPS/text", "../img/a%20b.jpg#x"),
            "OEBPS/img/a b.jpg"
        );
        assert_eq!(resolve("", "a.html"), "a.html");
        assert_eq!(resolve("a/b", "/c.html"), "c.html");
        assert_eq!(resolve("a", "./b/../c.html?q=1"), "a/c.html");
    }

    #[test]
    fn survives_damaged_books() {
        let opf = r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>T</dc:title><meta name="cover" content="cov"/></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item id="c1" href="text/ch%201.xhtml" media-type="application/xhtml+xml"/><item id="cov" href="img/c.jpg" media-type="image/jpeg" properties="cover-image"/></manifest><spine toc="ncx"><itemref idref="c1"/></spine></package>"#;
        let nav = r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="text/ch%201.xhtml#a">One</a><ol><li><a href="../../x.xhtml">Up</a></li></ol></li></ol></nav></body></html>"#;
        let ncx = r#"<!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd"><ncx><navMap><navPoint><navLabel><text>One</text></navLabel><content src="text/ch%201.xhtml#a"/><navPoint><navLabel><text>Sub</text></navLabel><content src="text/ch%201.xhtml"/></navPoint></navPoint></navMap></ncx>"#;
        let chapter = r##"<html><body><h1 id="a">One &amp; <em>only</em></h1><p>Text<img src="../img/c.jpg"/><a href="ch%201.xhtml#a">self</a><a href="https://e.com">x</a></p><svg><image xlink:href="../img/c.jpg"/></svg><table><tr><td>c</td></tr></table></body></html>"##;

        let resources = "http://h/book/k/";
        let spine = vec!["OEBPS/text/ch 1.xhtml".to_string()];
        for html in crate::mutate::text_variants(chapter, 3000) {
            let _ = sanitize(&html, "OEBPS/text/ch 1.xhtml", &spine, resources);
        }
        for href in crate::mutate::text_variants("../img/a%20b.jpg#x", 2000) {
            let _ = resolve("OEBPS/text", &href);
        }

        let dir = tmp("damaged");
        let files = |container: &str, opf: &str, nav: &str, ncx: &str, chapter: &str| {
            let path = build(
                &dir,
                &[
                    ("mimetype", "application/epub+zip"),
                    ("META-INF/container.xml", container),
                    ("OEBPS/content.opf", opf),
                    ("OEBPS/nav.xhtml", nav),
                    ("OEBPS/toc.ncx", ncx),
                    ("OEBPS/text/ch 1.xhtml", chapter),
                    ("OEBPS/img/c.jpg", "JPEG"),
                ],
            );
            if let Ok(book) = open_book(&path) {
                for i in 0..book.spine.len() {
                    let _ = chapter_html(&path, &book, i, resources);
                }
                if let Some(c) = &book.cover {
                    let _ = read_resource(&path, c);
                }
            }
            let _ = is_fixed_layout(&path);
        };
        files(CONTAINER, opf, nav, ncx, chapter);
        for c in crate::mutate::text_variants(CONTAINER, 150) {
            files(&c, opf, nav, ncx, chapter);
        }
        for o in crate::mutate::text_variants(opf, 300) {
            files(CONTAINER, &o, nav, ncx, chapter);
        }
        for n in crate::mutate::text_variants(nav, 200) {
            files(CONTAINER, opf, &n, ncx, chapter);
        }
        for n in crate::mutate::text_variants(ncx, 200) {
            files(CONTAINER, opf, nav, &n, chapter);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
