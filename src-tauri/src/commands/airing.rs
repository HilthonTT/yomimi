use tauri::State;
use yomimi_core::{
    AiringEpisode, AutoHistory, AutoRule, AutoRuleView, BehindEntry, ListStatus, MediaKind,
};

use crate::AppState;
use crate::error::{Result, err};

#[tauri::command(rename_all = "snake_case")]
pub async fn airing_schedule(
    state: State<'_, AppState>,
    from: i64,
    to: i64,
) -> Result<Vec<AiringEpisode>> {
    let settings = state.settings().await;
    if settings.offline_mode {
        return err("Offline mode is on. Turn it off in Settings to load the schedule.");
    }
    Ok(state
        .anilist
        .schedule(from, to, settings.show_adult)
        .await?)
}

#[tauri::command]
pub async fn behind_list(state: State<'_, AppState>) -> Result<Vec<BehindEntry>> {
    let library = state.store.library(Some(MediaKind::Anime)).await?;
    let watching: Vec<_> = library
        .into_iter()
        .filter(|e| matches!(e.status, ListStatus::Current | ListStatus::Repeating))
        .collect();
    let missing: Vec<i64> = {
        let known = state.airing.read().await;
        watching
            .iter()
            .map(|e| e.media.id)
            .filter(|id| !known.contains_key(id))
            .collect()
    };
    if !missing.is_empty() && !state.settings().await.offline_mode {
        match state.anilist.airing(&missing).await {
            Ok(list) => {
                let mut known = state.airing.write().await;
                for (_, s) in list {
                    known.insert(s.media_id, s);
                }
            }
            Err(e) => tracing::warn!("airing status: {e:#}"),
        }
    }
    let known = state.airing.read().await;
    let mut out: Vec<BehindEntry> = watching
        .into_iter()
        .filter_map(|e| {
            let latest = known.get(&e.media.id)?.latest_aired?;
            (latest as f64 > e.progress).then_some(BehindEntry {
                media: e.media,
                progress: e.progress,
                latest_aired: latest,
            })
        })
        .collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.latest_aired - b.progress as i64));
    Ok(out)
}

#[tauri::command]
pub async fn auto_rules(state: State<'_, AppState>) -> Result<Vec<AutoRuleView>> {
    let mut out = vec![];
    for rule in state.store.auto_rules().await? {
        let media = state.store.cached_media(rule.media_id).await?;
        let last_episode = state.store.last_auto_episode(rule.media_id).await?;
        out.push(AutoRuleView {
            rule,
            media,
            last_episode,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn save_auto_rule(state: State<'_, AppState>, rule: AutoRule) -> Result<i64> {
    let media = super::anime::summary(&state, rule.media_id).await?;
    if media.kind != MediaKind::Anime {
        return err("Auto-download rules are for anime only.");
    }
    state.store.upsert_media(&media).await?;
    let id = state.store.save_auto_rule(&rule).await?;
    state.airing_wake.notify_one();
    Ok(id)
}

#[tauri::command]
pub async fn delete_auto_rule(state: State<'_, AppState>, id: i64) -> Result<()> {
    Ok(state.store.delete_auto_rule(id).await?)
}

#[tauri::command]
pub async fn auto_history(state: State<'_, AppState>) -> Result<Vec<AutoHistory>> {
    Ok(state.store.auto_history(50).await?)
}

#[tauri::command]
pub async fn check_airing_now(state: State<'_, AppState>) -> Result<()> {
    state.airing_wake.notify_one();
    Ok(())
}
