//! Release notes for in-app updates, and the "What's new" window shown once after an update.

use std::path::PathBuf;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use yomimi_core::UpdateInfo;

use crate::AppState;

/// The version yomimi ran last time, to notice it was updated.
const LAST_VERSION: &str = "last-version";
/// Notes of the update being installed, kept for the "What's new" window.
const NOTES: &str = "update-notes.json";
/// The notes releases had before they listed changes.
const PLACEHOLDER: &str = "See the assets below to install yomimi.";

fn current(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

fn data_file(app: &AppHandle, name: &str) -> PathBuf {
    app.state::<AppState>().paths.data.join(name)
}

fn useful(notes: Option<&str>) -> String {
    notes
        .map(str::trim)
        .filter(|n| !n.is_empty() && *n != PLACEHOLDER)
        .unwrap_or_default()
        .to_string()
}

pub fn info(update: &tauri_plugin_updater::Update) -> UpdateInfo {
    UpdateInfo {
        version: update.version.clone(),
        notes: useful(update.body.as_deref()),
    }
}

/// Keeps the notes of an update that is about to be installed, for the next launch.
pub async fn keep_notes(app: &AppHandle, info: &UpdateInfo) {
    let path = data_file(app, NOTES);
    if let Err(e) = async {
        tokio::fs::write(&path, serde_json::to_vec(info)?)
            .await
            .map_err(anyhow::Error::from)
    }
    .await
    {
        tracing::warn!("couldn't keep the update notes: {e:#}");
    }
}

/// The notes of the running version when yomimi was updated since it last ran, until
/// [`seen`] is called. A first install shows nothing.
pub async fn whats_new(app: &AppHandle) -> Option<UpdateInfo> {
    let version = current(app);
    let last = tokio::fs::read_to_string(data_file(app, LAST_VERSION))
        .await
        .ok();
    match last.as_deref().map(str::trim) {
        Some(v) if v == version => return None,
        Some(_) => {}
        None => {
            seen(app).await;
            return None;
        }
    }
    let kept = tokio::fs::read(data_file(app, NOTES))
        .await
        .ok()
        .and_then(|b| serde_json::from_slice::<UpdateInfo>(&b).ok())
        .filter(|i| i.version == version)
        .map(|i| i.notes);
    let notes = match kept {
        Some(n) => n,
        None => fetch_notes(app, &version).await,
    };
    if notes.is_empty() {
        seen(app).await;
        return None;
    }
    Some(UpdateInfo { version, notes })
}

/// Marks the running version's notes as read.
pub async fn seen(app: &AppHandle) {
    let _ = tokio::fs::remove_file(data_file(app, NOTES)).await;
    if let Err(e) = tokio::fs::write(data_file(app, LAST_VERSION), current(app)).await {
        tracing::warn!("couldn't save the yomimi version: {e}");
    }
}

/// Reads the notes from the `latest.json` of a given release, for people who updated by
/// running the installer from the website.
async fn fetch_notes(app: &AppHandle, version: &str) -> String {
    let state = app.state::<AppState>();
    if state.settings().await.offline_mode {
        return String::new();
    }
    let endpoint = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.get(0))
        .and_then(|e| e.as_str())
        .map(str::to_string);
    let Some(url) = endpoint.filter(|e| e.contains("/releases/latest/download/")) else {
        return String::new();
    };
    let url = url.replace(
        "/releases/latest/download/",
        &format!("/releases/download/v{version}/"),
    );
    let manifest = async {
        let r = state
            .http
            .get(&url)
            .timeout(Duration::from_secs(10))
            .send()
            .await?
            .error_for_status()?;
        r.json::<serde_json::Value>().await
    }
    .await;
    match manifest {
        Ok(m) => useful(m.get("notes").and_then(|n| n.as_str())),
        Err(e) => {
            tracing::debug!("no release notes for {version}: {e}");
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::useful;

    #[test]
    fn placeholder_notes_are_empty() {
        assert_eq!(
            useful(Some("See the assets below to install yomimi.\n")),
            ""
        );
        assert_eq!(useful(None), "");
        assert_eq!(useful(Some(" - Faster search\n")), "- Faster search");
    }
}
