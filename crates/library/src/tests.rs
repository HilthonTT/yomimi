use std::path::Path;

use yomimi_core::{MediaKind, MediaSummary, Title};

use crate::*;

fn anime(p: &str) -> (String, Option<u32>, Option<f64>) {
    let a = parse_anime(Path::new(p)).unwrap();
    (a.title, a.season, a.episode)
}

fn manga(p: &str) -> (String, Option<f64>, Option<f64>) {
    let m = parse_manga(Path::new(p)).unwrap();
    (m.title, m.volume, m.chapter)
}

fn t(s: &str) -> String {
    s.to_string()
}

#[test]
fn anime_release_names() {
    assert_eq!(
        anime("/a/[SubsPlease] Sousou no Frieren - 05 (1080p) [A1B2C3D4].mkv"),
        (t("Sousou no Frieren"), None, Some(5.0))
    );
    assert_eq!(
        anime("/a/[Erai-raws] Kimetsu no Yaiba - 11v2 [1080p][Multiple Subtitle].mkv"),
        (t("Kimetsu no Yaiba"), None, Some(11.0))
    );
    assert_eq!(
        anime("/a/Attack.on.Titan.S03E12.1080p.BluRay.x264-GROUP.mkv"),
        (t("Attack on Titan"), Some(3), Some(12.0))
    );
    assert_eq!(
        anime("/a/Show S02E05v2 [1080p].mkv"),
        (t("Show"), Some(2), Some(5.0))
    );
    assert_eq!(anime("/a/Show 07v3.mkv"), (t("Show"), None, Some(7.0)));
    assert_eq!(anime("/a/Show/EP08v2.mkv"), (t("Show"), None, Some(8.0)));
    assert_eq!(
        anime("/a/One Piece Episode 1071.mp4"),
        (t("One Piece"), None, Some(1071.0))
    );
    assert_eq!(
        anime("/a/Mushoku Tensei S2 - 03 [1080p].mkv"),
        (t("Mushoku Tensei"), Some(2), Some(3.0))
    );
    assert_eq!(
        anime("/a/Spy x Family - 12.5 [WEB 1080p].mkv"),
        (t("Spy x Family"), None, Some(12.5))
    );
    assert_eq!(
        anime("/a/Your Name (2016) [BD 1080p].mkv"),
        (t("Your Name"), None, None)
    );
    assert_eq!(
        anime("/a/The End of Evangelion (1997) [BD 1080p].mkv"),
        (t("The End of Evangelion"), None, None)
    );
    assert_eq!(
        anime("/a/Final Fantasy VII Advent Children [1080p].mkv"),
        (t("Final Fantasy VII Advent Children"), None, None)
    );
    assert_eq!(
        anime("/a/[Grp] Frieren - 28 END [1080p].mkv"),
        (t("Frieren"), None, Some(28.0))
    );
}

#[test]
fn anime_from_folders() {
    assert_eq!(
        anime("/a/Cowboy Bebop/05.mkv"),
        (t("Cowboy Bebop"), None, Some(5.0))
    );
    assert_eq!(
        anime("/a/Vinland Saga/Season 2/Episode 07.mkv"),
        (t("Vinland Saga"), Some(2), Some(7.0))
    );
    assert_eq!(
        anime("/a/[Group] Made in Abyss (2017) [BD]/E03.mkv"),
        (t("Made in Abyss"), None, Some(3.0))
    );
}

#[test]
fn manga_names() {
    assert_eq!(
        manga("/m/Berserk/Berserk v01 c001.cbz"),
        (t("Berserk"), Some(1.0), Some(1.0))
    );
    assert_eq!(
        manga("/m/Chainsaw Man - Chapter 97.5.cbz"),
        (t("Chainsaw Man"), None, Some(97.5))
    );
    assert_eq!(
        manga("/m/Blue Lock/Blue Lock - 012.cbz"),
        (t("Blue Lock"), None, Some(12.0))
    );
    assert_eq!(
        manga("/m/Dandadan/Vol. 3.cbz"),
        (t("Dandadan"), Some(3.0), None)
    );
    assert_eq!(
        manga("/m/[Group] Oshi no Ko Ch. 140 [EN].zip"),
        (t("Oshi no Ko"), None, Some(140.0))
    );
    assert_eq!(manga("/m/Akira/Akira 1988.cbz").2, None);
}

