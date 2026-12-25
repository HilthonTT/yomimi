use tauri::{AppHandle, State};
use yomimi_core::{ExtensionInfo, RepoExtension};

use crate::AppState;
use crate::error::{Result, err};

async fn record(state: &AppState, info: &ExtensionInfo) -> Result<()> {
    state
        .store
        .upsert_extension(&info.id, info.kind, &info.version)
        .await?;
    Ok(())
}

fn all(state: &AppState) -> Vec<ExtensionInfo> {
    let mut list = state.builtins.list();
    list.extend(state.sources.list());
    list
}

#[tauri::command]
pub async fn list_extensions(state: State<'_, AppState>) -> Result<Vec<ExtensionInfo>> {
    Ok(all(&state))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_extension_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<ExtensionInfo> {
    state.check_online().await?;
    let info = state.sources.install_url(url.trim()).await?;
    record(&state, &info).await?;
    Ok(info)
}

#[tauri::command]
pub async fn install_extension_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExtensionInfo>> {
    let Some(path) = super::pick_file(&app, "Lua extension", &["lua"]).await else {
        return Ok(None);
    };
    let src = tokio::fs::read_to_string(path).await?;
    let info = state.sources.install_source(&src)?;
    record(&state, &info).await?;
    Ok(Some(info))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn uninstall_extension(state: State<'_, AppState>, id: String) -> Result<()> {
    if yomimi_builtin::is_builtin(&id) {
        return err("Built-in sources can't be uninstalled; turn them off instead.");
    }
    state.sources.uninstall(&id)?;
    state.store.remove_extension(&id).await?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn toggle_extension(state: State<'_, AppState>, id: String, enabled: bool) -> Result<()> {
    state.store.set_extension_enabled(&id, enabled).await?;
    if state.builtins.contains(&id) {
        state.builtins.set_enabled(&id, enabled);
    } else {
        state.sources.set_enabled(&id, enabled);
    }
    Ok(())
}

#[tauri::command]
pub async fn reload_extensions(state: State<'_, AppState>) -> Result<Vec<ExtensionInfo>> {
    state.sources.reload()?;
    Ok(all(&state))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn repo_index(
    state: State<'_, AppState>,
    url: Option<String>,
) -> Result<Vec<RepoExtension>> {
    let url = url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or(state.settings().await.extension_repo);
    if url.trim().is_empty() {
        return err("Add an extension repository URL in Settings.");
    }
    state.check_online().await?;
    let mut list = state.sources.fetch_index(url.trim()).await?;
    if !state.settings().await.show_adult {
        list.retain(|e| !e.nsfw);
    }
    Ok(list)
}
