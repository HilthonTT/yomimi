//! Covers the person picked themselves. Each is a copy in the data folder named
//! `{media id}-{time}.{ext}`, so the files are the only record and a new cover gets a new address.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Context;
use yomimi_media::cbz;

pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "avif"];
const MAX_BYTES: u64 = 20 * 1024 * 1024;

fn media_id(name: &str) -> Option<i64> {
    let (stem, ext) = name.rsplit_once('.')?;
    let (id, time) = stem.split_once('-')?;
    time.parse::<u64>().ok()?;
    EXTENSIONS.contains(&ext).then(|| id.parse().ok())?
}

/// File names by title. Empty when no cover was ever picked.
pub fn list(dir: &Path) -> HashMap<i64, String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    // The newest wins if an old one couldn't be deleted.
    names.sort_unstable();
    names
        .into_iter()
        .filter_map(|n| Some((media_id(&n)?, n)))
        .collect()
}

/// Copies `image` in as the title's cover and deletes the one it replaces.
pub fn set(dir: &Path, id: i64, image: &Path, now_ms: u64) -> anyhow::Result<()> {
    let failed = || format!("Couldn't read {}", image.display());
    if std::fs::metadata(image).with_context(failed)?.len() > MAX_BYTES {
        anyhow::bail!("That image is too big. Choose one under 20 MB.");
    }
    let bytes = std::fs::read(image).with_context(failed)?;
    let ext = cbz::image_ext(&bytes);
    // `image_ext` answers jpg for anything it doesn't know.
    if ext == "jpg" && !bytes.starts_with(&[0xFF, 0xD8]) {
        anyhow::bail!(
            "That file isn't an image yomimi can show. Choose a PNG, JPEG, WebP, GIF or AVIF."
        );
    }
    std::fs::create_dir_all(dir).context("Couldn't save the cover")?;
    let name = format!("{id}-{now_ms}.{ext}");
    let partial = dir.join(format!("{name}.part"));
    let saved =
        std::fs::write(&partial, &bytes).and_then(|()| std::fs::rename(&partial, dir.join(&name)));
    if saved.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    saved.context("Couldn't save the cover")?;
    delete(dir, id, Some(&name))
}

pub fn clear(dir: &Path, id: i64) -> anyhow::Result<()> {
    delete(dir, id, None)
}

fn delete(dir: &Path, id: i64, keep: Option<&str>) -> anyhow::Result<()> {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        if media_id(name) == Some(id) && Some(name) != keep {
            std::fs::remove_file(e.path()).context("Couldn't delete the old cover")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_and_clears_one_title_at_a_time() {
        let dir = std::env::temp_dir().join(format!("yomimi-covers-{}", uuid::Uuid::new_v4()));
        let covers = dir.join("covers");
        assert!(list(&covers).is_empty());
        std::fs::create_dir_all(&dir).unwrap();
        let (png, jpg, text) = (dir.join("a.png"), dir.join("b.jpg"), dir.join("c.png"));
        std::fs::write(&png, [0x89, b'P', b'N', b'G', 0]).unwrap();
        std::fs::write(&jpg, [0xFF, 0xD8, 0]).unwrap();
        std::fs::write(&text, "<svg/>").unwrap();

        set(&covers, 1, &png, 1_000).unwrap();
        set(&covers, 12, &png, 1_000).unwrap();
        set(&covers, 1, &jpg, 2_000).unwrap();
        std::fs::write(covers.join("1-notes.txt"), "mine").unwrap();
        let expected = HashMap::from([
            (1, "1-2000.jpg".to_string()),
            (12, "12-1000.png".to_string()),
        ]);
        assert_eq!(list(&covers), expected);

        assert!(set(&covers, 1, &text, 3_000).is_err());
        assert_eq!(list(&covers), expected, "a bad file leaves the cover alone");

        clear(&covers, 1).unwrap();
        assert_eq!(
            list(&covers),
            HashMap::from([(12, "12-1000.png".to_string())])
        );
        assert!(covers.join("1-notes.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
