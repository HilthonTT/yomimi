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
