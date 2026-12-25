use std::collections::{HashMap, HashSet};

use tauri::{AppHandle, Emitter, State};
use yomimi_builtin::UrlTarget;
use yomimi_core::{
    BatchRequest, Chapter, DownloadPreview, DownloadSettings, OutputFormat, ResolvedUrl,
    SourceEntry, TemplateVars, output_name, parse_ranges, plan_jobs, safe_name, select_chapters,
    unique_name,
};
use yomimi_store::{DownloadJob, NewJob};

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command(rename_all = "snake_case")]
pub async fn resolve_url(state: State<'_, AppState>, url: String) -> Result<ResolvedUrl> {
    let url = url.trim();
    if url.is_empty() {
        return err("Paste a link to a series or a chapter.");
    }
    state.check_online().await?;
    let Some((source, target)) = state.builtins.resolve_url(url) else {
        if let Some(name) = state.builtins.disabled_match(url) {
            return err(format!(
                "{name} is turned off. Turn it on in Settings → Downloads."
            ));
        }
        if let Some((ext, found)) = state.sources.resolve_url(url).await {
            return Ok(ResolvedUrl {
                source_id: ext.id.clone(),
                source_name: ext.name.clone(),
                entry: SourceEntry {
                    id: found.id,
                    title: found.title,
                    cover: found.cover,
                },
                chapter_id: found.chapter,
            });
        }
        return err(
            "yomimi doesn't recognise this link. Paste a MangaDex link or a link to a site one of your extensions supports, or search a source instead.",
        );
    };
    let (entry, chapter_id) = match target {
        UrlTarget::Series(id) => (source.entry(&id).await?, None),
        UrlTarget::Chapter(id) => (source.chapter_series(&id).await?, Some(id)),
    };
    Ok(ResolvedUrl {
        source_id: source.id().to_string(),
        source_name: source.name().to_string(),
        entry,
        chapter_id,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn download_preview(
    state: State<'_, AppState>,
    source_id: String,
    entry_id: String,
) -> Result<DownloadPreview> {
    let source = state.online_source(&source_id).await?;
    let chapters = source.chapters(&entry_id).await?;
    if let Some(n) = super::bookmarks::newest(&chapters) {
        state.store.bookmark_seen(&source_id, &entry_id, n).await?;
    }
    let credit = state
        .builtins
        .get(&source_id)
        .ok()
        .map(|b| b.credit().to_string());
    Ok(DownloadPreview {
        source_name: state.source_name(&source_id),
        source_id,
        credit,
        novel: source.is_novel(),
        chapters,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn queue_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BatchRequest,
) -> Result<usize> {
    if request.series.trim().is_empty() {
        return err("The series needs a name.");
    }
    let source = state.online_source(&request.source_id).await?;
    let all = source.chapters(&request.entry_id).await?;
    let selected: Vec<Chapter> = if request.chapter_ids.is_empty() {
        let ranges = parse_ranges(request.range.as_deref().unwrap_or("all"))?;
        select_chapters(
            &all,
            &ranges,
            request.language.as_deref(),
            request.group.as_deref(),
        )
    } else {
        let wanted: HashSet<&str> = request.chapter_ids.iter().map(String::as_str).collect();
        all.iter()
            .filter(|c| wanted.contains(c.id.as_str()))
            .cloned()
            .collect()
    };
    if selected.is_empty() {
        return err("No chapters match your selection.");
    }
    let n = queue_chapters(
        &state,
        request.media_id,
        &request.source_id,
        &request.series,
        &selected,
        request.options,
    )
    .await?;
    let _ = app.emit("downloads-changed", ());
    Ok(n)
}

pub(crate) async fn queue_chapters(
    state: &AppState,
    media_id: Option<i64>,
    source_id: &str,
    series: &str,
    chapters: &[Chapter],
    options: DownloadSettings,
) -> Result<usize> {
    let mut options = options.clamped();
    if state.manga_source(source_id).is_ok_and(|s| s.is_novel()) {
        options.format = OutputFormat::Epub;
    }
    let jobs = plan_jobs(chapters, options.grouping, &options.volume_ranges)?;
    let series = series.trim();
    let dir = if options.series_folder {
        state.paths.manga_dir().join(safe_name(series))
    } else {
        state.paths.manga_dir()
    };
    // Names that only differ in case are the same file on Windows and macOS.
    let key = |name: &str| dir.join(name).to_string_lossy().to_lowercase();
    let mut known: HashMap<String, Vec<DownloadJob>> = HashMap::new();
    for j in state.store.jobs().await? {
        known
            .entry(j.download.path.to_lowercase())
            .or_default()
            .push(j);
    }
    let mut n = 0;
    // Chapters with the same number, or a template without one, would all save to one file.
    let mut used = HashSet::new();
    for job in jobs {
        let vars = TemplateVars::for_job(series, job.kind, job.volume.as_deref(), &job.items);
        // A file with other chapters in it doesn't count as this download.
        let name = unique_name(
            output_name(&options, job.kind, &vars),
            options.format,
            |name| {
                let key = key(name);
                used.contains(&key)
                    || known.get(&key).is_some_and(|all| {
                        !all.iter().all(|j| j.holds(media_id, source_id, &job.items))
                    })
            },
        );
        let key = key(&name);
        let waiting =
            |j: &DownloadJob| matches!(j.download.state.as_str(), "queued" | "active" | "paused");
        let queued = known.get(&key).is_some_and(|all| all.iter().any(waiting));
        used.insert(key);
        if queued {
            continue;
        }
        let path = dir.join(name).to_string_lossy().into_owned();
        let id = uuid::Uuid::new_v4().to_string();
        state
            .store
            .queue_job(&NewJob {
                id: &id,
                media_id,
                title: series,
                series,
                source_id,
                path: &path,
                kind: job.kind,
                volume: job.volume.as_deref(),
                items: &job.items,
                options: &options,
            })
            .await?;
        n += 1;
    }
    state.downloads_wake.notify_one();
    Ok(n)
}
