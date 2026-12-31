use super::*;
use yomimi_core::{DownloadSettings, Grouping, JobItem, OutputFormat, Title};

fn manga(id: i64, chapters: Option<i64>) -> MediaSummary {
    MediaSummary {
        id,
        kind: MediaKind::Manga,
        title: Title {
            romaji: Some(format!("Manga {id}")),
            english: None,
            native: None,
        },
        cover: None,
        banner: None,
        color: None,
        episodes: None,
        chapters,
        status: None,
        format: None,
        score: None,
        year: None,
    }
}

#[tokio::test]
async fn progress_creates_entry_and_completes() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(1, Some(10));
    let e = s.set_progress(&m, 3.0, Some((4.0, 5.0))).await.unwrap();
    assert_eq!(e.status, ListStatus::Current);
    assert!(!e.synced);
    s.mark_synced(1, now(), 9).await.unwrap();
    assert_eq!(s.unsynced_count().await.unwrap(), 0);

    // Same progress, new position: stays synced.
    let e = s.set_progress(&m, 3.0, Some((4.0, 9.0))).await.unwrap();
    assert!(e.synced);
    assert_eq!(e.position, Some(9.0));

    let e = s.set_progress(&m, 10.0, None).await.unwrap();
    assert_eq!(e.status, ListStatus::Completed);
    assert!(!e.synced);
}

#[tokio::test]
async fn edit_during_push_in_same_second_stays_unsynced() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(4, Some(10));
    let pushed = s.set_progress(&m, 1.0, None).await.unwrap();
    s.set_progress(&m, 2.0, None).await.unwrap();
    s.mark_synced(4, pushed.updated_at, 9).await.unwrap();
    assert_eq!(s.unsynced_count().await.unwrap(), 1);

    s.merge_remote(&[4], &[], 9).await.unwrap();
    let pushed = s.unsynced(9).await.unwrap().remove(0);
    s.set_status(&m, ListStatus::Paused, None).await.unwrap();
    s.mark_synced(4, pushed.updated_at, 9).await.unwrap();
    assert_eq!(s.unsynced_count().await.unwrap(), 1);
}

#[tokio::test]
async fn remote_import_keeps_unsynced_local_changes() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(2, None);
    s.set_progress(&m, 7.0, None).await.unwrap();
    let remote = LibraryEntry {
        media: m.clone(),
        status: ListStatus::Current,
        progress: 4.0,
        position: None,
        position_unit: None,
        score: None,
        synced: true,
        updated_at: 0,
    };
    s.import_remote(&[remote], 9).await.unwrap();
    assert_eq!(s.entry(2).await.unwrap().unwrap().progress, 7.0);
    assert_eq!(s.library(Some(MediaKind::Manga)).await.unwrap().len(), 1);
    assert_eq!(s.library(Some(MediaKind::Anime)).await.unwrap().len(), 0);
    assert_eq!(s.search_library("Manga 2").await.unwrap().len(), 1);
}

fn item(id: &str, n: f64) -> JobItem {
    JobItem {
        chapter_id: id.into(),
        number: n,
        title: None,
        group: Some("G".into()),
        volume: Some("1".into()),
        language: None,
    }
}

#[tokio::test]
async fn download_queue_round_trip() {
    let s = Store::in_memory().await.unwrap();
    let opts = DownloadSettings {
        format: OutputFormat::Epub,
        ..Default::default()
    };
    let items = [item("c1", 1.0), item("c2", 2.0), item("c3", 2.5)];
    s.queue_job(&NewJob {
        id: "a",
        media_id: Some(1),
        title: "Series",
        series: "Series",
        source_id: "builtin:mangadex",
        path: "/tmp/a.epub",
        kind: Grouping::Bundle,
        volume: None,
        items: &items,
        options: &opts,
    })
    .await
    .unwrap();
    let single = [item("c9", 9.0)];
    s.queue_job(&NewJob {
        id: "b",
        media_id: Some(1),
        title: "Series",
        series: "Series",
        source_id: "src",
        path: "/tmp/b.cbz",
        kind: Grouping::Chapter,
        volume: None,
        items: &single,
        options: &DownloadSettings::default(),
    })
    .await
    .unwrap();

    let job = s.next_queued().await.unwrap().unwrap();
    assert_eq!(job.download.id, "a");
    assert_eq!(job.download.state, "active");
    assert_eq!(job.source_id, "builtin:mangadex");
    assert_eq!(job.items, items);
    assert_eq!(job.options.format, OutputFormat::Epub);
    assert_eq!(
        (job.download.kind, job.download.format, job.download.items),
        (Grouping::Bundle, OutputFormat::Epub, 3)
    );
    assert_eq!(job.download.label, "Ch 1-2.5");

    s.set_job_progress("a", 1, Some(2.0), 4, Some(10))
        .await
        .unwrap();
    let d = s.download("a").await.unwrap().unwrap();
    assert_eq!(
        (d.items_done, d.current, d.pages_done, d.pages_total),
        (1, Some(2.0), 4, Some(10))
    );

    assert!(s.pause_download("b").await.unwrap());
    assert!(s.next_queued().await.unwrap().is_none());
    s.requeue_download("b").await.unwrap();
    assert_eq!(s.next_queued().await.unwrap().unwrap().download.id, "b");

    s.finish_job("a", "done", None).await.unwrap();
    let d = s.download("a").await.unwrap().unwrap();
    assert_eq!(
        (d.state.as_str(), d.items_done, d.current),
        ("done", 3, None)
    );
    let numbers = |list: Vec<yomimi_core::DownloadedChapter>| {
        list.iter().map(|d| d.number).collect::<Vec<_>>()
    };
    assert_eq!(
        numbers(s.downloaded_chapters(1).await.unwrap()),
        [1.0, 2.0, 2.5]
    );
    let (job, index) = s
        .downloaded_items(1, 2.5, "other", "x")
        .await
        .unwrap()
        .remove(0);
    assert_eq!((job.download.id.as_str(), index), ("a", 2));

    assert!(s.pause_download("b").await.unwrap());
    s.finish_job("b", "done", None).await.unwrap();
    assert_eq!(s.download("b").await.unwrap().unwrap().state, "paused");
}

