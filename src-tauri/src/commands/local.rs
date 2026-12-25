use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, Manager, State};
use yomimi_core::{
    Chapter, LocalFile, LocalSeries, MediaKind, PlaybackSession, ScanProgress, ScanSummary,
};
use yomimi_library::{best_match, parse_anime, parse_manga, scan_dir, series_key};
use yomimi_media::Input;
use yomimi_store::ScannedRow;

use crate::AppState;
use crate::error::Result;

fn progress(app: &AppHandle, stage: &str, done: usize, total: usize) {
    let _ = app.emit(
        "scan-progress",
        ScanProgress {
            stage: stage.into(),
            done,
            total,
        },
    );
}

fn rows_for(kind: MediaKind, dirs: &[String]) -> Vec<ScannedRow> {
    let mut rows = vec![];
    for dir in dirs {
        for f in scan_dir(&PathBuf::from(dir), kind) {
            let path = f.path.to_string_lossy().into_owned();
            let row = match kind {
                MediaKind::Anime => parse_anime(&f.path).map(|p| ScannedRow {
                    series_key: series_key(&p.title, p.season),
                    title: p.title,
                    season: p.season,
                    unit: p.episode,
                    volume: None,
                    path,
                    size: f.size as i64,
                    mtime: f.mtime,
                }),
                MediaKind::Manga => parse_manga(&f.path).map(|p| ScannedRow {
                    series_key: series_key(&p.title, None),
                    title: p.title,
                    season: None,
                    unit: p.chapter,
                    volume: p.volume,
                    path,
                    size: f.size as i64,
                    mtime: f.mtime,
                }),
            };
            rows.extend(row);
        }
    }
    rows
}

pub async fn scan(app: &AppHandle) -> anyhow::Result<ScanSummary> {
    let state = app.state::<AppState>();
    if state.scanning.swap(true, Ordering::SeqCst) {
        anyhow::bail!("A scan is already running.");
    }
    struct Reset<'a>(&'a std::sync::atomic::AtomicBool);
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let reset = Reset(&state.scanning);
    let res = scan_inner(app, &state).await;
    drop(reset);
    progress(app, "done", 0, 0);
    let _ = app.emit("local-changed", ());
    res
}

async fn scan_inner(app: &AppHandle, state: &AppState) -> anyhow::Result<ScanSummary> {
    let settings = state.settings().await;
    let mut summary = ScanSummary::default();
    for (kind, dirs) in [
        (MediaKind::Anime, settings.local.anime_dirs.clone()),
        (MediaKind::Manga, settings.local.manga_dirs.clone()),
    ] {
        progress(app, "files", 0, 0);
        let rows = tokio::task::spawn_blocking(move || rows_for(kind, &dirs)).await?;
        summary.files += rows.len();
        summary.removed += state.store.replace_local_files(kind, &rows).await?;
        let pending = state.store.unmatched_series(kind).await?;
        let mut failures = 0;
        for (i, (key, title, season)) in pending.iter().enumerate() {
            if settings.offline_mode || failures >= 3 {
                summary.not_searched += pending.len() - i;
                break;
            }
            progress(app, "matching", i, pending.len());
            if i > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            }
            let query = match season {
                Some(n) if *n > 1 => format!("{title} season {n}"),
                _ => title.clone(),
            };
            let mut results = match state
                .anilist
                .search(&query, kind, settings.show_adult, 1)
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("matching {title} failed: {e:#}");
                    failures += 1;
                    summary.not_searched += 1;
                    continue;
                }
            };
            failures = 0;
            if results.is_empty() && query != *title {
                results = state
                    .anilist
                    .search(title, kind, settings.show_adult, 1)
                    .await
                    .unwrap_or_default();
            }
            if let Some((id, _)) = best_match(title, *season, &results, &[])
                && let Some(m) = results.iter().find(|m| m.id == id)
            {
                state.store.upsert_media(m).await?;
                state
                    .store
                    .set_local_match(kind, key, Some(id), false)
                    .await?;
            }
        }
    }
    let files = state.store.local_files(None).await?;
    let mut series: BTreeMap<(MediaKind, &str), bool> = BTreeMap::new();
    for f in &files {
        series.insert((f.kind, f.series_key.as_str()), f.media_id.is_some());
    }
    summary.series = series.len();
    summary.matched = series.values().filter(|m| **m).count();
    summary.unmatched = summary.series - summary.matched;
    Ok(summary)
}

#[tauri::command]
pub async fn scan_local_library(app: AppHandle) -> Result<ScanSummary> {
    Ok(scan(&app).await?)
}

#[tauri::command]
pub async fn is_scanning(state: State<'_, AppState>) -> Result<bool> {
    Ok(state.scanning.load(Ordering::SeqCst))
}

fn units(files: &[&LocalFile]) -> Vec<f64> {
    let mut v: Vec<f64> = files.iter().filter_map(|f| f.unit).collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    v
}

