use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::Context;

pub struct BookChapter {
    pub title: String,
    pub pages: Vec<Vec<u8>>,
}

pub struct Book<'a> {
    pub title: &'a str,
    pub language: &'a str,
    pub rtl: bool,
    pub chapters: &'a [BookChapter],
}

pub fn bundle_folder(index: usize, title: &str) -> String {
    format!("{:03} - {}", index + 1, yomimi_core::safe_name(title))
}

pub(crate) fn part_path(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "output".into());
    path.with_file_name(format!(".{name}.{}.part", uuid::Uuid::new_v4().simple()))
}

pub(crate) fn write_atomic(path: &Path, f: impl FnOnce(BufWriter<std::fs::File>) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let dir = path.parent().context("output path has no folder")?;
    std::fs::create_dir_all(dir)?;
    let tmp = part_path(path);
    let res = std::fs::File::create(&tmp).map_err(anyhow::Error::from).and_then(|file| f(BufWriter::new(file)));
    if let Err(e) = res.and_then(|_| std::fs::rename(&tmp, path).map_err(Into::into)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
