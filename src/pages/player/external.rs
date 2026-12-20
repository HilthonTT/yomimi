//! Shown while an external player (mpv, VLC, MPC-HC) plays the episode.

use super::*;

#[component]
pub(super) fn ExternalView(session: PlaybackSession) -> impl IntoView {
    let toast = toasts();
    let navigate = use_navigate();
    let ended = expect_context::<ExternalEnded>().0;
    let playback = expect_context::<Playback>().0;
    let id = session.id.clone();
    let finished = move || ended.get().as_deref() == Some(id.as_str());
    let player = session.external.clone().unwrap_or_default();
    let back = {
        let navigate = navigate.clone();
        move || {
            if let Some(m) = playback.get_untracked().and_then(|s| s.media_id) {
                navigate(&format!("/media/{m}"), Default::default());
            } else {
                navigate("/", Default::default());
            }
        }
    };
    let stop = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::stop_external().await {
                toast.error(e);
            }
        });
    };
    let last_in_playlist = t("player.last_in_playlist");
    let next = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::playlist_next().await {
                Ok(Some(s)) => playback.set(Some(s)),
                Ok(None) => toast.info(last_in_playlist),
                Err(e) => toast.error(e),
            }
        });
    };
    let playlist = session.playlist.clone();
    view! {
        <div class="grid h-full place-items-center bg-bg p-8 text-center">
            <div class="max-w-md">
                <div class="mx-auto mb-6 grid h-16 w-16 place-items-center rounded-full bg-accent-bg text-accent-fg">
                    <Icon name="play" class="h-7 w-7"/>
                </div>
                <h1 class="text-xl font-semibold tracking-tight">{session.title.clone()}</h1>
                <p class="mt-2 text-sm text-muted">
                    {
                        let player = player.clone();
                        let finished = finished.clone();
                        move || if finished() { tf("player.ext_closed", &[&player]) } else { tf("player.ext_playing", &[&player]) }
                    }
                </p>
                {playlist.clone().map(|p| view! {
                    <p class="mt-1 text-xs text-faint">{tf("player.playlist_pos", &[&p.name, &(p.index + 1).to_string(), &p.total.to_string()])}</p>
                })}
                <div class="mt-8 flex flex-wrap justify-center gap-3">
                    {
                        let finished = finished.clone();
                        move || (!finished()).then(|| view! {
                            <button class=BTN on:click=stop><Icon name="x" class="h-4 w-4"/>{tf("player.close_ext", &[&session.external.clone().unwrap_or_default()])}</button>
                        })
                    }
                    {playlist.filter(|p| p.index + 1 < p.total).map(|_| view! {
                        <button class=BTN on:click=next><Icon name="next" class="h-4 w-4"/>{t("player.next_in_playlist")}</button>
                    })}
                    <button class=BTN_PRIMARY on:click=move |_| back()><Icon name="back" class="h-4 w-4"/>{t("novel.back")}</button>
                </div>
            </div>
        </div>
    }
}