#[tauri::command]
pub async fn local_library(state: State<'_, AppState>) -> Result<Vec<LocalSeries>> {
    let files = state.store.local_files(None).await?;
    let mut groups: BTreeMap<(MediaKind, String), Vec<&LocalFile>> = BTreeMap::new();
    for f in &files {
        groups
            .entry((f.kind, f.series_key.clone()))
            .or_default()
            .push(f);
    }
    let mut out = vec![];
    for ((kind, key), group) in groups {
        let media_id = group[0].media_id;
        let media = match media_id {
            Some(id) => state.store.cached_media(id).await?,
            None => None,
        };
        let have = units(&group);
        let progress = match media_id {
            Some(id) => state.store.entry(id).await?.map(|e| e.progress),
            None => None,
        };
        let mut latest = have.last().copied().unwrap_or(0.0).floor() as i64;
        if let Some(id) = media_id
            && kind == MediaKind::Anime
        {
            let aired = match state.store.cached_details(id).await? {
                Some(d) => d.next_airing_episode.map(|n| n - 1).or(d.summary.episodes),
                None => media
                    .as_ref()
                    .filter(|m| m.status.as_deref() == Some("FINISHED"))
                    .and_then(|m| m.episodes),
            };
            latest = latest.max(aired.unwrap_or(0));
        }
        let watched = progress.unwrap_or(0.0).floor() as i64;
        let missing = if media_id.is_some() {
            ((watched + 1)..=latest)
                .map(|n| n as f64)
                .filter(|n| !have.iter().any(|h| (h - n).abs() < f64::EPSILON))
                .collect()
        } else {
            vec![]
        };
        out.push(LocalSeries {
            kind,
            series_key: key,
            title: group[0].title.clone(),
            media,
            files: group.len(),
            units: have,
            missing,
            progress,
        });
    }
    out.sort_by(|a, b| {
        let name = |s: &LocalSeries| {
            s.media
                .as_ref()
                .map(|m| m.title.display())
                .unwrap_or_else(|| s.title.clone())
                .to_lowercase()
        };
        name(a).cmp(&name(b))
    });
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn local_files_for(state: State<'_, AppState>, media_id: i64) -> Result<Vec<LocalFile>> {
    Ok(state.store.local_files_for(media_id).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn match_local_series(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: MediaKind,
    series_key: String,
    media_id: Option<i64>,
) -> Result<()> {
    if let Some(id) = media_id {
        let media = super::anime::summary(&state, id).await?;
        state.store.upsert_media(&media).await?;
    }
    state
        .store
        .set_local_match(kind, &series_key, media_id, true)
        .await?;
    let _ = app.emit("local-changed", ());
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn play_local_episode(
    app: AppHandle,
    media_id: i64,
    episode: f64,
) -> Result<PlaybackSession> {
    Ok(open_local(&app, media_id, episode).await?)
}

pub async fn open_local(
    app: &AppHandle,
    media_id: i64,
    episode: f64,
) -> anyhow::Result<PlaybackSession> {
    open_local_in(app, media_id, episode, None).await
}

pub async fn open_local_in(
    app: &AppHandle,
    media_id: i64,
    episode: f64,
    playlist: Option<yomimi_core::PlaylistPosition>,
) -> anyhow::Result<PlaybackSession> {
    let state = app.state::<AppState>();
    let Some(file) = state.store.local_episode(media_id, episode).await? else {
        anyhow::bail!(
            "Episode {} isn't in your local library.",
            yomimi_media::cbz::trim_num(episode)
        );
    };
    let path = PathBuf::from(&file.path);
    if !path.exists() {
        anyhow::bail!("The file was moved or deleted. Rescan your library.");
    }
    let title = state
        .store
        .cached_media(media_id)
        .await?
        .map(|m| {
            format!(
                "{} · Episode {}",
                m.title.display(),
                yomimi_media::cbz::trim_num(episode)
            )
        })
        .unwrap_or_else(|| file.title.clone());
    let resume = super::anime::resume_point(&state, media_id, episode).await?;
    crate::external::start(
        app,
        Input::File(path),
        title,
        Some(media_id),
        Some(episode),
        resume,
        playlist,
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn local_chapters(state: State<'_, AppState>, media_id: i64) -> Result<Vec<Chapter>> {
    Ok(chapters_of(state.store.local_files_for(media_id).await?))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn local_series_chapters(
    state: State<'_, AppState>,
    series_key: String,
) -> Result<Vec<Chapter>> {
    Ok(chapters_of(
        state
            .store
            .local_series_files(MediaKind::Manga, &series_key)
            .await?,
    ))
}

fn chapters_of(files: Vec<LocalFile>) -> Vec<Chapter> {
    files
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let number = f.unit.or(f.volume).unwrap_or((i + 1) as f64);
            let name = PathBuf::from(&f.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            Chapter {
                id: f.path,
                number,
                title: name,
                volume: f.volume.map(yomimi_media::cbz::trim_num),
                group: Some("Local".into()),
                date: None,
                language: None,
            }
        })
        .collect()
}
