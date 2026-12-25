//! Starting the next episode, from the player or while casting.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct NextEpisode {
    pub(super) run: Callback<()>,
    pub(super) loading: RwSignal<bool>,
    pub(super) available: Memo<bool>,
}

pub(super) fn next_episode(session: &PlaybackSession) -> NextEpisode {
    let toast = toasts();
    let settings = expect_context::<AppSettings>().0;
    let playback = expect_context::<Playback>().0;
    let next_loading = RwSignal::new(false);
    let total_eps = RwSignal::new(None::<i64>);
    let fillers = StoredValue::new(None::<yomimi_core::FillerInfo>);
    let skipped_filler = t("player.skipped_filler");
    if let Some(media) = session.media_id.filter(|_| session.playlist.is_none()) {
        leptos::task::spawn_local(async move {
            if let Ok(d) = ipc::media_details(media).await {
                total_eps.set(d.summary.episodes.filter(|n| *n > 0));
                if let Some(mal) = d.id_mal
                    && settings.get_untracked().is_some_and(|s| s.skip_filler)
                    && let Ok(f) = ipc::filler_episodes(mal).await
                {
                    fillers.set_value(Some(f));
                }
            }
        });
    }

    let last_in_playlist = t("player.last_in_playlist");
    let last_episode = t("player.last_episode");
    let no_streams = t("details.no_streams");
    // The person may have left the player, or started something else, while it was opening.
    let show = move |new: PlaybackSession| {
        if next_loading.try_set(false).is_none() {
            playback.set(Some(new));
            return;
        }
        leptos::task::spawn_local(async move {
            let _ = ipc::close_session(&new.id, 0.0).await;
        });
    };
    let next_episode = {
        let s = session.clone();
        Callback::new(move |_: ()| {
            if next_loading.get_untracked() {
                return;
            }
            if s.playlist.is_some() {
                next_loading.set(true);
                leptos::task::spawn_local(async move {
                    let res = ipc::playlist_next().await;
                    match res {
                        Ok(Some(new)) => return show(new),
                        Ok(None) => toast.info(last_in_playlist),
                        Err(e) => toast.error(e),
                    }
                    next_loading.try_set(false);
                });
                return;
            }
            let (Some(media), Some(ep)) = (s.media_id, s.episode) else {
                return;
            };
            if total_eps.get_untracked().is_some_and(|t| ep >= t as f64) {
                toast.info(last_episode);
                return;
            }
            next_loading.set(true);
            let prefs = settings
                .get_untracked()
                .map(|s| yomimi_core::ReleasePrefs::new(&s.preferred_resolution, &s.torrent_search))
                .unwrap_or_default();
            let prefer_local = settings
                .get_untracked()
                .is_none_or(|s| s.local.prefer_local);
            let skip_filler = settings.get_untracked().is_some_and(|s| s.skip_filler);
            let next = fillers
                .get_value()
                .filter(|_| skip_filler)
                .map(|f| f.next_canon(ep, total_eps.get_untracked().map(|t| t as f64)))
                .unwrap_or(ep + 1.0);
            if next > ep + 1.0 {
                toast.info(skipped_filler.replace("{0}", &(next - ep - 1.0).to_string()));
            }
            leptos::task::spawn_local(async move {
                let local = if prefer_local {
                    ipc::play_local_episode(media, next).await.ok()
                } else {
                    None
                };
                let res = match local {
                    Some(s) => Ok(s),
                    None => match ipc::find_streams(media, next).await {
                        Ok(groups) => match yomimi_core::best_candidate(&groups, &prefs) {
                            Some(c) => ipc::play_episode(media, next, &c).await,
                            None => Err(no_streams.to_string()),
                        },
                        Err(e) => Err(e),
                    },
                };
                match res {
                    Ok(new) => show(new),
                    Err(e) => {
                        next_loading.try_set(false);
                        toast.error(e);
                    }
                }
            });
        })
    };
    let playlist_next = session.playlist.as_ref().map(|p| p.index + 1 < p.total);
    let episode_now = session.episode.filter(|_| session.media_id.is_some());
    let has_next = Memo::new(move |_| {
        playlist_next.unwrap_or_else(|| {
            episode_now.is_some_and(|ep| total_eps.get().is_none_or(|t| ep < t as f64))
        })
    });
    NextEpisode {
        run: next_episode,
        loading: next_loading,
        available: has_next,
    }
}
