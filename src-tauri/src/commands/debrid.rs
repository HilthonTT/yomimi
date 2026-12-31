use tauri::{AppHandle, Emitter, State};
use yomimi_core::{
    DebridAccount, DebridFile, DebridTorrent, PlaybackSession, StreamCandidate, StreamKind,
};
use yomimi_media::Input;
use yomimi_media::torrent::Want;

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command]
pub async fn debrid_set_key(
    state: State<'_, AppState>,
    provider: String,
    key: String,
) -> Result<DebridAccount> {
    let Some(user) = crate::debrid::key_name(&provider) else {
        return err("Choose a debrid service first.");
    };
    state.check_online().await?;
    let account = yomimi_debrid::Debrid::new(&provider, &key)?
        .account()
        .await?;
    crate::token::save_secret(&state.paths.data, user, key.trim()).await?;
    Ok(account)
}

#[tauri::command]
pub async fn debrid_clear_key(state: State<'_, AppState>, provider: String) -> Result<()> {
    if let Some(user) = crate::debrid::key_name(&provider) {
        crate::token::clear_secret(&state.paths.data, user).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn debrid_account(state: State<'_, AppState>) -> Result<Option<DebridAccount>> {
    let cfg = state.settings().await.debrid;
    let Some(user) = crate::debrid::key_name(&cfg.provider) else {
        return Ok(None);
    };
    if crate::token::load_secret(&state.paths.data, user)
        .await
        .is_none()
    {
        return Ok(None);
    }
    match crate::debrid::service(&state).await? {
        Some(d) => Ok(Some(d.account().await?)),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn debrid_list(state: State<'_, AppState>) -> Result<Vec<DebridTorrent>> {
    match crate::debrid::service(&state).await? {
        Some(d) => Ok(d.list().await?),
        None => Ok(vec![]),
    }
}

#[tauri::command]
pub async fn debrid_delete(state: State<'_, AppState>, id: String) -> Result<()> {
    match crate::debrid::service(&state).await? {
        Some(d) => Ok(d.delete(&id).await?),
        None => err("No debrid service is set up."),
    }
}

#[tauri::command]
pub async fn debrid_fetch(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    state.check_online().await?;
    crate::debrid::fetch(app, id);
    Ok(())
}

pub async fn play(
    app: &AppHandle,
    state: &AppState,
    media_id: i64,
    episode: f64,
    candidate: &StreamCandidate,
) -> anyhow::Result<PlaybackSession> {
    let want = Want {
        hint: candidate.file_hint.as_deref(),
        episode: Some(episode),
        season: super::anime::season_of(state, Some(media_id)).await,
    };
    let (url, name) = crate::debrid::resolve(app, &candidate.url, want).await?;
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
        .unwrap_or(name);
    let resume = super::anime::resume_point(state, media_id, episode).await?;
    let input = Input::Url {
        url,
        headers: Default::default(),
    };
    crate::external::start(
        app,
        input,
        title,
        Some(media_id),
        Some(episode),
        resume,
        None,
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn debrid_play(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
    candidate: StreamCandidate,
) -> Result<PlaybackSession> {
    if candidate.kind != StreamKind::Magnet {
        return err("Only magnet links can go through a debrid service.");
    }
    Ok(play(&app, &state, media_id, episode, &candidate).await?)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn debrid_download(
    app: AppHandle,
    state: State<'_, AppState>,
    media_id: i64,
    episode: f64,
    candidate: StreamCandidate,
) -> Result<String> {
    if candidate.kind != StreamKind::Magnet {
        return err("Only magnet links can go through a debrid service.");
    }
    let Some(d) = crate::debrid::service(&state).await? else {
        return err("No debrid service is set up.");
    };
    let folder = super::anime::summary(&state, media_id)
        .await?
        .title
        .display();
    let season = super::anime::season_of(&state, Some(media_id)).await;
    crate::debrid::download(
        app.clone(),
        candidate.url.clone(),
        candidate.file_hint.clone(),
        Some(episode),
        season,
        folder,
        None,
    );
    let _ = app.emit("debrid-changed", ());
    Ok(d.name().to_string())
}

#[tauri::command]
pub async fn debrid_files(state: State<'_, AppState>, id: String) -> Result<Vec<DebridFile>> {
    let Some(d) = crate::debrid::service(&state).await? else {
        return err("No debrid service is set up.");
    };
    let t = d.info(&id).await?;
    if !t.ready() || t.files.is_empty() {
        return err(format!("{} hasn't finished this torrent yet.", d.name()));
    }
    let mut files: Vec<DebridFile> = t
        .files
        .into_iter()
        .filter(|f| yomimi_core::is_video_name(&f.name))
        .collect();
    files.sort_by_key(|f| f.name.to_lowercase());
    Ok(files)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn debrid_play_file(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    file_id: String,
) -> Result<PlaybackSession> {
    let Some(d) = crate::debrid::service(&state).await? else {
        return err("No debrid service is set up.");
    };
    let t = d.info(&id).await?;
    let Some(file) = t.files.iter().find(|f| f.id == file_id) else {
        return err("That file isn't in the torrent.");
    };
    let title = file
        .name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&file.name)
        .to_string();
    let url = d.link(&t, &file_id).await?;
    let input = Input::Url {
        url,
        headers: Default::default(),
    };
    Ok(crate::external::start(&app, input, title, None, None, None, None).await?)
}

#[tauri::command]
pub async fn debrid_cached(state: State<'_, AppState>, urls: Vec<String>) -> Result<Vec<String>> {
    let Some(d) = crate::debrid::service(&state).await? else {
        return Ok(vec![]);
    };
    if !d.checks_cache() {
        return Ok(vec![]);
    }
    let magnets: Vec<String> = urls
        .into_iter()
        .filter(|u| u.starts_with("magnet:"))
        .collect();
    Ok(d.cached(&magnets).await?.into_iter().collect())
}
