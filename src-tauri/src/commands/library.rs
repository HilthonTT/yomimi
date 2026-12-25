use tauri::{AppHandle, Emitter, Manager, State};
use yomimi_core::{LibraryEntry, ListStatus, MediaKind, PaletteResults};

use crate::AppState;
use crate::error::Result;

#[tauri::command(rename_all = "snake_case")]
pub async fn get_library(
    state: State<'_, AppState>,
    kind: Option<MediaKind>,
) -> Result<Vec<LibraryEntry>> {
    Ok(state.store.library(kind).await?)
}

#[tauri::command]
pub async fn library_stats(state: State<'_, AppState>) -> Result<yomimi_core::LibraryStats> {
    Ok(state.store.library_stats().await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn library_entry(
    state: State<'_, AppState>,
    media_id: i64,
) -> Result<Option<LibraryEntry>> {
    Ok(state.store.entry(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_status(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    status: ListStatus,
    score: Option<f64>,
) -> Result<LibraryEntry> {
    let media = super::anime::summary(&state, media_id).await?;
    let e = state.store.set_status(&media, status, score).await?;
    let _ = app.emit("library-changed", ());
    Ok(e)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_progress(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    progress: f64,
) -> Result<LibraryEntry> {
    let media = super::anime::summary(&state, media_id).await?;
    let e = state.store.set_progress(&media, progress, None).await?;
    let _ = app.emit("library-changed", ());
    Ok(e)
}

/// Removes the title from the library, and from the AniList account when one is connected.
/// The other list services keep their copy.
#[tauri::command(rename_all = "snake_case")]
pub async fn remove_entry(app: AppHandle, state: State<'_, AppState>, media_id: i64) -> Result<()> {
    let account = match state.token().await {
        Some(_) => Some(state.viewer.read().await.as_ref().map_or(0, |v| v.id)),
        None => None,
    };
    state.store.remove_entry(media_id, account).await?;
    let _ = app.emit("library-changed", ());
    if account.is_some() {
        // Offline or failed deletions stay queued for the next sync.
        tauri::async_runtime::spawn(async move {
            if let Err(e) = crate::sync::push(&app.state::<AppState>()).await {
                tracing::warn!("AniList push after removing {media_id} failed: {e:#}");
            }
            let _ = app.emit("sync-changed", ());
        });
    }
    Ok(())
}

/// The person's own note about a title. It stays in yomimi and isn't sent to any list.
#[tauri::command(rename_all = "snake_case")]
pub async fn media_note(state: State<'_, AppState>, media_id: i64) -> Result<Option<String>> {
    Ok(state.store.note(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_media_note(state: State<'_, AppState>, media_id: i64, text: String) -> Result<()> {
    Ok(state.store.set_note(media_id, &text).await?)
}

/// The covers the person picked: media ids with file names the media server knows. Pairs rather than
/// a map, because JSON turns a map's ids into text and the interface can't read them back.
#[tauri::command]
pub async fn custom_covers(state: State<'_, AppState>) -> Result<Vec<(i64, String)>> {
    let dir = state.paths.covers_dir();
    Ok(
        tokio::task::spawn_blocking(move || crate::covers::list(&dir).into_iter().collect())
            .await?,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn choose_cover(app: AppHandle, state: State<'_, AppState>, media_id: i64) -> Result<()> {
    let Some(image) = super::pick_file(&app, "Image", crate::covers::EXTENSIONS).await else {
        return Ok(());
    };
    let dir = state.paths.covers_dir();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    tokio::task::spawn_blocking(move || crate::covers::set(&dir, media_id, &image, now)).await??;
    let _ = app.emit("covers-changed", ());
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_cover(app: AppHandle, state: State<'_, AppState>, media_id: i64) -> Result<()> {
    let dir = state.paths.covers_dir();
    tokio::task::spawn_blocking(move || crate::covers::clear(&dir, media_id)).await??;
    let _ = app.emit("covers-changed", ());
    Ok(())
}

/// Searches the library, AniList anime and AniList manga at once (command palette).
#[tauri::command(rename_all = "snake_case")]
pub async fn palette_search(state: State<'_, AppState>, query: String) -> Result<PaletteResults> {
    let library = state.store.search_library(&query).await?;
    if state.settings().await.offline_mode || query.trim().len() < 2 {
        return Ok(PaletteResults {
            library,
            anime: vec![],
            manga: vec![],
            error: None,
        });
    }
    let adult = state.settings().await.show_adult;
    let (a, m) = tokio::join!(
        state.anilist.search(&query, MediaKind::Anime, adult, 1),
        state.anilist.search(&query, MediaKind::Manga, adult, 1)
    );
    let error = a
        .as_ref()
        .err()
        .or(m.as_ref().err())
        .map(|e| format!("{e:#}"));
    Ok(PaletteResults {
        library,
        anime: a.unwrap_or_default().into_iter().take(8).collect(),
        manga: m.unwrap_or_default().into_iter().take(8).collect(),
        error,
    })
}

async fn viewer_token(state: &AppState) -> anyhow::Result<Option<(i64, String)>> {
    let Some(token) = state.token().await else {
        return Ok(None);
    };
    state.check_online().await?;
    if state.viewer.read().await.is_none() {
        crate::sync::refresh_viewer(state).await?;
    }
    Ok(state.viewer.read().await.as_ref().map(|v| (v.id, token)))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn custom_lists(
    state: State<'_, AppState>,
    kind: Option<MediaKind>,
) -> Result<Vec<yomimi_core::CustomList>> {
    let Some((user, token)) = viewer_token(&state).await? else {
        return Ok(vec![]);
    };
    let mut out = Vec::new();
    for k in [MediaKind::Anime, MediaKind::Manga] {
        if kind.is_none_or(|want| want == k) {
            out.extend(state.anilist.custom_lists(user, k, &token).await?);
        }
    }
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_custom_lists(
    state: State<'_, AppState>,
    media_id: i64,
    lists: Vec<String>,
) -> Result<()> {
    let Some(token) = state.token().await else {
        return crate::error::err("Log in to AniList in Settings → Account to use custom lists.");
    };
    state
        .anilist
        .set_custom_lists(media_id, &lists, &token)
        .await?;
    Ok(())
}
