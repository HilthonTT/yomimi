//! Moving titles from one manga source to another, for when a site closes or an extension breaks.

use tauri::State;
use yomimi_core::{SourceEntry, SourceMove, SourceTitle, SourceUsage, TitleMatch};
use yomimi_library::similarity;

use crate::AppState;
use crate::error::Result;

const SHOWN: usize = 8;

/// Includes sources that are turned off or uninstalled, which is when moving matters most.
#[tauri::command]
pub async fn source_usage(state: State<'_, AppState>) -> Result<Vec<SourceUsage>> {
    let used = state.store.source_usage().await?;
    Ok(used
        .into_iter()
        .map(|(id, titles)| SourceUsage {
            source_name: state.source_name(&id),
            source_id: id,
            titles,
        })
        .collect())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn titles_on_source(
    state: State<'_, AppState>,
    source_id: String,
) -> Result<Vec<SourceTitle>> {
    Ok(state.store.titles_on_source(&source_id).await?)
}

/// Looks for a title on the source it might move to.
#[tauri::command(rename_all = "snake_case")]
pub async fn match_title(
    state: State<'_, AppState>,
    source_id: String,
    title: SourceTitle,
) -> Result<TitleMatch> {
    let source = state.online_source(&source_id).await?;
    let mut names = vec![title.entry.title.clone()];
    let mut picked = None;
    if let Some(id) = title.media_id {
        if let Some(m) = state.store.cached_media(id).await? {
            names.extend(
                [m.title.romaji, m.title.english, m.title.native]
                    .into_iter()
                    .flatten(),
            );
        }
        picked = state
            .store
            .source_links(id)
            .await?
            .into_iter()
            .find(|l| l.source_id == source_id);
    }
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| !n.trim().is_empty() && seen.insert(n.to_lowercase()));

    let mut found: Vec<SourceEntry> = vec![];
    for name in &names {
        for e in source.search(name).await? {
            if !found.iter().any(|f| f.id == e.id) {
                found.push(e);
            }
        }
        // Other names are only worth a request when this one didn't settle it.
        if found.iter().any(|e| closeness(&names, e) == 1.0) {
            break;
        }
    }
    let mut result = rank(&names, found);
    if let Some(l) = picked {
        result.entries.retain(|e| e.id != l.entry_id);
        result.entries.insert(
            0,
            SourceEntry {
                id: l.entry_id,
                title: l.entry_title,
                cover: None,
            },
        );
        result.sure = true;
    }
    Ok(result)
}

fn closeness(names: &[String], e: &SourceEntry) -> f64 {
    names
        .iter()
        .map(|n| similarity(n, &e.title))
        .fold(0.0, f64::max)
}

/// Only the same name counts as sure: a sequel or spin-off can differ by a single word.
fn rank(names: &[String], found: Vec<SourceEntry>) -> TitleMatch {
    let mut scored: Vec<(f64, SourceEntry)> = found
        .into_iter()
        .map(|e| (closeness(names, &e), e))
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let same = scored.iter().filter(|(s, _)| *s == 1.0).count();
    TitleMatch {
        sure: same == 1,
        entries: scored.into_iter().take(SHOWN).map(|(_, e)| e).collect(),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_titles(
    state: State<'_, AppState>,
    from: String,
    to: String,
    moves: Vec<SourceMove>,
) -> Result<usize> {
    state.manga_source(&to)?;
    Ok(state.store.move_titles(&from, &to, &moves).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(titles: &[&str]) -> Vec<SourceEntry> {
        titles
            .iter()
            .map(|t| SourceEntry {
                id: format!("/{t}"),
                title: t.to_string(),
                cover: None,
            })
            .collect()
    }

    #[test]
    fn only_the_same_name_is_sure() {
        let names = [
            "Shingeki no Kyojin".to_string(),
            "Attack on Titan".to_string(),
        ];
        let m = rank(
            &names,
            entries(&[
                "Attack on Titan: No Regrets",
                "Something Else",
                "attack on titan",
            ]),
        );
        assert!(m.sure);
        assert_eq!(m.entries[0].title, "attack on titan");
        assert_eq!(m.entries[1].title, "Attack on Titan: No Regrets");

        assert!(!rank(&names, entries(&["Attack on Titan: No Regrets"])).sure);
        assert!(
            !rank(&names, entries(&["Attack on Titan", "Attack on Titan!"])).sure,
            "two with the same name need a look"
        );
        assert!(rank(&names, vec![]).entries.is_empty());
    }
}
