use super::*;
use yomimi_core::Title;

fn manga(id: i64, chapters: Option<i64>) -> MediaSummary {
    MediaSummary {
        id,
        kind: MediaKind::Manga,
        title: Title { romaji: Some(format!("Manga {id}")), english: None, native: None },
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
    let e = s.set_progress(&m, 3.0, Some(5.0)).await.unwrap();
    assert_eq!(e.status, ListStatus::Current);
    assert!(!e.synced);
    s.mark_synced(1, now()).await.unwrap();
    assert_eq!(s.unsynced_count().await.unwrap(), 0);

    // Same progress, new position: stays synced.
    let e = s.set_progress(&m, 3.0, Some(9.0)).await.unwrap();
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
    s.mark_synced(4, pushed.updated_at).await.unwrap();
    assert_eq!(s.unsynced_count().await.unwrap(), 1);

    let pushed = s.unsynced().await.unwrap().remove(0);
    s.set_status(&m, ListStatus::Paused, None).await.unwrap();
    s.mark_synced(4, pushed.updated_at).await.unwrap();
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
        score: None,
        synced: true,
        updated_at: 0,
    };
    s.import_remote(&[remote]).await.unwrap();
    assert_eq!(s.entry(2).await.unwrap().unwrap().progress, 7.0);
    assert_eq!(s.library(Some(MediaKind::Manga)).await.unwrap().len(), 1);
    assert_eq!(s.library(Some(MediaKind::Anime)).await.unwrap().len(), 0);
    assert_eq!(s.search_library("Manga 2").await.unwrap().len(), 1);
}

#[tokio::test]
async fn download_queue_round_trip() {
    let s = Store::in_memory().await.unwrap();
    s.queue_download("a", Some(1), "Ch 1", 1.0, "src", "c1", "/tmp/a.cbz").await.unwrap();
    let (d, src, ch) = s.next_queued().await.unwrap().unwrap();
    assert_eq!((d.state.as_str(), src.as_str(), ch.as_str()), ("active", "src", "c1"));
    assert!(s.next_queued().await.unwrap().is_none());
    s.update_download("a", "done", 20, Some(20), None).await.unwrap();
    assert!(s.downloaded_chapter(1, 1.0).await.unwrap().is_some());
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
    s.replace_local_files(MediaKind::Anime, &[row("/a/1.mkv", "show", 1.0), row("/a/2.mkv", "show", 2.0)]).await.unwrap();
    assert_eq!(s.unmatched_series(MediaKind::Anime).await.unwrap().len(), 1);
    s.set_local_match(MediaKind::Anime, "show", Some(42), false).await.unwrap();
    assert_eq!(s.local_files_for(42).await.unwrap().len(), 2);
    let removed = s.replace_local_files(MediaKind::Anime, &[row("/a/2.mkv", "show", 2.0), row("/a/3.mkv", "show", 3.0)]).await.unwrap();
    assert_eq!(removed, 1);
    let files = s.local_files_for(42).await.unwrap();
    assert_eq!(files.iter().map(|f| f.unit.unwrap()).collect::<Vec<_>>(), vec![2.0, 3.0]);
    assert_eq!(s.local_episode(42, 3.0).await.unwrap().unwrap().path, "/a/3.mkv");
    assert!(s.unmatched_series(MediaKind::Anime).await.unwrap().is_empty());
}

#[tokio::test]
async fn auto_rules_and_history() {
    let s = Store::in_memory().await.unwrap();
    let rule = yomimi_core::AutoRule { media_id: 7, include: vec!["SubsPlease".into()], ..Default::default() };
    let id = s.save_auto_rule(&rule).await.unwrap();
    let again = s.save_auto_rule(&yomimi_core::AutoRule { delay_minutes: 30, ..rule }).await.unwrap();
    assert_eq!(id, again);
    let rules = s.auto_rules().await.unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!((rules[0].id, rules[0].delay_minutes), (id, 30));
    s.record_auto(7, 3.0, "x", Some("no results")).await.unwrap();
    assert!(!s.auto_done(7, 3.0).await.unwrap());
    s.record_auto(7, 3.0, "x", None).await.unwrap();
    assert!(s.auto_done(7, 3.0).await.unwrap());
    assert_eq!(s.last_auto_episode(7).await.unwrap(), Some(3.0));
    s.delete_auto_rule(id).await.unwrap();
    assert!(s.auto_rules().await.unwrap().is_empty());
    assert_eq!(s.airing_seen(7).await.unwrap(), None);
    s.set_airing_seen(7, 4).await.unwrap();
    assert_eq!(s.airing_seen(7).await.unwrap(), Some(4));
}

#[tokio::test]
async fn playlists_round_trip() {
    use yomimi_core::{Playlist, PlaylistItem};
    let s = Store::in_memory().await.unwrap();
    let item = |m: i64, e: f64| PlaylistItem { media_id: m, episode: e, media: None, available: false };
    let mut p = Playlist { id: 0, name: "Weekend".into(), items: vec![item(1, 1.0), item(2, 5.0)] };
    p.id = s.save_playlist(&p).await.unwrap();
    p.items.push(item(1, 2.0));
    p.name = "Weekend marathon".into();
    assert_eq!(s.save_playlist(&p).await.unwrap(), p.id);
    let got = s.playlist(p.id).await.unwrap().unwrap();
    assert_eq!(got.name, "Weekend marathon");
    assert_eq!(got.items.iter().map(|i| (i.media_id, i.episode)).collect::<Vec<_>>(), vec![(1, 1.0), (2, 5.0), (1, 2.0)]);
    assert_eq!(s.playlists().await.unwrap().len(), 1);
    s.delete_playlist(p.id).await.unwrap();
    assert!(s.playlists().await.unwrap().is_empty());
}

#[tokio::test]
async fn history_keeps_one_row_per_title_newest_first() {
    let s = Store::in_memory().await.unwrap();
    s.record_history(&manga(1, None), 2.0, Some(3.5), Some(20.0)).await.unwrap();
    s.record_history(&manga(2, None), 7.0, None, None).await.unwrap();
    s.record_history(&manga(1, None), 3.0, Some(0.25), Some(18.0)).await.unwrap();
    sqlx::query("UPDATE history SET updated_at = updated_at + 10 WHERE media_id = 1").execute(&s.pool).await.unwrap();

    let h = s.history(10).await.unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[0].media.id, 1);
    assert_eq!(h[0].unit, 3.0);
    assert_eq!(h[0].position, Some(0.25));

    s.delete_history(Some(1)).await.unwrap();
    assert_eq!(s.history(10).await.unwrap().len(), 1);
    s.delete_history(None).await.unwrap();
    assert!(s.history(10).await.unwrap().is_empty());
}

#[test]
fn old_reader_prefs_still_parse() {
    let p: ReaderPrefs = serde_json::from_str(r#"{"mode":"strip","fit":"width","direction":"rtl"}"#).unwrap();
    assert_eq!(p.mode, yomimi_core::ReaderMode::Strip);
    assert!(p.auto_next);
    assert_eq!(p.scroll_speed, 4);
}
