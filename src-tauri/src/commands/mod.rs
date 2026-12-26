pub mod airing;
pub mod anime;
pub mod auth;
pub mod bookmarks;
pub mod cast;
pub mod clients;
pub mod debrid;
pub mod downloader;
pub mod downloads;
pub mod extensions;
pub mod history;
pub mod jimaku;
pub mod kindle;
pub mod kitsu;
pub mod library;
pub mod local;
pub mod mal;
pub mod manga;
pub mod mangaupdates;
pub mod moving;
pub mod novel;
pub mod player;
pub mod playlists;
pub mod remote;
pub mod settings;
pub mod shikimori;
pub mod simkl;

use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::DialogExt;

/// Opens a native file picker without blocking the async runtime.
pub async fn pick_file<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    exts: &[&str],
) -> Option<std::path::PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter(name, exts)
        .pick_file(move |p| {
            let _ = tx.send(p.and_then(|p| p.into_path().ok()));
        });
    rx.await.ok().flatten()
}

pub async fn save_file<R: Runtime>(
    app: &AppHandle<R>,
    default_name: &str,
    name: &str,
    exts: &[&str],
) -> Option<std::path::PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_file_name(default_name)
        .add_filter(name, exts)
        .save_file(move |p| {
            let _ = tx.send(p.and_then(|p| p.into_path().ok()));
        });
    rx.await.ok().flatten()
}

pub async fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |p| {
        let _ = tx.send(p.and_then(|p| p.into_path().ok()));
    });
    rx.await.ok().flatten()
}
