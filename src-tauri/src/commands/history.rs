use tauri::State;
use yomimi_core::{HistoryEntry, MediaKind};

use crate::AppState;
use crate::error::Result;

#[tauri::command(rename_all = "snake_case")]
pub async fn history(
    state: State<'_, AppState>,
    kind: Option<MediaKind>,
    limit: Option<i64>,
) -> Result<Vec<HistoryEntry>> {
    Ok(state
        .store
        .history(kind, limit.unwrap_or(200).clamp(1, 1000))
        .await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_history(state: State<'_, AppState>, media_id: Option<i64>) -> Result<()> {
    Ok(state.store.delete_history(media_id).await?)
}

pub async fn record(
    state: &AppState,
    media_id: i64,
    unit: f64,
    position: Option<f64>,
    total: Option<f64>,
) {
    let media = match super::anime::summary(state, media_id).await {
        Ok(m) => m,
        Err(e) => {
            tracing::debug!("history: no summary for {media_id}: {}", e.0);
            return;
        }
    };
    if let Err(e) = state
        .store
        .record_history(&media, unit, position, total)
        .await
    {
        tracing::warn!("history: couldn't save: {e:#}");
    }
}
