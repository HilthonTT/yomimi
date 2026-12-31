use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, State};
use yomimi_core::{
    Browse, EpisodeQuery, FillerInfo, MediaDetails, MediaKind, MediaSummary, PlaybackSession,
    ReleasePrefs, SkipTimes, StreamCandidate, StreamKind, StreamResults, TorrentSite, rank,
};
use yomimi_media::Input;
use yomimi_media::torrent::Want;

use crate::AppState;
use crate::error::{Result, err};

async fn ensure_online(state: &AppState) -> Result<()> {
    if state.settings().await.offline_mode {
        return err("Offline mode is on. Turn it off in Settings to browse AniList.");
    }
    Ok(())
}

/// How long a browse list is shown without asking AniList again.
const BROWSE_FRESH_SECS: i64 = 15 * 60;
const BROWSE_REFRESH_WAIT: Duration = Duration::from_secs(8);

#[tauri::command(rename_all = "snake_case")]
pub async fn browse(
    state: State<'_, AppState>,
    kind: MediaKind,
    browse: Browse,
    page: Option<u32>,
) -> Result<Vec<MediaSummary>> {
    let page = page.unwrap_or(1).max(1);
    let mut key = format!("{}/{browse:?}/{page}", kind.as_str());
    if browse == Browse::Season {
        let (season, year) = yomimi_anilist::current_season();
        key = format!("{key}/{season}{year}");
    }
    let cached = state.store.cached_browse(&key).await?;
    if let Some((items, fetched_at)) = &cached
        && (0..BROWSE_FRESH_SECS).contains(&(yomimi_store::now() - fetched_at))
    {
        return Ok(items.clone());
    }
    let Some((old, _)) = cached else {
        ensure_online(&state).await?;
        let items = state.anilist.browse(kind, browse, page).await?;
        state.store.cache_browse(&key, &items).await?;
        return Ok(items);
    };
    if state.settings().await.offline_mode {
        return Ok(old);
    }
    // With an older list at hand, a slow or failing AniList isn't worth waiting for.
    match tokio::time::timeout(
        BROWSE_REFRESH_WAIT,
        state.anilist.browse(kind, browse, page),
    )
    .await
    {
        Ok(Ok(items)) => {
            state.store.cache_browse(&key, &items).await?;
            Ok(items)
        }
        Ok(Err(e)) => {
            tracing::warn!("browse {key}, showing the saved list: {e:#}");
            Ok(old)
        }
        Err(_) => {
            tracing::warn!("browse {key}, showing the saved list: AniList took too long");
            Ok(old)
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn search_media(
    state: State<'_, AppState>,
    kind: MediaKind,
    query: String,
    page: Option<u32>,
) -> Result<Vec<MediaSummary>> {
    ensure_online(&state).await?;
    let adult = state.settings().await.show_adult;
    Ok(state
        .anilist
        .search(&query, kind, adult, page.unwrap_or(1))
        .await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn media_details(state: State<'_, AppState>, id: i64) -> Result<MediaDetails> {
    let offline = state.settings().await.offline_mode;
    let mut details = if offline {
        None
    } else {
        let token = state.token().await;
        match state.anilist.details(id, token.as_deref()).await {
            Ok(d) => {
                state.store.cache_details(&d).await?;
                Some(d)
            }
            Err(e) => {
                tracing::warn!("details {id}: {e:#}");
                None
            }
        }
    };
    if details.is_none() {
        details = state.store.cached_details(id).await?;
        // The cached copy may hold a list entry that was removed since.
        if let Some(d) = &mut details {
            d.list_entry = None;
        }
    }
    let Some(mut d) = details else {
        return err("Couldn't load this title and it isn't cached for offline use.");
    };
    // The local row is newer than AniList until it has been pushed.
    if let Some(local) = state.store.entry(id).await? {
        d.list_entry = Some(local);
    } else if state.store.is_pending_delete(id).await? {
        d.list_entry = None;
    }
    Ok(d)
}

pub(crate) async fn summary(state: &AppState, id: i64) -> Result<MediaSummary> {
    if let Some(m) = state.store.cached_media(id).await? {
        return Ok(m);
    }
    state.check_online().await?;
    let d = state.anilist.details(id, None).await?;
    state.store.cache_details(&d).await?;
    Ok(d.summary)
}

pub(crate) async fn episode_query(
    state: &AppState,
    media_id: i64,
    episode: f64,
) -> Result<EpisodeQuery> {
    let details = match state.store.cached_details(media_id).await? {
        Some(d) => d,
        None => {
            state.check_online().await?;
            state.anilist.details(media_id, None).await?
        }
    };
    let s = &details.summary;
    let mut titles: Vec<String> = [s.title.romaji.clone(), s.title.english.clone()]
        .into_iter()
        .flatten()
        .collect();
    titles.extend(details.synonyms.iter().filter(|t| t.is_ascii()).cloned());
    titles.dedup();
    let query = EpisodeQuery {
        anilist_id: media_id,
        mal_id: details.id_mal,
        titles,
        episode,
        absolute_episode: None,
        total_episodes: s.episodes,
        resolution: Some(state.settings().await.preferred_resolution),
    };
    Ok(query)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn find_streams(
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
) -> Result<Vec<StreamResults>> {
    state.check_online().await?;
    let query = episode_query(&state, media_id, episode).await?;
    let sources = state.anime_sources().await;
    if sources.is_empty() {
        return err(
            "No torrent sites or anime extensions yet. Add a site in Settings → Playback → Torrent sites, or an extension in Settings → Extensions.",
        );
    }
    let settings = state.settings().await;
    let prefs = ReleasePrefs::new(&settings.preferred_resolution, &settings.torrent_search);
    let futures = sources.into_iter().map(|(id, name, source)| {
        let q = query.clone();
        let prefs = prefs.clone();
        async move {
            let (mut candidates, error) = match source.episode(&q).await {
                Ok(c) => (c, None),
                Err(e) => (vec![], Some(format!("{e:#}"))),
            };
            rank(&mut candidates, &prefs);
            StreamResults {
                source_id: id,
                source_name: name,
                candidates,
                error,
            }
        }
    });
    Ok(futures::future::join_all(futures).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_torrent_site(state: State<'_, AppState>, site: TorrentSite) -> Result<usize> {
    state.check_online().await?;
    let source = yomimi_builtin::torrents::SiteSource::new(&site, state.http.clone())?;
    let items = source.search("").await?;
    if items.is_empty() {
        return err(format!(
            "{} answered, but its feed was empty.",
            source.name()
        ));
    }
    Ok(items.len())
}

pub(crate) async fn season_of(state: &AppState, media_id: Option<i64>) -> Option<u32> {
    let media = state.store.cached_media(media_id?).await.ok()??;
    [media.title.romaji, media.title.english]
        .into_iter()
        .flatten()
        .find_map(|t| yomimi_media::torrent::season_in_name(&t))
}

pub(crate) async fn resume_point(
    state: &AppState,
    media_id: i64,
    episode: f64,
) -> anyhow::Result<Option<f64>> {
    Ok(state
        .store
        .entry(media_id)
        .await?
        .filter(|e| (e.progress + 1.0 - episode).abs() < f64::EPSILON)
        .and_then(|e| e.position)
        .filter(|p| *p > 5.0))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn play_episode(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
    candidate: StreamCandidate,
) -> Result<PlaybackSession> {
    state.check_online().await?;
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
        .unwrap_or_else(|| candidate.title.clone());
    let debrid = state.settings().await.debrid;
    if candidate.kind == StreamKind::Magnet && debrid.enabled() && debrid.stream {
        return Ok(super::debrid::play(&app, &state, media_id, episode, &candidate).await?);
    }
    let input = match candidate.kind {
        StreamKind::Magnet | StreamKind::Torrent => {
            let want = Want {
                hint: candidate.file_hint.as_deref(),
                episode: Some(episode),
                season: season_of(&state, Some(media_id)).await,
            };
            let added = state.hub.torrents.add(&candidate.url, want).await?;
            state
                .store
                .tag_torrent(
                    &added.handle.info_hash().as_string(),
                    Some(media_id),
                    Some(episode),
                )
                .await?;
            Input::Torrent {
                id: added.handle.id(),
                file: added.file,
            }
        }
        StreamKind::Direct => Input::Url {
            url: candidate.url.clone(),
            headers: candidate.headers.clone(),
        },
    };
    let resume = resume_point(&state, media_id, episode).await?;
    Ok(crate::external::start(
        &app,
        input,
        title,
        Some(media_id),
        Some(episode),
        resume,
        None,
    )
    .await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn play_torrent_file(
    app: AppHandle,
    state: State<'_, AppState>,
    torrent_id: usize,
    file: usize,
) -> Result<PlaybackSession> {
    let tags = state.store.torrent_tags().await?;
    let torrents = &state.hub.torrents;
    let h = if state.settings().await.offline_mode {
        torrents.downloaded(torrent_id, file).await?
    } else {
        torrents.select(torrent_id, file).await?
    };
    let torrent_id = h.id();
    let hash = h.info_hash().as_string();
    let (media_id, episode) = tags
        .into_iter()
        .find(|t| t.0 == hash)
        .map(|t| (t.1, t.2))
        .unwrap_or((None, None));
    let season = season_of(&state, media_id).await;
    let episode = yomimi_media::torrent::file_entries(&h).map_or(episode, |files| {
        yomimi_media::torrent::episode_of_file(&files, file, episode, season)
    });
    let name = yomimi_media::torrent::status(&h)
        .files
        .into_iter()
        .find(|f| f.index == file)
        .map(|f| f.name)
        .unwrap_or_default();
    let resume = match (media_id, episode) {
        (Some(m), Some(e)) => resume_point(&state, m, e).await?,
        _ => None,
    };
    Ok(crate::external::start(
        &app,
        Input::Torrent {
            id: torrent_id,
            file,
        },
        name,
        media_id,
        episode,
        resume,
        None,
    )
    .await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn play_local_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<PlaybackSession>> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => match super::pick_file(&app, "Video", &["mkv", "mp4", "webm", "avi", "m4v", "mov"])
            .await
        {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    let title = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Some(
        state
            .hub
            .open(Input::File(path), title, None, None, None)
            .await?,
    ))
}

#[derive(Deserialize)]
struct AniSkip {
    found: bool,
    #[serde(default)]
    results: Vec<AniSkipResult>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AniSkipResult {
    interval: AniSkipInterval,
    skip_type: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AniSkipInterval {
    start_time: f64,
    end_time: f64,
}

/// Opening/ending timestamps from the AniSkip community database.
#[tauri::command(rename_all = "snake_case")]
pub async fn skip_times(
    state: State<'_, AppState>,
    mal_id: i64,
    episode: f64,
    duration: f64,
) -> Result<SkipTimes> {
    if state.settings().await.offline_mode {
        return Ok(SkipTimes { op: None, ed: None });
    }
    let url = format!(
        "https://api.aniskip.com/v2/skip-times/{mal_id}/{}?types=op&types=ed&episodeLength={}",
        episode.floor() as i64,
        duration.round() as i64
    );
    let res: AniSkip = match state
        .http
        .get(url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .and_then(|r| r.error_for_status())
    {
        Ok(r) => match r.json().await {
            Ok(v) => v,
            Err(_) => return Ok(SkipTimes { op: None, ed: None }),
        },
        Err(e) => {
            tracing::debug!("skip times unavailable: {e}");
            return Ok(SkipTimes { op: None, ed: None });
        }
    };
    let mut out = SkipTimes { op: None, ed: None };
    if res.found {
        for r in res.results {
            let span = Some((r.interval.start_time, r.interval.end_time));
            match r.skip_type.as_str() {
                "op" => out.op = span,
                "ed" => out.ed = span,
                _ => {}
            }
        }
    }
    Ok(out)
}

fn filler_cache()
-> &'static std::sync::Mutex<std::collections::HashMap<i64, (std::time::Instant, FillerInfo)>> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<i64, (std::time::Instant, FillerInfo)>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn filler_episodes(state: State<'_, AppState>, mal_id: i64) -> Result<FillerInfo> {
    const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
    if let Some((at, info)) = filler_cache().lock().unwrap().get(&mal_id)
        && at.elapsed() < DAY
    {
        return Ok(info.clone());
    }
    let mut info = FillerInfo::default();
    if state.settings().await.offline_mode {
        return Ok(info);
    }
    for page in 1..=25 {
        if page > 1 {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }
        let url = format!("https://api.jikan.moe/v4/anime/{mal_id}/episodes?page={page}");
        let res = state
            .http
            .get(url)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .and_then(|r| r.error_for_status());
        let v: serde_json::Value = match res {
            Ok(r) => match r.json().await {
                Ok(v) => v,
                Err(_) => break,
            },
            Err(e) => {
                tracing::debug!("filler list unavailable: {e}");
                return Ok(info);
            }
        };
        for ep in v["data"].as_array().into_iter().flatten() {
            let Some(n) = ep["mal_id"].as_f64() else {
                continue;
            };
            if ep["filler"].as_bool() == Some(true) {
                info.filler.push(n);
            }
            if ep["recap"].as_bool() == Some(true) {
                info.recap.push(n);
            }
        }
        if v["pagination"]["has_next_page"].as_bool() != Some(true) {
            break;
        }
    }
    filler_cache()
        .lock()
        .unwrap()
        .insert(mal_id, (std::time::Instant::now(), info.clone()));
    Ok(info)
}
