use tauri::{AppHandle, Emitter, State};
use yomimi_core::{LibraryEntry, ListStatus, MediaKind, PaletteResults};

use crate::AppState;
use crate::error::Result;

#[tauri::command(rename_all = "snake_case")]
pub async fn get_library(state: State<'_, AppState>, kind: Option<MediaKind>) -> Result<Vec<LibraryEntry>> {
    Ok(state.store.library(kind).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn library_entry(state: State<'_, AppState>, media_id: i64) -> Result<Option<LibraryEntry>> {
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
pub async fn set_progress(app: AppHandle, state: State<'_, AppState>, media_id: i64, progress: f64) -> Result<LibraryEntry> {
    let media = super::anime::summary(&state, media_id).await?;
    let e = state.store.set_progress(&media, progress, None).await?;
    let _ = app.emit("library-changed", ());
    Ok(e)
}

/// Removes the title from the local library. AniList keeps its copy.
#[tauri::command(rename_all = "snake_case")]
pub async fn remove_entry(app: AppHandle, state: State<'_, AppState>, media_id: i64) -> Result<()> {
    state.store.remove_entry(media_id).await?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// Searches the library, AniList anime and AniList manga at once (command palette).
#[tauri::command(rename_all = "snake_case")]
pub async fn palette_search(state: State<'_, AppState>, query: String) -> Result<PaletteResults> {
    let library = state.store.search_library(&query).await?;
    if state.settings().await.offline_mode || query.trim().len() < 2 {
        return Ok(PaletteResults { library, anime: vec![], manga: vec![], error: None });
    }
    let adult = state.settings().await.show_adult;
    let (a, m) = tokio::join!(
        state.anilist.search(&query, MediaKind::Anime, adult),
        state.anilist.search(&query, MediaKind::Manga, adult)
    );
    let error = a.as_ref().err().or(m.as_ref().err()).map(|e| format!("{e:#}"));
    Ok(PaletteResults {
        library,
        anime: a.unwrap_or_default().into_iter().take(8).collect(),
        manga: m.unwrap_or_default().into_iter().take(8).collect(),
        error,
    })
}
