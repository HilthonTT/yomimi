use std::path::{Path, PathBuf};

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use yomimi_core::{CandidateFile, MangaDownload, StreamCandidate, StreamKind, TorrentStatus};
use yomimi_media::torrent::Want;

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command]
pub async fn list_downloads(state: State<'_, AppState>) -> Result<Vec<MangaDownload>> {
    Ok(state.store.downloads().await?)
}

#[tauri::command]
pub async fn list_torrents(state: State<'_, AppState>) -> Result<Vec<TorrentStatus>> {
    let tags = state.store.torrent_tags().await?;
    let mut list = state.hub.torrents.list();
    for t in &mut list {
        if let Some(tag) = tags.iter().find(|x| x.0 == t.info_hash) {
            t.media_id = tag.1;
            t.episode = tag.2;
        }
    }
    list.sort_by_key(|t| std::cmp::Reverse(t.id));
    Ok(list)
}

/// Downloads an episode without playing it.
#[tauri::command(rename_all = "snake_case")]
pub async fn add_torrent(
    state: State<'_, AppState>,
    url: String,
    file_hint: Option<String>,
    media_id: Option<i64>,
    episode: Option<f64>,
) -> Result<usize> {
    state.check_online().await?;
    let season = super::anime::season_of(&state, media_id).await;
    let added = state
        .hub
        .torrents
        .add(
            &url,
            Want {
                hint: file_hint.as_deref(),
                episode,
                season,
            },
        )
        .await?;
    state
        .store
        .tag_torrent(&added.handle.info_hash().as_string(), media_id, episode)
        .await?;
    Ok(added.handle.id())
}

#[tauri::command]
pub async fn candidate_files(
    state: State<'_, AppState>,
    candidate: StreamCandidate,
) -> Result<Vec<CandidateFile>> {
    if candidate.kind == StreamKind::Direct {
        return err("This release isn't a torrent.");
    }
    state.check_online().await?;
    let files = state.hub.torrents.files(&candidate.url).await?;
    Ok(files
        .into_iter()
        .map(|f| CandidateFile {
            name: f.name,
            size: f.len,
        })
        .collect())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn torrent_action(state: State<'_, AppState>, id: usize, action: String) -> Result<()> {
    let t = &state.hub.torrents;
    match action.as_str() {
        "pause" => t.pause(id).await?,
        "resume" => {
            state.check_online().await?;
            t.resume(id).await?
        }
        "remove" | "delete" => {
            let hash = t.get(id)?.info_hash().as_string();
            t.remove(id, action == "delete").await?;
            state.store.untag_torrent(&hash).await?;
        }
        other => return err(format!("unknown action {other}")),
    }
    Ok(())
}

fn removable(state: &AppState, path: &Path) -> Option<PathBuf> {
    let target = path.canonicalize().ok()?;
    let roots = [state.paths.downloads.clone(), state.paths.manga_dir()];
    roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|root| target.starts_with(&root) && target != root)
        .then_some(target)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_download(
    state: State<'_, AppState>,
    id: String,
    delete_file: bool,
) -> Result<()> {
    if let Some(d) = state.store.download(&id).await? {
        if d.state == "active" || state.jobs.is_running(&id) {
            return err("This download is running; pause it first, then delete it.");
        }
        // Another finished download can use the same file. It goes with the last one.
        let shared = state
            .store
            .downloads()
            .await?
            .iter()
            .any(|o| o.id != d.id && o.path == d.path && o.state == "done");
        if delete_file && !shared && Path::new(&d.path).exists() {
            let Some(path) = removable(&state, Path::new(&d.path)) else {
                return err(format!(
                    "This file is outside yomimi's current download folder, so yomimi left it at {}. Delete it from your file manager, or untick \"Delete file\" to remove only the entry.",
                    d.path
                ));
            };
            let removed = if path.is_dir() {
                tokio::fs::remove_dir_all(&path).await
            } else {
                tokio::fs::remove_file(&path).await
            };
            anyhow::Context::with_context(removed, || {
                format!(
                    "Couldn't delete {}. Close any app that has it open and try again",
                    path.display()
                )
            })?;
        }
    }
    state.store.delete_download(&id).await?;
    crate::spool::Spool::new(&state.paths.downloads, &id).clear();
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn retry_download(state: State<'_, AppState>, id: String) -> Result<()> {
    if state.jobs.is_running(&id) {
        return err("This download is still stopping; try again in a moment.");
    }
    state.store.requeue_download(&id).await?;
    state.downloads_wake.notify_one();
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn pause_download(state: State<'_, AppState>, id: String) -> Result<()> {
    if state.store.pause_download(&id).await? {
        state.jobs.cancel(&id);
    }
    Ok(())
}

#[tauri::command]
pub async fn open_downloads_folder(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    app.opener()
        .open_path(state.paths.downloads.to_string_lossy(), None::<&str>)?;
    Ok(())
}