#[test]
fn keys_and_similarity() {
    assert_eq!(series_key("Sousou no Frieren!", None), "sousou no frieren");
    assert_eq!(series_key("Mushoku Tensei", Some(2)), "mushoku tensei s2");
    assert!(similarity("Sousou no Frieren", "Sousou no Frieren") > 0.99);
    assert!(similarity("Attack on Titan", "Attack on Titan Season 3") > 0.7);
    assert!(similarity("Bleach", "Naruto") < 0.2);
}

fn media(id: i64, romaji: &str, english: Option<&str>) -> MediaSummary {
    MediaSummary {
        id,
        kind: MediaKind::Anime,
        title: Title {
            romaji: Some(romaji.into()),
            english: english.map(Into::into),
            native: None,
        },
        cover: None,
        banner: None,
        color: None,
        episodes: None,
        chapters: None,
        status: None,
        format: None,
        score: None,
        year: None,
    }
}

#[test]
fn picks_the_right_season() {
    let c = vec![
        media(1, "Shingeki no Kyojin", Some("Attack on Titan")),
        media(
            2,
            "Shingeki no Kyojin Season 3",
            Some("Attack on Titan Season 3"),
        ),
    ];
    assert_eq!(
        best_match("Attack on Titan", Some(3), &c, &[]).map(|m| m.0),
        Some(2)
    );
    assert_eq!(
        best_match("Attack on Titan", None, &c, &[]).map(|m| m.0),
        Some(1)
    );
    assert_eq!(best_match("Totally Different", None, &c, &[]), None);
    let syn = vec![vec!["Frieren: Beyond Journey's End".to_string()]];
    assert_eq!(
        best_match(
            "Frieren Beyond Journey's End",
            None,
            &[media(9, "Sousou no Frieren", None)],
            &syn
        )
        .map(|m| m.0),
        Some(9)
    );
}

#[test]
fn scans_folders() {
    let dir = std::env::temp_dir().join(format!("yomimi-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Show/extras")).unwrap();
    std::fs::create_dir_all(dir.join("Manga/Chapter 2")).unwrap();
    std::fs::write(dir.join("Show/Show - 01.mkv"), b"x").unwrap();
    std::fs::write(dir.join("Show/sample.mkv"), b"x").unwrap();
    std::fs::write(dir.join("Show/notes.txt"), b"x").unwrap();
    std::fs::write(dir.join("Manga/Manga c001.cbz"), b"x").unwrap();
    std::fs::write(dir.join("Manga/Chapter 2/001.jpg"), b"x").unwrap();
    std::fs::write(dir.join("Manga/Chapter 2/002.jpg"), b"x").unwrap();
    std::fs::write(dir.join("Manga/cover.jpg"), b"x").unwrap();
    let a = scan_dir(&dir, MediaKind::Anime);
    assert_eq!(a.len(), 1);
    let m = scan_dir(&dir, MediaKind::Manga);
    assert_eq!(m.len(), 2, "{m:?}");
    let folder = m.iter().find(|f| f.path.is_dir()).unwrap();
    assert_eq!(
        manga(folder.path.to_str().unwrap()),
        (t("Manga"), None, Some(2.0))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn odd_file_names_dont_panic() {
    let samples = [
        "[Grp] Show S02E05 [1080p].mkv",
        "Series v03 c012.5 (2020) [Scans].cbz",
        "ショー 第05話 「題名」.mkv",
        "Ü - 01 - ünïcödé ✓ v2 END.mp4",
        "S01E01E02 - 01-02 - Vol.1 Ch.1-2 #3.cbz",
    ];
    let mut seed = 0x9e3779b97f4a7c15u64;
    let pool: Vec<char> = "aZ09 -_.[]()#&~vVcCsSeE'ÜßΩ話巻章\u{1F600}\u{301}"
        .chars()
        .collect();
    for s in samples {
        let chars: Vec<char> = s.chars().collect();
        for n in 0..=chars.len() {
            let cut: String = chars[..n].iter().collect();
            let _ = parse_anime(Path::new(&cut));
            let _ = parse_manga(Path::new(&cut));
        }
        for _ in 0..500 {
            let mut c = chars.clone();
            for _ in 0..3 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let i = (seed % (c.len() as u64 + 1)) as usize;
                let ch = pool[(seed >> 32) as usize % pool.len()];
                if i < c.len() && seed & 1 == 0 {
                    c[i] = ch
                } else {
                    c.insert(i.min(c.len()), ch)
                }
            }
            let name: String = c.into_iter().collect();
            let _ = parse_anime(Path::new(&name));
            let _ = parse_manga(Path::new(&name));
            let _ = series_key(&name, Some(2));
        }
    }
}
