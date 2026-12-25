use tauri::{AppHandle, Manager, State};
use yomimi_core::{PlaybackSession, Playlist, PlaylistPosition};

use crate::AppState;
use crate::error::{Result, err};
use crate::external::Queue;

async fn fill(state: &AppState, mut p: Playlist) -> anyhow::Result<Playlist> {
    for item in &mut p.items {
        item.media = state.store.cached_media(item.media_id).await?;
        item.available = state
            .store
            .local_episode(item.media_id, item.episode)
            .await?
            .is_some_and(|f| std::path::Path::new(&f.path).exists());
    }
    Ok(p)
}

#[tauri::command]
pub async fn playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>> {
    let mut out = vec![];
    for p in state.store.playlists().await? {
        out.push(fill(&state, p).await?);
    }
    Ok(out)
}

#[tauri::command]
pub async fn save_playlist(state: State<'_, AppState>, playlist: Playlist) -> Result<i64> {
    if playlist.name.trim().is_empty() {
        return err("Give the playlist a name.");
    }
    Ok(state.store.save_playlist(&playlist).await?)
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, id: i64) -> Result<()> {
    Ok(state.store.delete_playlist(id).await?)
}

async fn play_from(
    app: &AppHandle,
    playlist: Playlist,
    mut index: usize,
) -> anyhow::Result<Option<PlaybackSession>> {
    let state = app.state::<AppState>();
    let total = playlist.items.len();
    let mut last_error = None;
    while index < total {
        let item = &playlist.items[index];
        let pos = PlaylistPosition {
            id: playlist.id,
            name: playlist.name.clone(),
            index,
            total,
        };
        match super::local::open_local_in(app, item.media_id, item.episode, Some(pos)).await {
            Ok(session) => {
                *state.queue.lock().unwrap() = Some(Queue { playlist, index });
                return Ok(Some(session));
            }
            Err(e) => {
                tracing::warn!("playlist item skipped: {e:#}");
                last_error = Some(e);
                index += 1;
            }
        }
    }
    *state.queue.lock().unwrap() = None;
    match last_error {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

pub async fn advance(app: AppHandle) -> Option<PlaybackSession> {
    let next = {
        let state = app.state::<AppState>();
        let queue = state.queue.lock().unwrap();
        queue.as_ref().map(|q| (q.playlist.clone(), q.index + 1))
    };
    let (playlist, index) = next?;
    play_from(&app, playlist, index).await.ok().flatten()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn play_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    index: Option<usize>,
) -> Result<PlaybackSession> {
    let Some(playlist) = state.store.playlist(id).await? else {
        return err("That playlist no longer exists.");
    };
    match play_from(&app, playlist, index.unwrap_or(0)).await? {
        Some(s) => Ok(s),
        None => err("None of the episodes in this playlist are in your local library."),
    }
}

#[tauri::command]
pub async fn playlist_next(app: AppHandle) -> Result<Option<PlaybackSession>> {
    Ok(advance(app).await)
}
