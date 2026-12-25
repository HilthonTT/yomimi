use serde::Deserialize;
use tauri::State;
use yomimi_core::{JimakuFile, SubtitleTrack};

use crate::AppState;
use crate::error::{Result, err};

const BASE: &str = "https://jimaku.cc/api";
const SECRET: &str = "jimaku";
const SUBTITLE_EXTS: [&str; 4] = [".ass", ".ssa", ".srt", ".vtt"];
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
struct Entry {
    id: i64,
    name: String,
}

#[derive(Deserialize)]
struct File {
    name: String,
    url: String,
    size: u64,
}

async fn get<T: serde::de::DeserializeOwned>(
    state: &AppState,
    key: &str,
    path: &str,
    query: &[(&str, String)],
) -> anyhow::Result<T> {
    state.check_online().await?;
    let res = state
        .http
        .get(format!("{BASE}{path}"))
        .header(reqwest::header::AUTHORIZATION, key)
        .query(query)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| {
            anyhow::anyhow!("Couldn't reach Jimaku. Check your connection and try again.")
        })?;
    match res.status().as_u16() {
        200..=299 => Ok(res.json().await?),
        401 | 403 => anyhow::bail!("Jimaku rejected the API key. Check it in Settings → Playback."),
        429 => anyhow::bail!(
            "Jimaku is limiting requests right now. Wait a few seconds and try again."
        ),
        s => anyhow::bail!("Jimaku answered with an error (HTTP {s}). Try again later."),
    }
}

pub fn is_subtitle(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SUBTITLE_EXTS.iter().any(|e| lower.ends_with(e))
}

pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let utf16 = |le: bool, b: &[u8]| {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| {
                if le {
                    u16::from_le_bytes(c)
                } else {
                    u16::from_be_bytes(c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(true, rest),
        [0xFE, 0xFF, rest @ ..] => utf16(false, rest),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

async fn key(state: &AppState) -> anyhow::Result<String> {
    crate::token::load_secret(&state.paths.data, SECRET)
        .await
        .ok_or_else(|| anyhow::anyhow!("Add a Jimaku API key in Settings → Playback first."))
}

#[tauri::command]
pub async fn jimaku_has_key(state: State<'_, AppState>) -> Result<bool> {
    Ok(crate::token::load_secret(&state.paths.data, SECRET)
        .await
        .is_some())
}

#[tauri::command]
pub async fn jimaku_set_key(state: State<'_, AppState>, key: String) -> Result<()> {
    let key = key.trim();
    if key.is_empty() {
        return err("Paste your Jimaku API key first.");
    }
    get::<Vec<serde_json::Value>>(
        &state,
        key,
        "/entries/search",
        &[("query", "test".into()), ("anime", "true".into())],
    )
    .await?;
    crate::token::save_secret(&state.paths.data, SECRET, key).await?;
    Ok(())
}

#[tauri::command]
pub async fn jimaku_clear_key(state: State<'_, AppState>) -> Result<()> {
    crate::token::clear_secret(&state.paths.data, SECRET).await;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn jimaku_search(
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
) -> Result<Vec<JimakuFile>> {
    let key = key(&state).await?;
    let entries: Vec<Entry> = get(
        &state,
        &key,
        "/entries/search",
        &[
            ("anilist_id", media_id.to_string()),
            ("anime", "true".into()),
        ],
    )
    .await?;
    let mut out = Vec::new();
    for e in entries.into_iter().take(4) {
        let files: Vec<File> = get(
            &state,
            &key,
            &format!("/entries/{}/files", e.id),
            &[("episode", (episode.floor() as i64).to_string())],
        )
        .await?;
        out.extend(
            files
                .into_iter()
                .filter(|f| is_subtitle(&f.name))
                .map(|f| JimakuFile {
                    entry: e.name.clone(),
                    name: f.name,
                    url: f.url,
                    size: f.size,
                }),
        );
    }
    out.sort_by_key(|f| {
        (
            !f.name.to_ascii_lowercase().ends_with(".ass"),
            f.name.to_lowercase(),
        )
    });
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn jimaku_load(
    state: State<'_, AppState>,
    session: String,
    url: String,
    name: String,
) -> Result<SubtitleTrack> {
    if !url.starts_with("https://jimaku.cc/") || !is_subtitle(&name) {
        return err("That isn't a Jimaku subtitle file.");
    }
    state.check_online().await?;
    let key = key(&state).await?;
    let res = state
        .http
        .get(&url)
        .header(reqwest::header::AUTHORIZATION, key)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?;
    let bytes = res.bytes().await?;
    if bytes.len() > MAX_BYTES {
        return err("This subtitle file is too big.");
    }
    Ok(state
        .hub
        .add_external_subs(&session, &name, &decode(&bytes))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_boms_and_filters_names() {
        assert_eq!(decode(b"\xEF\xBB\xBFhi"), "hi");
        assert_eq!(decode(&[0xFF, 0xFE, b'h', 0, b'i', 0]), "hi");
        assert_eq!(decode(&[0xFE, 0xFF, 0, b'h', 0, b'i']), "hi");
        assert!(is_subtitle("Ep 01.ASS") && is_subtitle("a.srt") && !is_subtitle("pack.zip"));
    }
}
