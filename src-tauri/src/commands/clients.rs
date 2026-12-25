use tauri::{AppHandle, Emitter, State};
use yomimi_core::{ClientTorrent, StreamCandidate, StreamKind, TorrentClient};

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command]
pub async fn test_torrent_client(client: TorrentClient) -> Result<String> {
    if !client.enabled() {
        return err("Choose qBittorrent or Transmission first.");
    }
    Ok(yomimi_clients::Client::new(&client)?.version().await?)
}

#[tauri::command]
pub async fn client_torrents(state: State<'_, AppState>) -> Result<Vec<ClientTorrent>> {
    let Some(c) = crate::clients::client(&state).await? else {
        return Ok(vec![]);
    };
    let category = state.settings().await.torrent_client.category;
    Ok(c.list(category.trim()).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn send_to_client(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: Option<i64>,
    episode: Option<f64>,
    candidate: StreamCandidate,
) -> Result<String> {
    if candidate.kind == StreamKind::Direct {
        return err("Only torrents can be sent to a torrent client.");
    }
    let name = crate::clients::send(&state, &candidate.url, media_id, episode).await?;
    let _ = app.emit("client-changed", ());
    Ok(name)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn client_action(
    app: AppHandle,
    state: State<'_, AppState>,
    hash: String,
    action: String,
) -> Result<()> {
    let Some(c) = crate::clients::client(&state).await? else {
        return err("No torrent client is set up.");
    };
    match action.as_str() {
        "pause" => c.pause(&hash).await?,
        "resume" => c.resume(&hash).await?,
        "remove" => c.remove(&hash, false).await?,
        "delete" => c.remove(&hash, true).await?,
        other => return err(format!("Unknown action: {other}")),
    }
    let _ = app.emit("client-changed", ());
    Ok(())
}
