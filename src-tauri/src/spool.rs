//! Pages of unfinished manga downloads, and text of novels, kept on disk instead of in memory.
//!
//! Each download has a folder with one subfolder per finished chapter, so a download that
//! fails, is paused or is cut off by a restart continues after its last finished chapter.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

const FOLDER: &str = ".unfinished";

pub struct Spool {
    dir: PathBuf,
}

impl Spool {
    pub fn new(downloads: &Path, id: &str) -> Self {
        Self {
            dir: downloads.join(FOLDER).join(id),
        }
    }

    fn chapter(&self, index: usize) -> PathBuf {
        self.dir.join(format!("{index:05}"))
    }

    /// The pages of a chapter that was fetched completely, in order.
    pub fn finished(&self, index: usize) -> Option<Vec<PathBuf>> {
        let mut pages = vec![];
        for e in std::fs::read_dir(self.chapter(index)).ok()? {
            let e = e.ok()?;
            // A power cut can leave empty files behind.
            if e.metadata().ok()?.len() == 0 {
                return None;
            }
            pages.push(e.path());
        }
        pages.sort();
        (!pages.is_empty()).then_some(pages)
    }

    /// An empty folder for a chapter's pages. It only counts once `commit` is called.
    pub fn begin(&self, index: usize) -> io::Result<PathBuf> {
        let part = self
            .dir
            .join(format!("{index:05}.{}.part", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&part)?;
        Ok(part)
    }

    pub fn page(part: &Path, n: usize) -> PathBuf {
        part.join(format!("{n:06}"))
    }

    pub fn commit(&self, part: &Path, index: usize) -> io::Result<()> {
        let dir = self.chapter(index);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::rename(part, dir)
    }

    pub fn clear(&self) {
        if let Err(e) = std::fs::remove_dir_all(&self.dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("couldn't delete {}: {e}", self.dir.display());
        }
    }
}

/// Deletes the pages of downloads that finished or were removed.
pub fn sweep(downloads: &Path, unfinished: &HashSet<String>) {
    let Ok(dirs) = std::fs::read_dir(downloads.join(FOLDER)) else {
        return;
    };
    for d in dirs.flatten() {
        let id = d.file_name().to_string_lossy().into_owned();
        if !unfinished.contains(&id) {
            Spool::new(downloads, &id).clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_finished_chapters_are_reused() {
        let root =
            std::env::temp_dir().join(format!("yomimi-spool-{}", uuid::Uuid::new_v4().simple()));
        let s = Spool::new(&root, "job");
        assert!(s.finished(0).is_none());
        let part = s.begin(0).unwrap();
        for n in [10, 2] {
            std::fs::write(Spool::page(&part, n), [1]).unwrap();
        }
        assert!(s.finished(0).is_none(), "not committed yet");
        s.commit(&part, 0).unwrap();
        let names: Vec<String> = s
            .finished(0)
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["000002", "000010"]);

        std::fs::write(Spool::page(&s.chapter(0), 2), []).unwrap();
        assert!(
            s.finished(0).is_none(),
            "a truncated page means the chapter is fetched again"
        );

        Spool::new(&root, "gone").begin(0).unwrap();
        sweep(&root, &HashSet::from(["job".to_string()]));
        assert!(s.dir.exists());
        assert!(!root.join(FOLDER).join("gone").exists());
        s.clear();
        assert!(!s.dir.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
