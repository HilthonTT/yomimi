use std::path::{Path, PathBuf};

use yomimi_core::MediaKind;

const VIDEO: &[&str] = &[
    "mkv", "mp4", "webm", "avi", "m4v", "mov", "ts", "wmv", "flv",
];
const ARCHIVE: &[&str] = &["cbz", "zip", "epub"];
const IMAGE: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif", "bmp"];

#[derive(Debug, Clone, PartialEq)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: i64,
}

fn ext_in(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

pub fn is_image(path: &Path) -> bool {
    ext_in(path, IMAGE)
}

fn hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

fn mtime(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn scan_dir(root: &Path, kind: MediaKind) -> Vec<ScannedFile> {
    let mut out = vec![];
    walk(root, kind, &mut out, 0);
    out
}

fn walk(dir: &Path, kind: MediaKind, out: &mut Vec<ScannedFile>, depth: usize) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut images = 0u64;
    let mut newest = 0i64;
    let mut archives = false;
    let mut subdirs = vec![];
    for e in entries.flatten() {
        let path = e.path();
        if hidden(&path) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            subdirs.push(path);
            continue;
        }
        match kind {
            MediaKind::Anime if ext_in(&path, VIDEO) && !is_sample(&path) => {
                out.push(ScannedFile {
                    path,
                    size: meta.len(),
                    mtime: mtime(&meta),
                });
            }
            MediaKind::Manga if ext_in(&path, ARCHIVE) => {
                archives = true;
                out.push(ScannedFile {
                    path,
                    size: meta.len(),
                    mtime: mtime(&meta),
                });
            }
            MediaKind::Manga if ext_in(&path, IMAGE) => {
                images += meta.len();
                newest = newest.max(mtime(&meta));
            }
            _ => {}
        }
    }
    if kind == MediaKind::Manga && images > 0 && depth > 0 && !archives && subdirs.is_empty() {
        out.push(ScannedFile {
            path: dir.to_path_buf(),
            size: images,
            mtime: newest,
        });
    }
    for d in subdirs {
        walk(&d, kind, out, depth + 1);
    }
}

fn is_sample(path: &Path) -> bool {
    path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| {
        let s = s.to_ascii_lowercase();
        s == "sample"
            || s.ends_with("-sample")
            || s.contains("[sample]")
            || s.starts_with("ncop")
            || s.starts_with("nced")
    })
}
