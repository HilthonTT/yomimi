use tauri::{AppHandle, State};
use yomimi_core::{CastAction, CastDevice, CastNow, CastRequest};

use crate::AppState;
use crate::error::Result;

#[tauri::command]
pub async fn cast_devices(state: State<'_, AppState>) -> Result<Vec<CastDevice>> {
    Ok(crate::cast::devices(&state).await?)
}

#[tauri::command]
pub async fn cast_start(app: AppHandle, request: CastRequest) -> Result<()> {
    Ok(crate::cast::start(&app, request).await?)
}

#[tauri::command]
pub async fn cast_action(state: State<'_, AppState>, action: CastAction) -> Result<()> {
    Ok(crate::cast::act(&state, action)?)
}

#[tauri::command]
pub async fn cast_stop(state: State<'_, AppState>) -> Result<()> {
    crate::cast::stop(&state).await;
    Ok(())
}

#[tauri::command]
pub async fn cast_now(state: State<'_, AppState>) -> Result<Option<CastNow>> {
    Ok(crate::cast::now(&state))
}
