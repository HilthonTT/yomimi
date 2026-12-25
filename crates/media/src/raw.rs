use std::path::Path;

use anyhow::Context;

use crate::book::{BookChapter, PageBytes, bundle_dir, part_path};
use crate::cbz::image_ext;

fn write_pages<P: PageBytes>(dir: &Path, pages: &[&P]) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let width = pages.len().saturating_sub(1).to_string().len().max(3);
    for (i, page) in pages.iter().enumerate() {
        let bytes = page.bytes()?;
        std::fs::write(
            dir.join(format!("{i:0width$}.{}", image_ext(&bytes))),
            &bytes,
        )?;
    }
    Ok(())
}

pub fn write_raw<P: PageBytes>(
    dir: &Path,
    chapters: &[BookChapter<P>],
    bundle: bool,
) -> anyhow::Result<()> {
    let parent = dir.parent().context("output path has no folder")?;
    std::fs::create_dir_all(parent)?;
    let tmp = part_path(dir);
    let res = (|| {
        if bundle {
            for (i, c) in chapters.iter().enumerate() {
                write_pages(
                    &tmp.join(bundle_dir(i, &c.title)),
                    &c.pages.iter().collect::<Vec<_>>(),
                )?;
            }
        } else {
            let pages: Vec<&P> = chapters.iter().flat_map(|c| &c.pages).collect();
            write_pages(&tmp, &pages)?;
        }
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::rename(&tmp, dir)?;
        anyhow::Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn single_chapter_and_bundle_layouts() {
        let root = std::env::temp_dir().join(format!("yomimi-raw-{}", std::process::id()));
        let jpg = vec![0xFF, 0xD8, 1];
        let png = b"\x89PNG\r\n\x1a\nxx".to_vec();
        let one = vec![BookChapter {
            title: "Chapter 1".into(),
            pages: vec![jpg.clone(), png.clone()],
        }];
        let single = root.join("Series - Ch 0001");
        write_raw(&single, &one, false).unwrap();
        assert_eq!(names(&single), ["000.jpg", "001.png"]);
        write_raw(&single, &one, false).unwrap();
        assert_eq!(names(&single), ["000.jpg", "001.png"]);

        let two = vec![
            BookChapter {
                title: "Chapter 1".into(),
                pages: vec![jpg.clone()],
            },
            BookChapter {
                title: "Chapter 2".into(),
                pages: vec![png.clone(), jpg.clone()],
            },
        ];
        let bundle = root.join("Series - 1-2");
        write_raw(&bundle, &two, true).unwrap();
        assert_eq!(names(&bundle), ["001 - Chapter 1", "002 - Chapter 2"]);
        assert_eq!(
            names(&bundle.join("002 - Chapter 2")),
            ["000.png", "001.jpg"]
        );
        assert_eq!(names(&root), ["Series - 1-2", "Series - Ch 0001"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
