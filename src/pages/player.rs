use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::prelude::*;
use yomimi_core::{PlaybackSession, SkipTimes, StreamCandidate, StreamKind, SubtitleSnapshot, SubtitleTrack};

use crate::app::{AppSettings, Immersive, Playback};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::Spinner;
use crate::i18n::t;
use crate::ipc;
use crate::util::fmt_time;

#[wasm_bindgen(module = "/src/js/glue.js")]
extern "C" {
    #[wasm_bindgen(js_name = subsCreate, catch)]
    async fn subs_create(video: &web_sys::HtmlVideoElement, content: &str, fonts: Vec<String>, offset: f64) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = subsSetTrack)]
    fn subs_set_track(r: &JsValue, content: &str);
    #[wasm_bindgen(js_name = subsSetOffset)]
    fn subs_set_offset(r: &JsValue, offset: f64);
    #[wasm_bindgen(js_name = subsAddFont)]
    fn subs_add_font(r: &JsValue, url: &str);
    #[wasm_bindgen(js_name = subsDestroy)]
    fn subs_destroy(r: &JsValue);
}

#[component]
pub fn Player() -> impl IntoView {
    let playback = expect_context::<Playback>().0;
    let immersive = expect_context::<Immersive>().0;
    let navigate = use_navigate();
    immersive.set(true);
    on_cleanup(move || {
        immersive.set(false);
        leptos::task::spawn_local(async {
            let _ = ipc::set_fullscreen(false).await;
        });
    });

    view! {
        <div class="fixed inset-0 z-50 bg-black">
            {move || match playback.get() {
                Some(s) => view! { <PlayerView session=s/> }.into_any(),
                None => {
                    let navigate = navigate.clone();
                    view! {
                        <div class="grid h-full place-items-center text-center">
                            <div>
                                <p class="text-muted">"Nothing is playing."</p>
                                <button class="mt-4 text-sm text-accent-fg hover:underline" on:click=move |_| navigate("/", Default::default())>"Go home"</button>
                            </div>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

fn subs_content(header: &str, events: &[String]) -> String {
    let mut s = String::with_capacity(header.len() + events.len() * 80);
    s.push_str(header);
    for e in events {
        s.push_str(e);
        s.push('\n');
    }
    s
}

fn pick_default_track(tracks: &[SubtitleTrack]) -> Option<u64> {
    let eng = |t: &&SubtitleTrack| t.language.as_deref().is_some_and(|l| l.starts_with("en"));
    tracks
        .iter()
        .find(|t| t.default && !t.forced)
        .or_else(|| tracks.iter().find(|t| eng(t) && !t.forced))
        .or(tracks.first())
        .map(|t| t.id)
}

/// Best candidate for auto-play: same resolution as preferred, then most seeders.
fn best_candidate(groups: Vec<yomimi_core::StreamResults>, preferred: &str) -> Option<StreamCandidate> {
    let mut all: Vec<StreamCandidate> = groups.into_iter().flat_map(|g| g.candidates).collect();
    all.sort_by_key(|c| {
        let res_ok = c.resolution.as_deref().is_some_and(|r| r.trim_end_matches('p') == preferred);
        let dead = c.kind != StreamKind::Direct && c.seeders.unwrap_or(0) == 0;
        (dead, !res_ok, std::cmp::Reverse(c.seeders.unwrap_or(0)))
    });
    all.into_iter().next()
}

#[component]
fn PlayerView(session: PlaybackSession) -> impl IntoView {
    let toast = toasts();
    let settings = expect_context::<AppSettings>().0;
    let playback = expect_context::<Playback>().0;

    let video = NodeRef::<html::Video>::new();
    let duration = session.probe.duration.unwrap_or(0.0);
    let base = session.play_url.rsplit_once("/play/").map(|(b, _)| b.to_string()).unwrap_or_default();
    let offset = RwSignal::new(0.0f64);
    let current = RwSignal::new(0.0f64);
    let scrub = RwSignal::new(None::<f64>);
    let playing = RwSignal::new(false);
    let buffering = RwSignal::new(true);
    let volume = RwSignal::new(1.0f64);
    let muted = RwSignal::new(false);
    let fullscreen = RwSignal::new(false);
    let controls = RwSignal::new(true);
    let menu = RwSignal::new(None::<&'static str>);
    let audio = RwSignal::new(0usize);
    let tracks = RwSignal::new(Vec::<SubtitleTrack>::new());
    let track = RwSignal::new(None::<u64>);
    let track_chosen = RwSignal::new(false);
    let downloaded = RwSignal::new(None::<f64>);
    let skip = RwSignal::new(None::<SkipTimes>);
    let next_loading = RwSignal::new(false);
    let hide_timer = StoredValue::new(0u32);

    // Subtitle renderer state (JS objects stay on this thread).
    let renderer = StoredValue::new_local(None::<JsValue>);
    let sub_header = StoredValue::new(String::new());
    let sub_events = StoredValue::new(Vec::<String>::new());
    let sub_cursor = StoredValue::new(0usize);
    let sub_fonts = StoredValue::new(Vec::<String>::new());
    let sub_creating = StoredValue::new(false);

    let position = move || offset.get() + current.get();
    let session_id = session.id.clone();

    // ---- playback control -------------------------------------------------------
    let start_at = {
        let base = base.clone();
        let id = session.id.clone();
        let play_url = session.play_url.clone();
        Callback::new(move |t: f64| {
            let (base, id, play_url) = (base.clone(), id.clone(), play_url.clone());
            buffering.set(true);
            leptos::task::spawn_local(async move {
                let start = ipc::fetch_json::<serde_json::Value>(&format!("{base}/seek/{id}?t={t:.3}"))
                    .await
                    .ok()
                    .and_then(|v| v["start"].as_f64())
                    .unwrap_or(t);
                offset.set(start);
                current.set(0.0);
                if let Some(r) = renderer.get_value() {
                    subs_set_offset(&r, start);
                }
                if let Some(v) = video.get_untracked() {
                    v.set_src(&format!("{play_url}?t={start:.3}&audio={}", audio.get_untracked()));
                    let _ = v.play();
                }
            });
        })
    };

    let seek_to = Callback::new(move |t: f64| {
            let t = if duration > 0.0 { t.clamp(0.0, (duration - 1.0).max(0.0)) } else { t.max(0.0) };
            if let Some(v) = video.get_untracked() {
                let local = t - offset.get_untracked();
                let ranges = v.buffered();
                for i in 0..ranges.length() {
                    if let (Ok(a), Ok(b)) = (ranges.start(i), ranges.end(i))
                        && local >= a
                        && local <= b - 0.5
                    {
                        v.set_current_time(local);
                        return;
                    }
                }
            }
            start_at.run(t);
    });

    let toggle_play = move || {
        if let Some(v) = video.get_untracked() {
            if v.paused() {
                let _ = v.play();
            } else {
                let _ = v.pause();
            }
        }
    };

    let set_volume = move |vol: f64| {
        let vol = vol.clamp(0.0, 1.0);
        volume.set(vol);
        if let Some(v) = video.get_untracked() {
            v.set_volume(vol);
            v.set_muted(false);
            muted.set(false);
        }
    };

    let toggle_fullscreen = move || {
        let on = !fullscreen.get_untracked();
        fullscreen.set(on);
        leptos::task::spawn_local(async move {
            let _ = ipc::set_fullscreen(on).await;
        });
    };

    let reset_subs = move || {
        if let Some(r) = renderer.get_value() {
            subs_destroy(&r);
        }
        renderer.set_value(None);
        sub_header.set_value(String::new());
        sub_events.set_value(vec![]);
        sub_cursor.set_value(0);
        sub_fonts.set_value(vec![]);
    };

    let choose_track = move |id: Option<u64>| {
        track_chosen.set(true);
        if track.get_untracked() != id {
            reset_subs();
            track.set(id);
        }
        menu.set(None);
    };

    let cycle_subs = move || {
        let list = tracks.get_untracked();
        let cur = track.get_untracked();
        let next = match cur.and_then(|c| list.iter().position(|t| t.id == c)) {
            None => list.first().map(|t| t.id),
            Some(i) if i + 1 < list.len() => Some(list[i + 1].id),
            Some(_) => None,
        };
        choose_track(next);
    };

    let next_episode = {
        let s = session.clone();
        Callback::new(move |_: ()| {
            let (Some(media), Some(ep)) = (s.media_id, s.episode) else { return };
            if next_loading.get_untracked() {
                return;
            }
            next_loading.set(true);
            let preferred = settings.get_untracked().map(|s| s.preferred_resolution).unwrap_or_else(|| "1080".into());
            leptos::task::spawn_local(async move {
                let next = ep + 1.0;
                let res = match ipc::find_streams(media, next).await {
                    Ok(groups) => match best_candidate(groups, &preferred) {
                        Some(c) => ipc::play_episode(media, next, &c).await,
                        None => Err(t("details.no_streams").to_string()),
                    },
                    Err(e) => Err(e),
                };
                next_loading.set(false);
                match res {
                    Ok(new) => playback.set(Some(new)),
                    Err(e) => toast.error(e),
                }
            });
        })
    };

    let show_controls = move || {
        controls.set(true);
        let n = hide_timer.get_value() + 1;
        hide_timer.set_value(n);
        set_timeout(
            move || {
                if hide_timer.get_value() == n && playing.get_untracked() && menu.get_untracked().is_none() {
                    controls.set(false);
                }
            },
            Duration::from_millis(2500),
        );
    };

    // ---- startup ----------------------------------------------------------------
    {
        let resume = session.resume_at.unwrap_or(0.0);
        let started = StoredValue::new(false);
        Effect::new(move |_| {
            if video.get().is_some() && !started.get_value() {
                started.set_value(true);
                start_at.run(resume);
            }
        });
    }

    // Subtitle polling: tracks, fonts and new events.
    let subs_url = session.subs_url.clone();
    let fonts_base = format!("{base}/fonts/{}", session.id);
    let poll_subs = move || {
        let (subs_url, fonts_base) = (subs_url.clone(), fonts_base.clone());
        leptos::task::spawn_local(async move {
            let tr = track.get_untracked();
            let url = match tr {
                Some(id) => format!("{subs_url}?track={id}&cursor={}", sub_cursor.get_value()),
                None => format!("{subs_url}?cursor=0"),
            };
            let Ok(snap) = ipc::fetch_json::<SubtitleSnapshot>(&url).await else { return };
            if track.get_untracked() != tr {
                return;
            }
            if snap.tracks != tracks.get_untracked() {
                tracks.set(snap.tracks.clone());
            }
            if !track_chosen.get_untracked() && tr.is_none() {
                if let Some(id) = pick_default_track(&snap.tracks) {
                    track_chosen.set(true);
                    track.set(Some(id));
                }
                return;
            }
            let Some(header) = snap.header else { return };
            let font_urls: Vec<String> = snap.fonts.iter().map(|f| format!("{fonts_base}/{}", js_sys::encode_uri_component(f))).collect();
            sub_header.set_value(header.clone());
            sub_events.update_value(|e| e.extend(snap.events.iter().cloned()));
            sub_cursor.set_value(snap.cursor);
            let content = subs_content(&header, &sub_events.get_value());
            match renderer.get_value() {
                Some(r) => {
                    let known = sub_fonts.get_value();
                    for f in font_urls.iter().filter(|f| !known.contains(f)) {
                        subs_add_font(&r, f);
                    }
                    if !snap.events.is_empty() {
                        subs_set_track(&r, &content);
                    }
                }
                None if !sub_creating.get_value() => {
                    let Some(v) = video.get_untracked() else { return };
                    sub_creating.set_value(true);
                    match subs_create(&v, &content, font_urls.clone(), offset.get_untracked()).await {
                        Ok(r) => {
                            if track.get_untracked() == tr {
                                renderer.set_value(Some(r));
                            } else {
                                subs_destroy(&r);
                            }
                        }
                        Err(e) => leptos::logging::warn!("subtitle renderer failed: {e:?}"),
                    }
                    sub_creating.set_value(false);
                }
                None => {}
            }
            sub_fonts.set_value(font_urls);
        });
    };
    poll_subs();
    let subs_timer = set_interval_with_handle(poll_subs.clone(), Duration::from_millis(1500)).ok();
    Effect::new(move |_| {
        track.track();
        poll_subs();
    });

    // Save the resume position every 5 s.
    let save = {
        let s = session.clone();
        move || {
            let (Some(media), Some(ep)) = (s.media_id, s.episode) else { return };
            let pos = offset.get_untracked() + current.get_untracked();
            if pos < 1.0 {
                return;
            }
            leptos::task::spawn_local(async move {
                let _ = ipc::save_position(media, ep, pos, duration).await;
            });
        }
    };
    let save_timer = set_interval_with_handle(save, Duration::from_secs(5)).ok();

    // Torrent download progress for the seek bar.
    let torrent_timer = session.torrent_id.and_then(|tid| {
        let poll = move || {
            leptos::task::spawn_local(async move {
                if let Ok(list) = ipc::list_torrents().await
                    && let Some(t) = list.into_iter().find(|t| t.id == tid)
                {
                    let f = t.files.iter().filter(|f| f.is_video).max_by_key(|f| f.progress);
                    downloaded.set(f.map(|f| if f.size > 0 { f.progress as f64 / f.size as f64 } else { 0.0 }));
                }
            });
        };
        poll();
        set_interval_with_handle(poll, Duration::from_secs(2)).ok()
    });

    // Skip intro/outro timestamps.
    if let (Some(media), Some(ep)) = (session.media_id, session.episode)
        && duration > 0.0
    {
        leptos::task::spawn_local(async move {
            if let Ok(d) = ipc::media_details(media).await
                && let Some(mal) = d.id_mal
                && let Ok(s) = ipc::skip_times(mal, ep, duration).await
            {
                skip.set(Some(s));
            }
        });
    }
    let in_range = move |r: Option<(f64, f64)>| r.filter(|(a, b)| { let p = position(); p >= *a && p < *b - 1.0 });
    let auto_skip = move || settings.get_untracked().is_some_and(|s| s.auto_skip_intro);
    let skipped_op = StoredValue::new(false);
    {
        Effect::new(move |_| {
            if let Some((_, end)) = in_range(skip.get().and_then(|s| s.op))
                && auto_skip()
                && !skipped_op.get_value()
            {
                skipped_op.set_value(true);
                seek_to.run(end);
            }
        });
    }

    // ---- keyboard ---------------------------------------------------------------
    let key_handle = {
        window_event_listener(leptos::ev::keydown, move |e| {
            if e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            let handled = match e.key().as_str() {
                " " | "k" => { toggle_play(); true }
                "ArrowLeft" => { seek_to.run(position() - 5.0); true }
                "ArrowRight" => { seek_to.run(position() + 5.0); true }
                "ArrowUp" => { set_volume(volume.get_untracked() + 0.1); true }
                "ArrowDown" => { set_volume(volume.get_untracked() - 0.1); true }
                "f" | "F" => { toggle_fullscreen(); true }
                "s" | "S" => { cycle_subs(); true }
                "n" | "N" => { next_episode.run(()); true }
                "m" | "M" => {
                    if let Some(v) = video.get_untracked() {
                        let m = !v.muted();
                        v.set_muted(m);
                        muted.set(m);
                    }
                    true
                }
                "Escape" if fullscreen.get_untracked() => { toggle_fullscreen(); true }
                _ => false,
            };
            if handled {
                e.prevent_default();
                show_controls();
            }
        })
    };

    on_cleanup({
        let id = session_id.clone();
        move || {
            key_handle.remove();
            for h in [subs_timer, save_timer, torrent_timer].into_iter().flatten() {
                h.clear();
            }
            save();
            reset_subs();
            leptos::task::spawn_local(async move {
                let _ = ipc::close_session(&id).await;
            });
        }
    });

    // ---- view -------------------------------------------------------------------
    let title = session.title.clone();
    let transcoding = !session.probe.copy_video;
    let encoder = session.encoder.clone();
    let audio_count = session.probe.audio.len();
    let audio_items = StoredValue::new(
        session
            .probe
            .audio
            .iter()
            .map(|a| (a.index, [a.title.clone(), a.language.clone(), Some(a.codec.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ")))
            .collect::<Vec<_>>(),
    );
        let has_next = session.media_id.is_some() && session.episode.is_some();
    let on_ended = {
        move |_| {
            playing.set(false);
            if settings.get_untracked().is_some_and(|s| s.autoplay_next) && has_next {
                next_episode.run(());
            }
        }
    };

    view! {
        <div
            class=move || if controls.get() { "relative h-full w-full select-none" } else { "relative h-full w-full cursor-none select-none" }
            on:mousemove=move |_| show_controls()
        >
            <video
                node_ref=video
                class="h-full w-full bg-black object-contain"
                autoplay
                on:click=move |_| { toggle_play(); menu.set(None); }
                on:dblclick=move |_| toggle_fullscreen()
                on:timeupdate=move |_| if let Some(v) = video.get_untracked() { current.set(v.current_time()) }
                on:playing=move |_| { buffering.set(false); playing.set(true); show_controls(); }
                on:play=move |_| playing.set(true)
                on:pause=move |_| { playing.set(false); controls.set(true); }
                on:waiting=move |_| buffering.set(true)
                on:canplay=move |_| buffering.set(false)
                on:ended=on_ended
                on:error=move |_| { buffering.set(false); toast.error("Playback failed. The stream may not be ready yet; try seeking or reopening."); }
            ></video>

            <Show when=move || buffering.get()>
                <div class="pointer-events-none absolute inset-0 grid place-items-center">
                    <div class="flex flex-col items-center gap-3">
                        <Spinner class="h-10 w-10"/>
                        <span class="text-sm text-white/70">{t("player.loading")}</span>
                        {transcoding.then(|| view! { <span class="text-xs text-white/50">{format!("{} ({})", t("player.transcoding"), encoder)}</span> })}
                    </div>
                </div>
            </Show>

            <div class=move || if controls.get() { "absolute inset-x-0 top-0 flex items-center gap-4 bg-gradient-to-b from-black/70 to-transparent px-6 pt-5 pb-10 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 top-0 flex items-center gap-4 px-6 pt-5 pb-10 opacity-0 transition-opacity duration-150" }>
                <button class="grid h-10 w-10 place-items-center rounded-full bg-white/10 text-white backdrop-blur-md hover:bg-white/20" on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
                    <Icon name="back" class="h-5 w-5"/>
                </button>
                <p class="truncate text-[15px] font-medium text-white">{title}</p>
            </div>

            {move || {
                let s = skip.get().unwrap_or(SkipTimes { op: None, ed: None });
                let op = in_range(s.op);
                let ed = in_range(s.ed);
                let target = op.map(|r| (r.1, t("player.skip_intro"))).or(ed.map(|r| (r.1, t("player.skip_outro"))));
                target.map(|(end, label)| view! {
                    <button class="absolute right-8 bottom-32 rounded-pill bg-white/90 px-5 py-2.5 text-sm font-semibold text-black shadow-xl hover:bg-white" on:click=move |_| seek_to.run(end)>
                        {label}
                    </button>
                })
            }}

            <div class=move || if controls.get() { "absolute inset-x-0 bottom-0 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 bottom-0 opacity-0 transition-opacity duration-150" }>
                <div class="mx-4 mb-4 rounded-2xl bg-black/45 px-5 pt-3 pb-4 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                    <div class="relative h-4">
                        <div class="absolute top-1/2 h-1 w-full -translate-y-1/2 rounded-full bg-white/15"></div>
                        <div class="absolute top-1/2 h-1 -translate-y-1/2 rounded-full bg-white/25" style=move || format!("width:{}%", downloaded.get().unwrap_or(0.0) * 100.0)></div>
                        <div class="absolute top-1/2 h-1 -translate-y-1/2 rounded-full bg-accent" style=move || {
                            let p = scrub.get().unwrap_or_else(position);
                            format!("width:{}%", if duration > 0.0 { (p / duration * 100.0).clamp(0.0, 100.0) } else { 0.0 })
                        }></div>
                        <input
                            type="range"
                            class="seek absolute inset-0 w-full cursor-pointer"
                            min="0"
                            max=duration.max(1.0).to_string()
                            step="0.1"
                            prop:value=move || scrub.get().unwrap_or_else(position).to_string()
                            on:input=move |e| scrub.set(event_target_value(&e).parse().ok())
                            on:change={
                                move |e| {
                                    scrub.set(None);
                                    if let Ok(v) = event_target_value(&e).parse::<f64>() { seek_to.run(v) }
                                }
                            }
                        />
                    </div>
                    <div class="mt-2 flex items-center gap-2 text-white">
                        <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" on:click=move |_| toggle_play()>
                            {move || if playing.get() { view! { <Icon name="pause" class="h-5 w-5"/> } } else { view! { <Icon name="play" class="h-5 w-5"/> } }}
                        </button>
                        <Show when=move || has_next>
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10 disabled:opacity-50" title=t("player.next") disabled=move || next_loading.get() on:click=move |_| next_episode.run(())>
                                {move || if next_loading.get() { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name="next" class="h-5 w-5"/> }.into_any() }}
                            </button>
                        </Show>
                        <div class="group/vol flex items-center">
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" on:click=move |_| {
                                if let Some(v) = video.get_untracked() { let m = !v.muted(); v.set_muted(m); muted.set(m); }
                            }>
                                {move || if muted.get() || volume.get() == 0.0 { view! { <Icon name="mute" class="h-5 w-5"/> } } else { view! { <Icon name="volume" class="h-5 w-5"/> } }}
                            </button>
                            <div class="w-0 overflow-hidden transition-[width] duration-150 group-hover/vol:w-28">
                                <input type="range" min="0" max="1" step="0.02" class="mx-2 w-24 accent-white"
                                    prop:value=move || volume.get().to_string()
                                    on:input=move |e| set_volume(event_target_value(&e).parse().unwrap_or(1.0))/>
                            </div>
                        </div>
                        <span class="ml-2 text-sm tabular-nums text-white/80">
                            {move || format!("{} / {}", fmt_time(scrub.get().unwrap_or_else(position)), fmt_time(duration))}
                        </span>
                        <div class="flex-1"></div>

                        <div class="relative">
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=t("player.subtitles") on:click=move |_| menu.update(|m| *m = if *m == Some("subs") { None } else { Some("subs") })>
                                <Icon name="captions" class="h-5 w-5"/>
                            </button>
                            <Show when=move || menu.get() == Some("subs")>
                                <div class="absolute right-0 bottom-12 w-72 rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                                    <MenuItem label=t("player.off").to_string() active=Signal::derive(move || track.get().is_none()) on_click=Callback::new(move |_| choose_track(None))/>
                                    {move || tracks.get().into_iter().map(|tr| {
                                        let id = tr.id;
                                        let label = [tr.title.clone(), tr.language.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                        let label = if label.is_empty() { format!("Track {id}") } else { label };
                                        view! { <MenuItem label=label active=Signal::derive(move || track.get() == Some(id)) on_click=Callback::new(move |_| choose_track(Some(id)))/> }
                                    }).collect_view()}
                                    <div class="my-1 h-px bg-white/10"></div>
                                    <MenuItem label=t("player.load_file").to_string() active=Signal::derive(|| false) on_click=Callback::new({
                                        let id = session_id.clone();
                                        move |_| {
                                            let id = id.clone();
                                            menu.set(None);
                                            leptos::task::spawn_local(async move {
                                                match ipc::load_subtitle_file(&id).await {
                                                    Ok(Some(tr)) => choose_track(Some(tr.id)),
                                                    Ok(None) => {}
                                                    Err(e) => toast.error(e),
                                                }
                                            });
                                        }
                                    })/>
                                </div>
                            </Show>
                        </div>

                        <Show when=move || { audio_count > 1 }>
                            <div class="relative">
                                <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=t("player.audio") on:click=move |_| menu.update(|m| *m = if *m == Some("audio") { None } else { Some("audio") })>
                                    <Icon name="audio" class="h-5 w-5"/>
                                </button>
                                <Show when=move || menu.get() == Some("audio")>
                                    <div class="absolute right-0 bottom-12 w-64 rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                                        {audio_items.get_value().into_iter().map(|(i, label)| {
                                                                                        view! { <MenuItem label=label active=Signal::derive(move || audio.get() == i) on_click=Callback::new(move |_| {
                                                menu.set(None);
                                                if audio.get_untracked() != i {
                                                    audio.set(i);
                                                    start_at.run(position());
                                                }
                                            })/> }
                                        }).collect_view()}
                                    </div>
                                </Show>
                            </div>
                        </Show>

                        <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" on:click=move |_| toggle_fullscreen()>
                            {move || if fullscreen.get() { view! { <Icon name="minimize" class="h-5 w-5"/> } } else { view! { <Icon name="fullscreen" class="h-5 w-5"/> } }}
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn MenuItem(label: String, active: Signal<bool>, on_click: Callback<()>) -> impl IntoView {
    view! {
        <button
            class=move || if active.get() { "flex w-full items-center justify-between gap-3 rounded-lg bg-white/10 px-3 py-2 text-left text-sm text-white" } else { "flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-sm text-white/80 hover:bg-white/5" }
            on:click=move |_| on_click.run(())
        >
            <span class="truncate">{label}</span>
            <Show when=move || active.get()><Icon name="check" class="h-4 w-4 shrink-0"/></Show>
        </button>
    }
}