#[tokio::test]
async fn old_download_rows_still_work() {
    let s = Store::in_memory().await.unwrap();
    sqlx::query(
        "INSERT INTO downloads (id, media_id, title, unit, source_id, chapter_id, path, state, bytes_done, bytes_total, created_at)
         VALUES ('old', 7, 'Chapter 3: Hi', 3, 'ext', 'c3', '/tmp/old.cbz', 'done', 20, 20, 1)",
    )
    .execute(&s.pool)
    .await
    .unwrap();
    let d = s.download("old").await.unwrap().unwrap();
    assert_eq!(
        (d.format, d.kind, d.items, d.chapter),
        (OutputFormat::Cbz, Grouping::Chapter, 1, 3.0)
    );
    assert_eq!(d.label, "Ch 3");
    assert_eq!(d.series, None);
    let job = s.job("old").await.unwrap().unwrap();
    assert_eq!(job.items[0].chapter_id, "c3");
    assert_eq!(job.options, DownloadSettings::default());
    assert_eq!(s.downloaded_chapters(7).await.unwrap()[0].number, 3.0);
    assert_eq!(
        s.downloaded_items(7, 3.0, "ext", "c3").await.unwrap()[0].1,
        0
    );
    assert!(
        s.downloaded_items(7, 4.0, "ext", "c4")
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn settings_without_download_options_load() {
    let s = Store::in_memory().await.unwrap();
    s.set_value("settings", r#"{"language":"fr"}"#)
        .await
        .unwrap();
    let st = s.settings().await.unwrap();
    assert_eq!(st.language, "fr");
    assert_eq!(st.downloads, DownloadSettings::default());
    assert_eq!(st.mangadex.languages, "en");
}

#[tokio::test]
async fn settings_and_export() {
    let s = Store::in_memory().await.unwrap();
    let mut st = s.settings().await.unwrap();
    st.language = "fr".into();
    s.save_settings(&st).await.unwrap();
    s.set_progress(&manga(3, None), 1.0, None).await.unwrap();
    let dump = s.export_json().await.unwrap();

    let t = Store::in_memory().await.unwrap();
    assert_eq!(t.import_json(&dump).await.unwrap(), 1);
    assert_eq!(t.settings().await.unwrap().language, "fr");
    assert_eq!(t.entry(3).await.unwrap().unwrap().progress, 1.0);
}

#[tokio::test]
async fn local_library_rows_and_matches() {
    use yomimi_core::MediaKind;
    let s = Store::in_memory().await.unwrap();
    let row = |path: &str, key: &str, unit: f64| crate::ScannedRow {
        path: path.into(),
        series_key: key.into(),
        title: key.into(),
        season: None,
        unit: Some(unit),
        volume: None,
        size: 10,
        mtime: 1,
    };
    s.replace_local_files(
        MediaKind::Anime,
        &[row("/a/1.mkv", "show", 1.0), row("/a/2.mkv", "show", 2.0)],
    )
    .await
    .unwrap();
    assert_eq!(s.unmatched_series(MediaKind::Anime).await.unwrap().len(), 1);
    s.set_local_match(MediaKind::Anime, "show", Some(42), false)
        .await
        .unwrap();
    assert_eq!(s.local_files_for(42).await.unwrap().len(), 2);
    let removed = s
        .replace_local_files(
            MediaKind::Anime,
            &[row("/a/2.mkv", "show", 2.0), row("/a/3.mkv", "show", 3.0)],
        )
        .await
        .unwrap();
    assert_eq!(removed, 1);
    let files = s.local_files_for(42).await.unwrap();
    assert_eq!(
        files.iter().map(|f| f.unit.unwrap()).collect::<Vec<_>>(),
        vec![2.0, 3.0]
    );
    assert_eq!(
        s.local_episode(42, 3.0).await.unwrap().unwrap().path,
        "/a/3.mkv"
    );
    assert!(
        s.unmatched_series(MediaKind::Anime)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn auto_rules_and_history() {
    let s = Store::in_memory().await.unwrap();
    let rule = yomimi_core::AutoRule {
        media_id: 7,
        include: vec!["SubsPlease".into()],
        ..Default::default()
    };
    let id = s.save_auto_rule(&rule).await.unwrap();
    let again = s
        .save_auto_rule(&yomimi_core::AutoRule {
            delay_minutes: 30,
            ..rule
        })
        .await
        .unwrap();
    assert_eq!(id, again);
    let rules = s.auto_rules().await.unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!((rules[0].id, rules[0].delay_minutes), (id, 30));
    s.record_auto(7, 3.0, "x", Some("no results"))
        .await
        .unwrap();
    assert!(!s.auto_done(7, 3.0).await.unwrap());
    s.record_auto(7, 3.0, "x", None).await.unwrap();
    assert!(s.auto_done(7, 3.0).await.unwrap());
    assert_eq!(s.last_auto_episode(7).await.unwrap(), Some(3.0));
    s.delete_auto_rule(id).await.unwrap();
    assert!(s.auto_rules().await.unwrap().is_empty());
    assert_eq!(s.airing_seen(7).await.unwrap(), None);
    s.set_airing_seen(7, 4).await.unwrap();
    assert_eq!(s.airing_seen(7).await.unwrap(), Some(4));
    assert!(s.airing_seen_at(7, 4).await.unwrap().is_some());
    assert_eq!(s.airing_seen_at(7, 5).await.unwrap(), None);
}

#[tokio::test]
async fn completing_a_title_finishes_its_progress() {
    let s = Store::in_memory().await.unwrap();
    let show = MediaSummary {
        kind: MediaKind::Anime,
        episodes: Some(12),
        ..manga(10, None)
    };
    s.set_progress(&show, 3.0, Some((4.0, 300.0)))
        .await
        .unwrap();
    let done = s
        .set_status(&show, ListStatus::Completed, None)
        .await
        .unwrap();
    assert_eq!((done.progress, done.position), (12.0, None));
    // Without a known length the progress stays.
    let open = manga(11, None);
    s.set_progress(&open, 3.0, None).await.unwrap();
    let e = s
        .set_status(&open, ListStatus::Completed, None)
        .await
        .unwrap();
    assert_eq!(e.progress, 3.0);
    let new = MediaSummary {
        id: 12,
        ..show.clone()
    };
    let e = s
        .set_status(&new, ListStatus::Completed, None)
        .await
        .unwrap();
    assert_eq!(e.progress, 12.0);
}

#[tokio::test]
async fn playlists_round_trip() {
    use yomimi_core::{Playlist, PlaylistItem};
    let s = Store::in_memory().await.unwrap();
    let item = |m: i64, e: f64| PlaylistItem {
        media_id: m,
        episode: e,
        media: None,
        available: false,
    };
    let mut p = Playlist {
        id: 0,
        name: "Weekend".into(),
        items: vec![item(1, 1.0), item(2, 5.0)],
    };
    p.id = s.save_playlist(&p).await.unwrap();
    p.items.push(item(1, 2.0));
    p.name = "Weekend marathon".into();
    assert_eq!(s.save_playlist(&p).await.unwrap(), p.id);
    let got = s.playlist(p.id).await.unwrap().unwrap();
    assert_eq!(got.name, "Weekend marathon");
    assert_eq!(
        got.items
            .iter()
            .map(|i| (i.media_id, i.episode))
            .collect::<Vec<_>>(),
        vec![(1, 1.0), (2, 5.0), (1, 2.0)]
    );
    assert_eq!(s.playlists().await.unwrap().len(), 1);
    s.delete_playlist(p.id).await.unwrap();
    assert!(s.playlists().await.unwrap().is_empty());
}

#[tokio::test]
async fn history_keeps_one_row_per_title_newest_first() {
    let s = Store::in_memory().await.unwrap();
    s.record_history(&manga(1, None), 2.0, Some(3.5), Some(20.0))
        .await
        .unwrap();
    s.record_history(&manga(2, None), 7.0, None, None)
        .await
        .unwrap();
    s.record_history(&manga(1, None), 3.0, Some(0.25), Some(18.0))
        .await
        .unwrap();
    sqlx::query("UPDATE history SET updated_at = updated_at + 10 WHERE media_id = 1")
        .execute(&s.pool)
        .await
        .unwrap();

    let h = s.history(None, 10).await.unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[0].media.id, 1);
    assert_eq!(h[0].unit, 3.0);
    assert_eq!(h[0].position, Some(0.25));

    s.delete_history(Some(1)).await.unwrap();
    assert_eq!(s.history(None, 10).await.unwrap().len(), 1);
    s.delete_history(None).await.unwrap();
    assert!(s.history(None, 10).await.unwrap().is_empty());
}

#[test]
fn old_reader_prefs_still_parse() {
    let p: ReaderPrefs =
        serde_json::from_str(r#"{"mode":"strip","fit":"width","direction":"rtl"}"#).unwrap();
    assert_eq!(p.mode, yomimi_core::ReaderMode::Strip);
    assert!(p.auto_next);
    assert_eq!(p.scroll_speed, 4);
}

#[tokio::test]
async fn mal_tracks_what_was_sent() {
    let s = Store::in_memory().await.unwrap();
    s.set_progress(&manga(1, None), 3.0, None).await.unwrap();
    s.set_progress(&manga(2, None), 1.0, None).await.unwrap();
    s.mal_mark_all_pushed().await.unwrap();
    assert_eq!(s.mal_pending_count().await.unwrap(), 0);

    s.set_position(1, 4.0, 12.0).await.unwrap();
    assert_eq!(s.mal_pending_count().await.unwrap(), 0);
    s.set_progress(&manga(1, None), 3.5, None).await.unwrap();
    assert_eq!(s.mal_pending_count().await.unwrap(), 0);

    s.set_progress(&manga(1, None), 4.0, None).await.unwrap();
    s.set_status(&manga(2, None), ListStatus::Paused, Some(7.5))
        .await
        .unwrap();
    s.set_progress(&manga(3, None), 1.0, None).await.unwrap();
    let pending: Vec<i64> = s
        .mal_pending()
        .await
        .unwrap()
        .iter()
        .map(|e| e.media.id)
        .collect();
    assert_eq!(pending.len(), 3);
    for e in s.mal_pending().await.unwrap() {
        s.mal_mark_pushed(&e).await.unwrap();
    }
    assert_eq!(s.mal_pending_count().await.unwrap(), 0);

    s.mal_reset().await.unwrap();
    assert_eq!(s.mal_pending_count().await.unwrap(), 3);
}

#[tokio::test]
async fn mal_ids_and_imports() {
    let s = Store::in_memory().await.unwrap();
    s.set_mal_ids(&[(1, Some(11)), (2, None)]).await.unwrap();
    s.set_mal_ids(&[(1, Some(12))]).await.unwrap();
    let ids = s.mal_ids(&[1, 2, 3]).await.unwrap();
    assert_eq!(ids.get(&1), Some(&Some(12)));
    assert_eq!(ids.get(&2), Some(&None));
    assert_eq!(ids.get(&3), None);

    s.set_progress(&manga(1, None), 9.0, None).await.unwrap();
    let mk = |id, progress| LibraryEntry {
        media: manga(id, None),
        status: ListStatus::Current,
        progress,
        position: None,
        position_unit: None,
        score: Some(8.0),
        synced: false,
        updated_at: 100,
    };
    assert_eq!(
        s.import_missing(&[mk(1, 2.0), mk(5, 4.0)]).await.unwrap(),
        1
    );
    assert_eq!(s.entry(1).await.unwrap().unwrap().progress, 9.0);
    let new = s.entry(5).await.unwrap().unwrap();
    assert_eq!((new.progress, new.synced), (4.0, false));
    let pending: Vec<i64> = s
        .mal_pending()
        .await
        .unwrap()
        .iter()
        .map(|e| e.media.id)
        .collect();
    assert_eq!(pending, vec![1]);
}

#[tokio::test]
async fn bookmarks_track_new_chapters() {
    let s = Store::in_memory().await.unwrap();
    let entry = yomimi_core::SourceEntry {
        id: "/m/1".into(),
        title: "One".into(),
        cover: None,
    };
    s.add_bookmark("ext", &entry, Some(10.0)).await.unwrap();
    let b = &s.bookmarks().await.unwrap()[0];
    assert_eq!((b.seen, b.latest), (Some(10.0), Some(10.0)));
    assert!(!b.has_new());

    s.bookmark_latest("ext", "/m/1", 12.0).await.unwrap();
    s.bookmark_latest("ext", "/m/1", 11.0).await.unwrap();
    let b = &s.bookmarks().await.unwrap()[0];
    assert_eq!((b.seen, b.latest), (Some(10.0), Some(12.0)));
    assert!(b.has_new());

    s.bookmark_seen("ext", "/m/1", 11.0).await.unwrap();
    let b = &s.bookmarks().await.unwrap()[0];
    assert_eq!((b.seen, b.latest), (Some(12.0), Some(12.0)));

    let renamed = yomimi_core::SourceEntry {
        title: "One!".into(),
        ..entry.clone()
    };
    s.add_bookmark("ext", &renamed, None).await.unwrap();
    let b = &s.bookmarks().await.unwrap()[0];
    assert_eq!((b.entry.title.as_str(), b.seen), ("One!", Some(12.0)));

    let backup = s.export_json().await.unwrap();
    s.remove_bookmark("ext", "/m/1").await.unwrap();
    assert!(s.bookmarks().await.unwrap().is_empty());
    s.import_json(&backup).await.unwrap();
    assert_eq!(s.bookmarks().await.unwrap().len(), 1);
}

#[tokio::test]
async fn bookmark_without_known_chapters_starts_counting_at_first_check() {
    let s = Store::in_memory().await.unwrap();
    let entry = yomimi_core::SourceEntry {
        id: "e".into(),
        title: "E".into(),
        cover: None,
    };
    s.add_bookmark("ext", &entry, None).await.unwrap();
    s.bookmark_latest("ext", "e", 5.0).await.unwrap();
    let b = &s.bookmarks().await.unwrap()[0];
    assert_eq!((b.seen, b.latest), (Some(5.0), Some(5.0)));
    assert!(!b.has_new());
}

#[test]
fn one_bad_setting_keeps_the_rest() {
    let json = r#"{"download_dir":"/media/manga","offline_mode":true,"page_cache_mb":"lots"}"#;
    let (s, lossy) = lenient_settings(json);
    assert!(lossy);
    assert_eq!(s.download_dir.as_deref(), Some("/media/manga"));
    assert!(s.offline_mode);
    assert_eq!(s.page_cache_mb, Settings::default().page_cache_mb);
}

#[tokio::test]
async fn unreadable_settings_are_backed_up() {
    let s = Store::in_memory().await.unwrap();
    s.set_value(
        "settings",
        r#"{"offline_mode":true,"page_cache_mb":"lots"}"#,
    )
    .await
    .unwrap();
    assert!(s.settings().await.unwrap().offline_mode);
    assert!(
        s.get_value("settings_backup")
            .await
            .unwrap()
            .unwrap()
            .contains("lots")
    );
}

#[tokio::test]
async fn library_search_treats_wildcards_literally() {
    let s = Store::in_memory().await.unwrap();
    let mut a = manga(1, None);
    a.title.romaji = Some("100% Pascal".into());
    let mut b = manga(2, None);
    b.title.romaji = Some("100 Pascal".into());
    s.set_progress(&a, 1.0, None).await.unwrap();
    s.set_progress(&b, 1.0, None).await.unwrap();
    let found = s.search_library("100%").await.unwrap();
    assert_eq!(
        found.iter().map(|e| e.media.id).collect::<Vec<_>>(),
        vec![1]
    );
    assert_eq!(s.search_library("100_").await.unwrap().len(), 0);
}

#[tokio::test]
async fn kitsu_tracks_what_was_sent_separately_from_mal() {
    let s = Store::in_memory().await.unwrap();
    s.set_progress(&manga(1, None), 3.0, None).await.unwrap();
    s.set_progress(&manga(2, None), 1.0, None).await.unwrap();
    s.mal_mark_all_pushed().await.unwrap();
    assert_eq!(s.kitsu_pending_count().await.unwrap(), 2);
    s.kitsu_mark_all_pushed().await.unwrap();
    assert_eq!(s.kitsu_pending_count().await.unwrap(), 0);

    s.set_progress(&manga(1, None), 4.0, None).await.unwrap();
    let pending = s.kitsu_pending().await.unwrap();
    assert_eq!(
        pending.iter().map(|e| e.media.id).collect::<Vec<_>>(),
        vec![1]
    );
    s.kitsu_mark_pushed(&pending[0]).await.unwrap();
    assert_eq!(
        (
            s.kitsu_pending_count().await.unwrap(),
            s.mal_pending_count().await.unwrap()
        ),
        (0, 1)
    );

    s.set_kitsu_id(1, Some("38")).await.unwrap();
    s.set_kitsu_id(2, None).await.unwrap();
    let ids = s.kitsu_ids(&[1, 2, 3]).await.unwrap();
    assert_eq!(
        (
            ids.get(&1).cloned().flatten().as_deref(),
            ids.get(&2).cloned(),
            ids.get(&3)
        ),
        (Some("38"), Some(None), None)
    );
    s.kitsu_reset().await.unwrap();
    assert_eq!(s.kitsu_pending_count().await.unwrap(), 2);
}

#[tokio::test]
async fn shikimori_tracks_anime_and_manga() {
    let s = Store::in_memory().await.unwrap();
    s.set_progress(&manga(1, None), 3.0, None).await.unwrap();
    s.set_progress(
        &MediaSummary {
            kind: MediaKind::Anime,
            ..manga(2, None)
        },
        1.0,
        None,
    )
    .await
    .unwrap();
    assert_eq!(s.shikimori_pending_count().await.unwrap(), 2);
    s.shikimori_mark_all_pushed().await.unwrap();
    s.set_progress(&manga(1, None), 4.0, None).await.unwrap();
    let pending = s.shikimori_pending().await.unwrap();
    assert_eq!(pending.iter().map(|e| e.media.id).collect::<Vec<_>>(), [1]);
    s.shikimori_mark_pushed(&LibraryEntry {
        score: Some(8.0),
        ..pending[0].clone()
    })
    .await
    .unwrap();
    assert_eq!(
        s.shikimori_sent_scores(&[1, 2, 9]).await.unwrap(),
        [(1, Some(8.0)), (2, None)].into()
    );
    s.shikimori_reset().await.unwrap();
    assert_eq!(s.shikimori_pending_count().await.unwrap(), 2);
}

#[tokio::test]
async fn mangaupdates_tracks_manga_and_what_was_not_found() {
    let s = Store::in_memory().await.unwrap();
    s.set_progress(&manga(1, None), 3.0, None).await.unwrap();
    s.set_progress(&manga(2, None), 1.0, None).await.unwrap();
    s.set_progress(
        &MediaSummary {
            kind: MediaKind::Anime,
            ..manga(3, None)
        },
        1.0,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        s.mangaupdates_pending_count().await.unwrap(),
        2,
        "anime aren't sent"
    );
    s.mangaupdates_mark_all_pushed().await.unwrap();
    s.set_progress(&manga(1, None), 4.0, None).await.unwrap();
    let pending = s.mangaupdates_pending().await.unwrap();
    assert_eq!(pending.iter().map(|e| e.media.id).collect::<Vec<_>>(), [1]);
    s.mangaupdates_mark_pushed(&LibraryEntry {
        score: Some(8.0),
        ..pending[0].clone()
    })
    .await
    .unwrap();
    assert_eq!(
        s.mangaupdates_sent_scores(&[1, 9]).await.unwrap(),
        [(1, Some(8.0))].into()
    );

    s.set_mangaupdates_id(1, Some(66296374554)).await.unwrap();
    s.set_mangaupdates_id(2, None).await.unwrap();
    assert_eq!(
        s.mangaupdates_ids(&[1, 2, 3]).await.unwrap(),
        [(1, Some(66296374554)), (2, None)].into()
    );
    assert_eq!(
        s.mangaupdates_missing()
            .await
            .unwrap()
            .iter()
            .map(|m| m.id)
            .collect::<Vec<_>>(),
        [2]
    );
    s.set_mangaupdates_id(2, Some(5)).await.unwrap();
    s.mangaupdates_resend(2).await.unwrap();
    assert!(s.mangaupdates_missing().await.unwrap().is_empty());
    assert!(
        s.mangaupdates_pending()
            .await
            .unwrap()
            .iter()
            .any(|e| e.media.id == 2)
    );
}

#[tokio::test]
async fn library_search_matches_titles_only() {
    let s = Store::in_memory().await.unwrap();
    let mut m = manga(5, None);
    m.cover = Some("https://s4.anilist.co/cover.jpg".into());
    m.title.english = Some("Blue Lock".into());
    s.set_progress(&m, 1.0, None).await.unwrap();
    assert_eq!(s.search_library("blue").await.unwrap().len(), 1);
    assert_eq!(s.search_library("Manga 5").await.unwrap().len(), 1);
    assert!(s.search_library("anilist").await.unwrap().is_empty());
    assert!(s.search_library("romaji").await.unwrap().is_empty());
}

#[tokio::test]
async fn downloads_of_a_chapter_are_newest_first() {
    let s = Store::in_memory().await.unwrap();
    let opts = DownloadSettings::default();
    let items = [item("c1", 1.0), item("c2", 2.0)];
    for (id, path) in [("old", "/tmp/old.cbz"), ("new", "/tmp/new.cbz")] {
        s.queue_job(&NewJob {
            id,
            media_id: Some(3),
            title: "Series",
            series: "Series",
            source_id: "src",
            path,
            kind: Grouping::Bundle,
            volume: None,
            items: &items,
            options: &opts,
        })
        .await
        .unwrap();
        s.next_queued().await.unwrap().unwrap();
        s.finish_job(id, "done", None).await.unwrap();
    }
    let found = s.downloaded_items(3, 2.0, "src", "c2").await.unwrap();
    let found: Vec<_> = found
        .iter()
        .map(|(job, i)| (job.download.id.as_str(), *i))
        .collect();
    assert_eq!(found, [("new", 1), ("old", 1)]);
}

#[tokio::test]
async fn chapters_without_a_number_are_told_apart() {
    let s = Store::in_memory().await.unwrap();
    let opts = DownloadSettings::default();
    let items = [item("extra", 0.0), item("notice", 0.0)];
    s.queue_job(&NewJob {
        id: "a",
        media_id: Some(3),
        title: "Series",
        series: "Series",
        source_id: "src",
        path: "/tmp/a.cbz",
        kind: Grouping::Bundle,
        volume: None,
        items: &items,
        options: &opts,
    })
    .await
    .unwrap();
    s.next_queued().await.unwrap().unwrap();
    s.finish_job("a", "done", None).await.unwrap();
    assert_eq!(
        s.downloaded_items(3, 0.0, "src", "notice").await.unwrap()[0].1,
        1
    );
    assert!(
        s.downloaded_items(3, 0.0, "src", "third")
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.downloaded_items(3, 0.0, "other", "notice")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(s.downloaded_chapters(3).await.unwrap().len(), 2);
}

#[tokio::test]
async fn going_through_a_title_again_starts_over() {
    let s = Store::in_memory().await.unwrap();
    let show = MediaSummary {
        kind: MediaKind::Anime,
        episodes: Some(12),
        ..manga(10, None)
    };
    s.set_progress(&show, 11.0, Some((12.0, 300.0)))
        .await
        .unwrap();
    // Not finished: the place is kept.
    let e = s
        .set_status(&show, ListStatus::Repeating, None)
        .await
        .unwrap();
    assert_eq!((e.progress, e.position), (11.0, Some(300.0)));
    s.set_progress(&show, 12.0, None).await.unwrap();
    let e = s
        .set_status(&show, ListStatus::Repeating, None)
        .await
        .unwrap();
    assert_eq!(
        (e.status, e.progress, e.position),
        (ListStatus::Repeating, 0.0, None)
    );
    assert_eq!(
        s.set_progress(&show, 1.0, None).await.unwrap().status,
        ListStatus::Repeating
    );

    // AniList still has it as finished. Being behind there is on purpose.
    let done = LibraryEntry {
        status: ListStatus::Completed,
        updated_at: 5,
        ..remote(&show, 12.0)
    };
    s.merge_remote(&[10], &[done], 9).await.unwrap();
    let e = s.entry(10).await.unwrap().unwrap();
    assert_eq!(
        (e.status, e.progress, e.synced),
        (ListStatus::Repeating, 1.0, false)
    );
}

#[tokio::test]
async fn simkl_gets_the_episodes_from_before_the_login() {
    let s = Store::in_memory().await.unwrap();
    let show = MediaSummary {
        kind: MediaKind::Anime,
        episodes: Some(12),
        ..manga(10, None)
    };
    let sent = async || s.simkl_sent(&[10]).await.unwrap()[&10];
    let push = async || {
        s.simkl_mark_pushed(&s.simkl_pending().await.unwrap()[0])
            .await
            .unwrap()
    };
    s.set_progress(&show, 5.0, None).await.unwrap();
    s.simkl_mark_all_pushed().await.unwrap();
    assert_eq!((sent().await.progress, sent().await.watched), (5, 0));
    s.set_progress(&show, 6.0, None).await.unwrap();
    push().await;
    assert_eq!((sent().await.progress, sent().await.watched), (6, 6));
    s.set_progress(&show, 4.0, None).await.unwrap();
    push().await;
    assert_eq!(sent().await.watched, 4);
    // Watching again doesn't take the watched episodes away.
    s.set_progress(&show, 12.0, None).await.unwrap();
    push().await;
    s.set_status(&show, ListStatus::Repeating, None)
        .await
        .unwrap();
    push().await;
    assert_eq!((sent().await.progress, sent().await.watched), (0, 12));
}

#[tokio::test]
async fn failed_auto_downloads_remember_when() {
    let s = Store::in_memory().await.unwrap();
    s.upsert_media(&manga(1, None)).await.unwrap();
    assert_eq!(s.auto_failed_at(1, 2.0).await.unwrap(), None);
    s.record_auto(1, 2.0, "", Some("no torrents"))
        .await
        .unwrap();
    assert!(s.auto_failed_at(1, 2.0).await.unwrap().is_some());
    s.record_auto(1, 2.0, "found", None).await.unwrap();
    assert_eq!(s.auto_failed_at(1, 2.0).await.unwrap(), None);
}

#[tokio::test]
async fn simkl_sends_anime_only_and_remembers_what_was_sent() {
    let s = Store::in_memory().await.unwrap();
    let show = MediaSummary {
        kind: MediaKind::Anime,
        episodes: Some(12),
        ..manga(10, None)
    };
    s.set_progress(&show, 3.0, None).await.unwrap();
    s.set_progress(&manga(1, None), 5.0, None).await.unwrap();
    assert_eq!(s.simkl_pending_count().await.unwrap(), 1);

    let pending = s.simkl_pending().await.unwrap();
    assert_eq!(
        pending.iter().map(|e| e.media.id).collect::<Vec<_>>(),
        vec![10]
    );
    s.simkl_mark_pushed(&pending[0]).await.unwrap();
    assert_eq!(s.simkl_pending_count().await.unwrap(), 0);
    assert_eq!(s.simkl_sent(&[10, 1]).await.unwrap()[&10].progress, 3);

    s.set_progress(&show, 4.0, None).await.unwrap();
    assert_eq!(s.simkl_pending_count().await.unwrap(), 1);
    s.simkl_mark_all_pushed().await.unwrap();
    assert_eq!(s.simkl_pending_count().await.unwrap(), 0);
    s.simkl_reset().await.unwrap();
    assert_eq!(s.simkl_pending_count().await.unwrap(), 1);
}

fn remote(m: &MediaSummary, progress: f64) -> LibraryEntry {
    LibraryEntry {
        media: m.clone(),
        status: ListStatus::Current,
        progress,
        position: None,
        position_unit: None,
        score: None,
        synced: true,
        updated_at: 5,
    }
}

#[tokio::test]
async fn removed_titles_stay_removed_until_added_again() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(1, None);
    s.import_remote(&[remote(&m, 3.0)], 9).await.unwrap();
    s.remove_entry(1, Some(9)).await.unwrap();
    assert_eq!(s.import_remote(&[remote(&m, 3.0)], 9).await.unwrap(), 0);
    assert!(s.entry(1).await.unwrap().is_none());
    assert_eq!(s.pending_deletes(9).await.unwrap(), [1]);
    assert!(
        s.pending_deletes(8).await.unwrap().is_empty(),
        "another account must not be touched"
    );

    s.set_status(&m, ListStatus::Planning, None).await.unwrap();
    assert!(s.pending_deletes(9).await.unwrap().is_empty());

    s.remove_entry(1, None).await.unwrap();
    assert_eq!(s.pending_delete_count().await.unwrap(), 0);
}

#[tokio::test]
async fn titles_deleted_on_anilist_are_pruned_only_for_that_account() {
    let s = Store::in_memory().await.unwrap();
    let (kept, gone, edited, local) = (
        manga(1, None),
        manga(2, None),
        manga(3, None),
        manga(4, None),
    );
    s.import_remote(
        &[remote(&kept, 1.0), remote(&gone, 1.0), remote(&edited, 1.0)],
        9,
    )
    .await
    .unwrap();
    s.set_progress(&edited, 2.0, None).await.unwrap();
    s.set_progress(&local, 1.0, None).await.unwrap();

    let list = [remote(&kept, 1.0)];
    assert!(
        s.missing_remote(MediaKind::Manga, &list, 8)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.missing_remote(MediaKind::Anime, &[], 9)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        s.missing_remote(MediaKind::Manga, &list, 9).await.unwrap(),
        [2]
    );
    assert_eq!(s.prune_remote(&[2, 3, 4], 9).await.unwrap(), 1);
    assert_eq!(s.library(None).await.unwrap().len(), 3);
}

#[tokio::test]
async fn pulling_keeps_fractional_progress_and_reports_changes() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(1, None);
    let e = s.set_progress(&m, 10.5, Some((11.0, 4.0))).await.unwrap();
    s.mark_synced(1, e.updated_at, 9).await.unwrap();
    assert_eq!(s.import_remote(&[remote(&m, 10.0)], 9).await.unwrap(), 0);
    let e = s.entry(1).await.unwrap().unwrap();
    assert_eq!((e.progress, e.position), (10.5, Some(4.0)));
    assert_eq!(s.import_remote(&[remote(&m, 12.0)], 9).await.unwrap(), 1);
    let e = s.entry(1).await.unwrap().unwrap();
    assert_eq!((e.progress, e.position), (12.0, None));
}

#[tokio::test]
async fn backup_restores_everything_but_passwords() {
    let s = Store::in_memory().await.unwrap();
    let mut st = s.settings().await.unwrap();
    st.torrent_client.url = "http://nas:8080".into();
    st.torrent_client.password = "hunter22".into();
    st.incognito = true;
    st.auto_backup.folder = Some("/mnt/nas".into());
    s.save_settings(&st).await.unwrap();
    let m = manga(5, None);
    s.record_history(&m, 2.0, Some(3.0), Some(20.0))
        .await
        .unwrap();
    let item = yomimi_core::PlaylistItem {
        media_id: 5,
        episode: 1.0,
        media: None,
        available: false,
    };
    s.save_playlist(&yomimi_core::Playlist {
        id: 0,
        name: "Later".into(),
        items: vec![item],
    })
    .await
    .unwrap();
    s.save_auto_rule(&yomimi_core::AutoRule {
        media_id: 5,
        from_episode: 4,
        ..Default::default()
    })
    .await
    .unwrap();
    let link = SourceLink {
        media_id: 5,
        source_id: "ext".into(),
        entry_id: "/m".into(),
        entry_title: "M".into(),
    };
    s.set_source_link(&link).await.unwrap();
    s.set_reader_prefs(5, &ReaderPrefs::default())
        .await
        .unwrap();
    s.set_note(5, "Lent vol. 2 to Sam").await.unwrap();

    let dump = s.export_json().await.unwrap();
    assert!(!dump.to_string().contains("hunter22"));

    let t = Store::in_memory().await.unwrap();
    for _ in 0..2 {
        t.import_json(&dump).await.unwrap();
    }
    assert_eq!(t.history(None, 10).await.unwrap()[0].unit, 2.0);
    assert_eq!(
        t.playlists().await.unwrap().len(),
        1,
        "importing twice must not duplicate playlists"
    );
    assert_eq!(t.auto_rules().await.unwrap()[0].from_episode, 4);
    assert_eq!(t.source_links(5).await.unwrap(), [link]);
    assert!(t.reader_prefs(5).await.unwrap().is_some());
    assert!(t.cached_media(5).await.unwrap().is_some());
    assert_eq!(
        t.note(5).await.unwrap().as_deref(),
        Some("Lent vol. 2 to Sam")
    );
    assert!(!t.settings().await.unwrap().incognito);
    assert_eq!(t.settings().await.unwrap().auto_backup.folder, None);

    s.import_json(&dump).await.unwrap();
    assert!(
        s.settings().await.unwrap().incognito,
        "importing must not turn incognito off"
    );
    assert_eq!(
        s.settings().await.unwrap().torrent_client.password,
        "hunter22"
    );
}

#[tokio::test]
async fn notes_are_saved_deleted_and_not_overwritten_by_older_backups() {
    let s = Store::in_memory().await.unwrap();
    assert_eq!(s.note(1).await.unwrap(), None);
    s.set_note(1, "first").await.unwrap();
    s.set_note(1, "second\nline").await.unwrap();
    assert_eq!(s.note(1).await.unwrap().as_deref(), Some("second\nline"));

    let backup = |text: &str, at: i64| serde_json::json!({ "version": 2, "notes": [{ "media_id": 1, "text": text, "updated_at": at }] });
    s.import_json(&backup("old", 1)).await.unwrap();
    assert_eq!(s.note(1).await.unwrap().as_deref(), Some("second\nline"));
    s.import_json(&backup("new", now() + 100)).await.unwrap();
    assert_eq!(s.note(1).await.unwrap().as_deref(), Some("new"));

    s.set_note(1, "  \n").await.unwrap();
    assert_eq!(s.note(1).await.unwrap(), None);
}

#[tokio::test]
async fn moves_titles_between_sources() {
    use yomimi_core::{SourceEntry, SourceMove};
    let s = Store::in_memory().await.unwrap();
    let entry = |id: &str| SourceEntry {
        id: id.into(),
        title: id.to_uppercase(),
        cover: None,
    };
    let link = |media_id, source: &str, id: &str| SourceLink {
        media_id,
        source_id: source.into(),
        entry_id: id.into(),
        entry_title: id.to_uppercase(),
    };
    s.set_progress(&manga(1, None), 7.0, None).await.unwrap();
    s.set_source_link(&link(1, "old", "a")).await.unwrap();
    s.set_source_link(&link(1, "new", "wrong")).await.unwrap();
    s.set_source_link(&link(2, "old", "b")).await.unwrap();
    s.add_bookmark(
        "old",
        &SourceEntry {
            cover: Some("c.jpg".into()),
            ..entry("m")
        },
        Some(10.0),
    )
    .await
    .unwrap();
    s.add_bookmark("old", &entry("n"), Some(5.0)).await.unwrap();
    s.add_bookmark("new", &entry("n2"), Some(3.0))
        .await
        .unwrap();
    assert_eq!(
        s.source_usage().await.unwrap(),
        [("old".to_string(), 4), ("new".to_string(), 2)]
    );
    let titles = s.titles_on_source("old").await.unwrap();
    assert_eq!(
        titles
            .iter()
            .map(|t| (t.media_id, t.chapter))
            .collect::<Vec<_>>(),
        [
            (Some(1), Some(7.0)),
            (Some(2), None),
            (None, Some(10.0)),
            (None, Some(5.0))
        ]
    );

    let go = |media_id, from: &str, to: &str, latest| SourceMove {
        media_id,
        entry_id: from.into(),
        to: entry(to),
        latest,
    };
    let moves = [
        go(Some(1), "a", "a2", None),
        go(None, "m", "m2", Some(12.0)),
        go(None, "n", "n2", None),
        go(None, "gone", "x", None),
    ];
    assert!(s.move_titles("old", "old", &moves).await.is_err());
    assert_eq!(s.move_titles("old", "new", &moves).await.unwrap(), 3);

    assert_eq!(s.source_links(1).await.unwrap(), [link(1, "new", "a2")]);
    assert_eq!(
        s.source_links(2).await.unwrap(),
        [link(2, "old", "b")],
        "titles that weren't picked stay"
    );
    assert_eq!(s.entry(1).await.unwrap().unwrap().progress, 7.0);
    let b = s.bookmarks().await.unwrap();
    assert_eq!(b.len(), 2);
    assert_eq!(
        (
            b[0].entry.id.as_str(),
            b[0].seen,
            b[0].latest,
            b[0].entry.cover.as_deref()
        ),
        ("m2", Some(10.0), Some(12.0), Some("c.jpg"))
    );
    assert_eq!(
        (b[1].entry.id.as_str(), b[1].seen, b[1].latest),
        ("n2", Some(5.0), Some(5.0)),
        "merged with the bookmark already there"
    );
    assert!(b.iter().all(|b| b.source_id == "new"));
}

#[tokio::test]
async fn new_chapters_are_listed_once() {
    use yomimi_core::{Chapter, SourceEntry};
    let s = Store::in_memory().await.unwrap();
    let entry = |id: &str| SourceEntry {
        id: id.into(),
        title: id.to_uppercase(),
        cover: None,
    };
    let list = |n: &[f64]| -> Vec<Chapter> {
        n.iter()
            .map(|&number| Chapter {
                id: format!("c{number}"),
                number,
                title: None,
                volume: None,
                group: None,
                date: None,
                language: None,
            })
            .collect()
    };
    let (day, a) = (86_400, entry("a"));
    s.set_progress(&manga(1, None), 11.0, None).await.unwrap();
    assert!(
        s.record_chapters("ext", &a, Some(1), &list(&[]), day)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.record_chapters("ext", &a, Some(1), &list(&[1.0, 10.0]), day)
            .await
            .unwrap()
            .is_empty(),
        "the first check lists nothing"
    );
    let later = list(&[12.0, 10.0, 11.0, 11.0, 10.5, f64::NAN]);
    assert_eq!(
        s.record_chapters("ext", &a, Some(1), &later, 2 * day)
            .await
            .unwrap(),
        [10.5, 11.0, 12.0]
    );
    assert!(
        s.record_chapters("ext", &a, Some(1), &later, 3 * day)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.record_chapters("ext", &a, Some(1), &list(&[9.0]), 3 * day)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.record_chapters("ext", &a, Some(1), &later, 3 * day)
            .await
            .unwrap()
            .is_empty(),
        "chapters that vanish and come back aren't new"
    );

    s.add_bookmark("ext", &entry("b"), Some(3.0)).await.unwrap();
    s.record_chapters("ext", &entry("b"), None, &list(&[3.0]), 3 * day)
        .await
        .unwrap();
    s.record_chapters("ext", &entry("b"), None, &list(&[3.0, 4.0]), 4 * day)
        .await
        .unwrap();
    let seen = |u: Vec<yomimi_core::ChapterUpdate>| {
        u.iter()
            .map(|u| (u.entry.id.clone(), u.number, u.read))
            .collect::<Vec<_>>()
    };
    let u = s.chapter_updates().await.unwrap();
    assert!(u[0].media.is_none() && u[1].media.is_some());
    assert_eq!(
        seen(u),
        [
            ("b".into(), 4.0, false),
            ("a".into(), 12.0, false),
            ("a".into(), 11.0, true),
            ("a".into(), 10.5, true)
        ]
    );

    s.bookmark_seen("ext", "b", 4.0).await.unwrap();
    assert!(s.chapter_updates().await.unwrap()[0].read);
    s.remove_bookmark("ext", "b").await.unwrap();
    assert_eq!(
        s.chapter_updates().await.unwrap().len(),
        3,
        "removed titles aren't listed"
    );
    s.record_chapters("ext", &a, Some(1), &list(&[13.0]), 63 * day)
        .await
        .unwrap();
    assert_eq!(
        seen(s.chapter_updates().await.unwrap()),
        [("a".into(), 13.0, false)],
        "old ones are dropped"
    );
}

#[tokio::test]
async fn damaged_or_newer_backups_change_nothing() {
    let s = Store::in_memory().await.unwrap();
    let settings = Settings {
        language: "fr".into(),
        ..Default::default()
    };
    let bad = serde_json::json!({ "version": 2, "settings": settings, "history": [{ "nope": 1 }] });
    assert!(s.import_json(&bad).await.is_err());
    assert!(
        s.import_json(&serde_json::json!({ "version": 3, "settings": settings }))
            .await
            .is_err()
    );
    assert_eq!(s.settings().await.unwrap().language, "en");
}

#[tokio::test]
async fn browse_lists_are_replaced_and_expire() {
    let s = Store::in_memory().await.unwrap();
    assert!(s.cached_browse("a").await.unwrap().is_none());
    s.cache_browse("a", &[manga(1, None), manga(2, None)])
        .await
        .unwrap();
    s.cache_browse("a", &[manga(3, None)]).await.unwrap();
    let (items, at) = s.cached_browse("a").await.unwrap().unwrap();
    assert_eq!(items, [manga(3, None)]);
    assert!(now() - at < 5);

    sqlx::query("UPDATE browse_cache SET fetched_at = 0")
        .execute(&s.pool)
        .await
        .unwrap();
    s.cache_browse("b", &[]).await.unwrap();
    assert!(s.cached_browse("a").await.unwrap().is_none());

    sqlx::query("UPDATE browse_cache SET items = 'old format'")
        .execute(&s.pool)
        .await
        .unwrap();
    assert!(s.cached_browse("b").await.unwrap().is_none());
}

#[tokio::test]
async fn a_saved_place_belongs_to_one_chapter() {
    let s = Store::in_memory().await.unwrap();
    let m = manga(1, None);
    s.set_progress(&m, 10.0, None).await.unwrap();
    s.record_history(&m, 50.0, Some(25.0), Some(40.0))
        .await
        .unwrap();
    s.set_position(1, 50.0, 25.0).await.unwrap();
    let place = |e: LibraryEntry| (e.position_unit, e.position);
    assert_eq!(
        place(s.entry(1).await.unwrap().unwrap()),
        (Some(50.0), Some(25.0))
    );

    // Backups from before this was saved: chapters get it from the history, episodes are the next one.
    let show = MediaSummary {
        kind: MediaKind::Anime,
        ..manga(2, None)
    };
    s.set_progress(&show, 1.0, Some((2.0, 300.0)))
        .await
        .unwrap();
    let mut dump = s.export_json().await.unwrap();
    for e in dump["library"].as_array_mut().unwrap() {
        e.as_object_mut().unwrap().remove("position_unit").unwrap();
    }
    let t = Store::in_memory().await.unwrap();
    t.import_json(&dump).await.unwrap();
    assert_eq!(
        place(t.entry(2).await.unwrap().unwrap()),
        (Some(2.0), Some(300.0))
    );
    assert_eq!(
        place(t.entry(1).await.unwrap().unwrap()),
        (Some(50.0), Some(25.0))
    );

    s.set_progress(&m, 11.0, None).await.unwrap();
    assert_eq!(place(s.entry(1).await.unwrap().unwrap()), (None, None));
}

#[tokio::test]
async fn logging_in_again_keeps_waiting_changes() {
    use crate::ListService::*;
    let s = Store::in_memory().await.unwrap();
    let show = MediaSummary {
        kind: MediaKind::Anime,
        ..manga(2, None)
    };
    s.set_progress(&manga(1, None), 3.0, None).await.unwrap();
    s.set_progress(&show, 3.0, None).await.unwrap();
    let services = [MyAnimeList, Kitsu, Simkl, MangaUpdates, Shikimori];
    let waiting = async || {
        [
            s.mal_pending_count().await.unwrap(),
            s.kitsu_pending_count().await.unwrap(),
            s.simkl_pending_count().await.unwrap(),
            s.mangaupdates_pending_count().await.unwrap(),
            s.shikimori_pending_count().await.unwrap(),
        ]
    };
    for l in services {
        s.account_connected(l, "ann").await.unwrap();
    }
    assert_eq!(waiting().await, [0; 5], "a first login sends nothing");

    s.set_progress(&manga(1, None), 4.0, None).await.unwrap();
    s.set_progress(&show, 4.0, None).await.unwrap();
    for l in services {
        s.account_connected(l, "ann").await.unwrap();
    }
    assert_eq!(waiting().await, [2, 2, 1, 1, 2]);

    // Logged in with a version that didn't remember the account.
    sqlx::query("DELETE FROM settings")
        .execute(&s.pool)
        .await
        .unwrap();
    for l in services {
        s.account_connected(l, "ann").await.unwrap();
    }
    assert_eq!(waiting().await, [2, 2, 1, 1, 2]);

    for l in services {
        s.account_connected(l, "ben").await.unwrap();
    }
    assert_eq!(waiting().await, [0; 5], "another account starts fresh");
}

#[tokio::test]
async fn new_titles_are_compared_with_anilist_before_they_are_sent() {
    let s = Store::in_memory().await.unwrap();
    // Only opened, further along here, rated here, not on AniList, same progress but edited here.
    s.set_progress(&manga(1, None), 0.0, Some((46.0, 7.0)))
        .await
        .unwrap();
    s.set_progress(&manga(2, None), 12.5, None).await.unwrap();
    s.set_status(&manga(3, None), ListStatus::Current, Some(8.0))
        .await
        .unwrap();
    s.set_progress(&manga(4, None), 2.0, None).await.unwrap();
    s.set_status(&manga(5, None), ListStatus::Dropped, None)
        .await
        .unwrap();
    let mut ids = s.uncompared(9).await.unwrap();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 3, 4, 5]);
    assert!(
        s.unsynced(9).await.unwrap().is_empty(),
        "nothing is sent before it's compared"
    );

    let done = LibraryEntry {
        status: ListStatus::Completed,
        ..remote(&manga(3, None), 20.0)
    };
    let found = [
        remote(&manga(1, None), 45.0),
        remote(&manga(2, None), 10.0),
        done,
        remote(&manga(5, None), 0.0),
    ];
    s.merge_remote(&ids, &found, 9).await.unwrap();
    assert!(s.uncompared(9).await.unwrap().is_empty());

    let e = s.entry(1).await.unwrap().unwrap();
    assert_eq!((e.progress, e.position, e.synced), (45.0, Some(7.0), true));
    let mut send: Vec<_> = s
        .unsynced(9)
        .await
        .unwrap()
        .into_iter()
        .map(|e| (e.media.id, e.status, e.progress, e.score))
        .collect();
    send.sort_by_key(|e| e.0);
    assert_eq!(
        send,
        [
            (2, ListStatus::Current, 12.5, None),
            (3, ListStatus::Completed, 20.0, Some(8.0)),
            (4, ListStatus::Current, 2.0, None),
            (5, ListStatus::Dropped, 0.0, None),
        ]
    );

    // Lowering progress on a title the account is known to have is sent as it is.
    s.set_progress(&manga(1, None), 40.0, None).await.unwrap();
    assert!(s.uncompared(9).await.unwrap().is_empty());
    // Until the next login, when the list may have moved on.
    s.compare_again().await.unwrap();
    assert!(s.uncompared(9).await.unwrap().contains(&1));
}

#[tokio::test]
async fn a_download_is_the_same_only_with_the_same_chapters() {
    let s = Store::in_memory().await.unwrap();
    let items = [item("c1", 1.0), item("c0", 0.0), item("c3", 3.0)];
    s.queue_job(&NewJob {
        id: "a",
        media_id: Some(3),
        title: "Series",
        series: "Series",
        source_id: "src",
        path: "/tmp/Series - 0-3.cbz",
        kind: Grouping::Bundle,
        volume: None,
        items: &items,
        options: &DownloadSettings::default(),
    })
    .await
    .unwrap();
    let job = s.jobs().await.unwrap().remove(0);
    assert!(job.holds(Some(3), "src", &items));
    assert!(
        job.holds(None, "src", &items),
        "the Downloader page doesn't know the title"
    );
    assert!(!job.holds(Some(4), "src", &items));
    assert!(!job.holds(
        Some(3),
        "src",
        &[
            item("c1", 1.0),
            item("c0", 0.0),
            item("c2", 2.0),
            item("c3", 3.0)
        ]
    ));
    let elsewhere = |n: f64| [item("x1", 1.0), item("x0", n), item("x3", 3.0)];
    assert!(
        !job.holds(Some(3), "other", &elsewhere(0.0)),
        "two chapters without a number can be different"
    );

    let numbered = [item("c1", 1.0)];
    let job = DownloadJob {
        items: numbered.to_vec(),
        ..job
    };
    assert!(job.holds(Some(3), "other", &[item("x1", 1.0)]));
}
