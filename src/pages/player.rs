use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use wasm_bindgen::prelude::*;
use yomimi_core::{PlaybackSession, ShortcutGroup, SkipTimes, SubtitleSnapshot, SubtitleTrack};

use crate::app::{AppSettings, ExternalEnded, Immersive, PartyCtx, Playback, client_id};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_PRIMARY, Spinner};
use crate::i18n::{t, tf};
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
    #[wasm_bindgen(js_name = pipSupported)]
    fn pip_supported() -> bool;
    #[wasm_bindgen(js_name = pipToggle, catch)]
    async fn pip_toggle(video: &web_sys::HtmlVideoElement) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = videoFrame)]
    fn video_frame(video: &web_sys::HtmlVideoElement) -> Option<String>;
    #[wasm_bindgen(js_name = downloadDataUrl)]
    fn download_data_url(url: &str, name: &str);
    #[wasm_bindgen(js_name = gamepadButtons)]
    fn gamepad_buttons() -> u32;
}

const SPEEDS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

fn fmt_speed(s: f64) -> String {
    format!("{}×", (s * 100.0).round() / 100.0)
}

/// When the sleep timer pauses playback.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sleep {
    EndOfEpisode,
    /// At a `Date.now()` time, set for a number of minutes.
    At { deadline: f64, minutes: u32 },
}

const SLEEP_MINUTES: &[u32] = &[15, 30, 45, 60, 90];

/// How the sleep timer stopped playback.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slept {
    Paused,
    Ended,
}

/// Kept by [`Player`], so the timer carries on into the next episode.
#[derive(Clone, Copy)]
struct SleepTimer(RwSignal<Option<Sleep>>);

fn sleep_choices() -> Vec<Option<Sleep>> {
    let mut v = vec![None, Some(Sleep::EndOfEpisode)];
    v.extend(SLEEP_MINUTES.iter().map(|m| Some(Sleep::At { deadline: 0.0, minutes: *m })));
    v
}

fn same_choice(a: Option<Sleep>, b: Option<Sleep>) -> bool {
    match (a, b) {
        (Some(Sleep::At { minutes: x, .. }), Some(Sleep::At { minutes: y, .. })) => x == y,
        (a, b) => a == b,
    }
}

fn sleep_label(s: Option<Sleep>) -> String {
    match s {
        None => t("player.sleep_off").to_string(),
        Some(Sleep::EndOfEpisode) => t("player.sleep_end").to_string(),
        Some(Sleep::At { minutes, .. }) => tf("player.sleep_minutes", &[&minutes.to_string()]),
    }
}

fn fmt_delay(d: f64) -> String {
    if d.abs() < 0.05 { "0.0s".into() } else { format!("{d:+.1}s") }
}

#[component]
pub fn Player() -> impl IntoView {
    let playback = expect_context::<Playback>().0;
    let immersive = expect_context::<Immersive>().0;
    let navigate = use_navigate();
    immersive.set(true);
    provide_context(SleepTimer(RwSignal::new(None)));
    on_cleanup(move || {
        immersive.set(false);
        leptos::task::spawn_local(async {
            let _ = ipc::set_fullscreen(false).await;
        });
    });

    view! {
        <div class="fixed inset-0 z-50 bg-black">
            {move || match playback.get() {
                Some(s) if s.external.is_some() => view! { <ExternalView session=s/> }.into_any(),
                Some(s) => view! { <PlayerView session=s/> }.into_any(),
                None => {
                    let navigate = navigate.clone();
                    view! {
                        <div class="grid h-full place-items-center text-center">
                            <div>
                                <p class="text-muted">{t("player.nothing_playing")}</p>
                                <button class="mt-4 text-sm text-accent-fg hover:underline" on:click=move |_| navigate("/", Default::default())>{t("player.go_home")}</button>
                            </div>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn ExternalView(session: PlaybackSession) -> impl IntoView {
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

#[component]
fn PlayerView(session: PlaybackSession) -> impl IntoView {
    let toast = toasts();
    let app_settings = expect_context::<AppSettings>();
    let settings = app_settings.0;
    let playback = expect_context::<Playback>().0;
    let sleep = expect_context::<SleepTimer>().0;
    let slept = RwSignal::new(None::<Slept>);
    let now = RwSignal::new(js_sys::Date::now());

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
    crate::util::track_fullscreen(fullscreen);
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
    let seek_gen = StoredValue::new(0u32);
    let party = expect_context::<PartyCtx>().0;
    let guest = session.party;
    let hosting = {
        let id = session.id.clone();
        Memo::new(move |_| party.with(|p| p.as_ref().is_some_and(|p| p.host == client_id() && p.session.id == id)))
    };

    // Subtitle renderer state (JS objects stay on this thread).
    let renderer = StoredValue::new_local(None::<JsValue>);
    let sub_header = StoredValue::new(String::new());
    let sub_events = StoredValue::new(Vec::<String>::new());
    let sub_cursor = StoredValue::new(0usize);
    let sub_fonts = StoredValue::new(Vec::<String>::new());
    let sub_creating = StoredValue::new(false);
    let sub_delay = RwSignal::new(0.0f64);
    let speed = RwSignal::new(1.0f64);
    let osd = RwSignal::new(None::<String>);
    let osd_timer = StoredValue::new(0u32);
    let flash = move |msg: String| {
        osd.set(Some(msg));
        let n = osd_timer.get_value() + 1;
        osd_timer.set_value(n);
        set_timeout(
            move || {
                if osd_timer.try_get_value() == Some(n) {
                    osd.set(None);
                }
            },
            Duration::from_millis(1200),
        );
    };

    let position = move || offset.get() + current.get();
    let session_id = session.id.clone();
    let jimaku_target = session.media_id.zip(session.episode).filter(|_| session.playlist.is_none());
    let jimaku_session = StoredValue::new(session.id.clone());
    let jimaku_on = RwSignal::new(false);
    let jimaku = RwSignal::new(None::<Result<Vec<yomimi_core::JimakuFile>, String>>);
    if jimaku_target.is_some() {
        leptos::task::spawn_local(async move {
            if let Ok(on) = ipc::jimaku_has_key().await {
                jimaku_on.try_set(on);
            }
        });
    }

    // ---- playback control -------------------------------------------------------
    let start_at = {
        let base = base.clone();
        let id = session.id.clone();
        let play_url = session.play_url.clone();
        Callback::new(move |t: f64| {
            let (base, id, play_url) = (base.clone(), id.clone(), play_url.clone());
            buffering.set(true);
            let n = seek_gen.get_value() + 1;
            seek_gen.set_value(n);
            leptos::task::spawn_local(async move {
                let start = ipc::fetch_json::<serde_json::Value>(&format!("{base}/seek/{id}?t={t:.3}"))
                    .await
                    .ok()
                    .and_then(|v| v["start"].as_f64())
                    .unwrap_or(t);
                if seek_gen.try_get_value() != Some(n) {
                    return;
                }
                offset.set(start);
                current.set(0.0);
                if let Some(r) = renderer.get_value() {
                    subs_set_offset(&r, start - sub_delay.get_untracked());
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

    let set_speed = move |s: f64| {
        let s = s.clamp(0.25, 3.0);
        speed.set(s);
        if let Some(v) = video.get_untracked() {
            v.set_default_playback_rate(s);
            v.set_playback_rate(s);
        }
        flash(tf("player.speed_n", &[&fmt_speed(s)]));
    };
    let step_speed = move |up: bool| {
        let cur = speed.get_untracked();
        let next = if up {
            SPEEDS.iter().copied().find(|s| *s > cur + 0.01)
        } else {
            SPEEDS.iter().rev().copied().find(|s| *s < cur - 0.01)
        };
        if let Some(s) = next {
            set_speed(s);
        }
    };
    let set_delay = move |d: f64| {
        let d = (d * 10.0).round() / 10.0;
        sub_delay.set(d);
        if let Some(r) = renderer.get_value() {
            subs_set_offset(&r, offset.get_untracked() - d);
        }
        flash(tf("player.sub_delay_n", &[&fmt_delay(d)]));
    };
    let set_sleep = move |choice: Option<Sleep>| {
        let choice = match choice {
            Some(Sleep::At { minutes, .. }) => Some(Sleep::At { deadline: js_sys::Date::now() + f64::from(minutes) * 60_000.0, minutes }),
            c => c,
        };
        sleep.set(choice);
        now.set(js_sys::Date::now());
        flash(match choice {
            None => t("player.sleep_off").to_string(),
            c => tf("player.sleep_set", &[&sleep_label(c)]),
        });
    };
    let cycle_sleep = move || {
        let choices = sleep_choices();
        let cur = sleep.get_untracked();
        let i = choices.iter().position(|c| same_choice(*c, cur)).unwrap_or(0);
        set_sleep(choices[(i + 1) % choices.len()]);
    };
    let pause_for_sleep = move |how: Slept| {
        sleep.set(None);
        slept.set(Some(how));
        if let Some(v) = video.get_untracked() {
            let _ = v.pause();
        }
    };
    let pip = pip_supported();
    let toggle_pip = move || {
        if let Some(v) = video.get_untracked() {
            leptos::task::spawn_local(async move {
                if let Err(e) = pip_toggle(&v).await {
                    leptos::logging::warn!("picture-in-picture failed: {e:?}");
                }
            });
        }
    };
    let shot_title = StoredValue::new(session.title.clone());
    let screenshot = move || {
        let Some(v) = video.get_untracked() else { return };
        let Some(data) = video_frame(&v) else { return };
        let name = format!("{} {}", shot_title.get_value(), fmt_time(offset.get_untracked() + current.get_untracked()).replace(':', "-"));
        if !ipc::is_tauri() {
            download_data_url(&data, &format!("{name}.png"));
            return;
        }
        leptos::task::spawn_local(async move {
            match ipc::save_screenshot(&name, &data).await {
                Ok(path) => toast.info(tf("player.screenshot_saved", &[&path])),
                Err(e) => toast.error(e),
            }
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

    let total_eps = RwSignal::new(None::<i64>);
    let fillers = StoredValue::new(None::<yomimi_core::FillerInfo>);
    let skipped_filler = t("player.skipped_filler");
    if let Some(media) = session.media_id.filter(|_| session.playlist.is_none()) {
        leptos::task::spawn_local(async move {
            if let Ok(d) = ipc::media_details(media).await {
                total_eps.set(d.summary.episodes.filter(|n| *n > 0));
            }
        });
    }

    let last_in_playlist = t("player.last_in_playlist");
    let last_episode = t("player.last_episode");
    let no_streams = t("details.no_streams");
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
                    next_loading.set(false);
                    match res {
                        Ok(Some(new)) => playback.set(Some(new)),
                        Ok(None) => toast.info(last_in_playlist),
                        Err(e) => toast.error(e),
                    }
                });
                return;
            }
            let (Some(media), Some(ep)) = (s.media_id, s.episode) else { return };
            if total_eps.get_untracked().is_some_and(|t| ep >= t as f64) {
                toast.info(last_episode);
                return;
            }
            next_loading.set(true);
            let prefs = settings
                .get_untracked()
                .map(|s| yomimi_core::ReleasePrefs::new(&s.preferred_resolution, &s.torrent_search))
                .unwrap_or_default();
            let prefer_local = settings.get_untracked().is_none_or(|s| s.local.prefer_local);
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
                let local = if prefer_local { ipc::play_local_episode(media, next).await.ok() } else { None };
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
                if hide_timer.try_get_value() == Some(n) && playing.get_untracked() && menu.get_untracked().is_none() {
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
            let cursor = sub_cursor.get_value();
            let url = match tr {
                Some(id) => format!("{subs_url}?track={id}&cursor={cursor}"),
                None => format!("{subs_url}?cursor=0"),
            };
            let Ok(snap) = ipc::fetch_json::<SubtitleSnapshot>(&url).await else { return };
            if track.try_get_untracked() != Some(tr) || (tr.is_some() && sub_cursor.get_value() != cursor) {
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
                    match subs_create(&v, &content, font_urls.clone(), offset.get_untracked() - sub_delay.get_untracked()).await {
                        Ok(r) => {
                            if track.try_get_untracked() == Some(tr) {
                                subs_set_offset(&r, offset.get_untracked() - sub_delay.get_untracked());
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
    let sync_party = move || {
        if !hosting.get_untracked() {
            return;
        }
        let pos = offset.get_untracked() + current.get_untracked();
        let is_playing = playing.get_untracked();
        leptos::task::spawn_local(async move {
            let _ = ipc::party_sync(&client_id(), is_playing, pos).await;
        });
    };
    let save = {
        let s = session.clone();
        move || {
            sync_party();
            if guest {
                return;
            }
            let (Some(media), Some(ep)) = (s.media_id, s.episode) else { return };
            let pos = offset.get_untracked() + current.get_untracked();
            let paused = !playing.get_untracked();
            leptos::task::spawn_local(async move {
                let _ = ipc::presence_watching(media, ep, pos, duration, paused).await;
            });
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
            {
                if let Ok(s) = ipc::skip_times(mal, ep, duration).await {
                    skip.set(Some(s));
                }
                if settings.get_untracked().is_some_and(|s| s.skip_filler)
                    && let Ok(f) = ipc::filler_episodes(mal).await
                {
                    fillers.set_value(Some(f));
                }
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
            if let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                && (matches!(t.tag_name().as_str(), "SELECT" | "TEXTAREA")
                    || (t.tag_name() == "INPUT" && !matches!(t.get_attribute("type").as_deref(), Some("range" | "checkbox"))))
            {
                return;
            }
            if e.key() == "Escape" {
                if fullscreen.get_untracked() {
                    e.prevent_default();
                    toggle_fullscreen();
                }
                return;
            }
            let handled = match app_settings.shortcut(ShortcutGroup::Player, &e.key()) {
                Some("play_pause") => { toggle_play(); true }
                Some("back") => { seek_to.run(position() - 5.0); true }
                Some("forward") => { seek_to.run(position() + 5.0); true }
                Some("volume_up") => { set_volume(volume.get_untracked() + 0.1); true }
                Some("volume_down") => { set_volume(volume.get_untracked() - 0.1); true }
                Some("fullscreen") => { toggle_fullscreen(); true }
                Some("subtitles") => { cycle_subs(); true }
                Some("next_episode") => { next_episode.run(()); true }
                Some("mute") => {
                    if let Some(v) = video.get_untracked() {
                        let m = !v.muted();
                        v.set_muted(m);
                        muted.set(m);
                    }
                    true
                }
                Some("slower") => { step_speed(false); true }
                Some("faster") => { step_speed(true); true }
                Some("sub_earlier") => { set_delay(sub_delay.get_untracked() - 0.1); true }
                Some("sub_later") => { set_delay(sub_delay.get_untracked() + 0.1); true }
                Some("screenshot") => { screenshot(); true }
                Some("pip") if pip => { toggle_pip(); true }
                Some("sleep_timer") => { cycle_sleep(); true }
                _ => false,
            };
            if handled {
                e.prevent_default();
                show_controls();
            }
        })
    };

    let sleep_clock = set_interval_with_handle(
        move || {
            let n = js_sys::Date::now();
            now.set(n);
            if let Some(Sleep::At { deadline, .. }) = sleep.get_untracked()
                && n >= deadline
            {
                pause_for_sleep(Slept::Paused);
            }
        },
        Duration::from_secs(1),
    )
    .ok();

    let pad_prev = StoredValue::new(0u32);
    let pad_timer = set_interval_with_handle(
        move || {
            let now = gamepad_buttons();
            let pressed = now & !pad_prev.get_value();
            pad_prev.set_value(now);
            if pressed == 0 {
                return;
            }
            let hit = |b: u32| pressed & (1 << b) != 0;
            if hit(0) || hit(9) {
                toggle_play();
            }
            if hit(1) {
                if fullscreen.get_untracked() {
                    toggle_fullscreen();
                } else {
                    let _ = window().history().map(|h| h.back());
                }
            }
            if hit(2) {
                cycle_subs();
            }
            if hit(3) {
                toggle_fullscreen();
            }
            if hit(4) {
                seek_to.run(position() - 30.0);
            }
            if hit(5) {
                seek_to.run(position() + 30.0);
            }
            if hit(7) {
                next_episode.run(());
            }
            if hit(12) {
                set_volume(volume.get_untracked() + 0.1);
            }
            if hit(13) {
                set_volume(volume.get_untracked() - 0.1);
            }
            if hit(14) {
                seek_to.run(position() - 5.0);
            }
            if hit(15) {
                seek_to.run(position() + 5.0);
            }
            show_controls();
        },
        Duration::from_millis(50),
    )
    .ok();

    on_cleanup({
        let id = session_id.clone();
        move || {
            key_handle.remove();
            for h in [subs_timer, save_timer, torrent_timer, pad_timer, sleep_clock].into_iter().flatten() {
                h.clear();
            }
            save();
            reset_subs();
            let was_hosting = hosting.get_untracked();
            leptos::task::spawn_local(async move {
                if was_hosting {
                    let _ = ipc::party_stop(&client_id()).await;
                }
                if !guest {
                    let _ = ipc::close_session(&id).await;
                    let _ = ipc::presence_clear().await;
                }
            });
        }
    });

    if guest {
        let my_id = session.id.clone();
        let navigate = use_navigate();
        let seen = StoredValue::new(false);
        Effect::new(move |_| {
            let p = party.get();
            match p {
                None if seen.get_value() => {
                    toast.info(t("player.party_host_ended"));
                    navigate("/", Default::default());
                }
                None => {}
                Some(p) if p.session.id != my_id => {
                    playback.set(Some(PlaybackSession { party: true, ..p.session }));
                }
                Some(p) => {
                    seen.set_value(true);
                    let now = offset.get_untracked() + current.get_untracked();
                    if (now - p.position).abs() > 3.0 {
                        seek_to.run(p.position);
                    }
                    if let Some(v) = video.get_untracked() {
                        if p.playing && v.paused() {
                            let _ = v.play();
                        } else if !p.playing && !v.paused() {
                            let _ = v.pause();
                        }
                    }
                }
            }
        });
    }
    let (party_ended, party_started) = (t("player.party_ended"), t("player.party_started"));
    let toggle_party = {
        let s = session.clone();
        move |_| {
            let s = s.clone();
            let pos = offset.get_untracked() + current.get_untracked();
            let stop = hosting.get_untracked();
            leptos::task::spawn_local(async move {
                let res = if stop {
                    ipc::party_stop(&client_id()).await.map(|_| party_ended)
                } else {
                    ipc::party_start(&client_id(), &s, pos).await.map(|_| party_started)
                };
                match res {
                    Ok(msg) => toast.info(msg),
                    Err(e) => toast.error(e),
                }
            });
        }
    };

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
    let playlist_next = session.playlist.as_ref().map(|p| p.index + 1 < p.total);
    let episode_now = session.episode.filter(|_| session.media_id.is_some());
    let has_next = Memo::new(move |_| {
        playlist_next.unwrap_or_else(|| episode_now.is_some_and(|ep| total_eps.get().is_none_or(|t| ep < t as f64)))
    });
    let in_playlist = session.playlist.is_some();
    let on_ended = {
        move |_| {
            playing.set(false);
            if sleep.get_untracked() == Some(Sleep::EndOfEpisode) {
                pause_for_sleep(Slept::Ended);
                return;
            }
            if (in_playlist || settings.get_untracked().is_some_and(|s| s.autoplay_next)) && has_next.get_untracked() {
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
                crossorigin="anonymous"
                autoplay
                on:click=move |_| { toggle_play(); menu.set(None); }
                on:dblclick=move |_| toggle_fullscreen()
                on:timeupdate=move |_| if let Some(v) = video.get_untracked() { current.set(v.current_time()) }
                on:playing=move |_| { buffering.set(false); playing.set(true); show_controls(); }
                on:play=move |_| { playing.set(true); slept.set(None); sync_party(); }
                on:pause=move |_| { playing.set(false); controls.set(true); sync_party(); }
                on:seeked=move |_| sync_party()
                on:waiting=move |_| buffering.set(true)
                on:canplay=move |_| buffering.set(false)
                on:ended=on_ended
                on:error=move |_| { buffering.set(false); toast.error(t("player.playback_failed")); }
            ></video>

            {move || osd.get().map(|msg| view! {
                <div class="pointer-events-none absolute top-20 left-1/2 -translate-x-1/2 rounded-pill bg-black/70 px-4 py-2 text-sm font-medium text-white shadow-xl backdrop-blur-md">{msg}</div>
            })}

            <Show when=move || buffering.get()>
                <div class="pointer-events-none absolute inset-0 grid place-items-center">
                    <div class="flex flex-col items-center gap-3">
                        <Spinner class="h-10 w-10"/>
                        <span class="text-sm text-white/70">{t("player.loading")}</span>
                        {transcoding.then(|| view! { <span class="text-xs text-white/50">{format!("{} ({})", t("player.transcoding"), encoder)}</span> })}
                    </div>
                </div>
            </Show>

            {move || slept.get().map(|how| view! {
                <div class="absolute inset-0 z-10 grid place-items-center bg-black/60 backdrop-blur-sm">
                    <div class="flex flex-col items-center gap-4 text-center text-white">
                        <Icon name="moon" class="h-10 w-10 text-white/70"/>
                        <p class="text-lg font-semibold">{t("player.sleep_paused")}</p>
                        <button class=BTN_PRIMARY on:click=move |_| {
                            slept.set(None);
                            match how {
                                Slept::Ended if has_next.get_untracked() => next_episode.run(()),
                                Slept::Ended => {}
                                Slept::Paused => toggle_play(),
                            }
                        }>{t("player.keep_watching")}</button>
                    </div>
                </div>
            })}

            <div class=move || if controls.get() { "absolute inset-x-0 top-0 flex items-center gap-4 bg-gradient-to-b from-black/70 to-transparent px-6 pt-5 pb-10 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 top-0 flex items-center gap-4 px-6 pt-5 pb-10 opacity-0 transition-opacity duration-150" }>
                <button class="grid h-10 w-10 place-items-center rounded-full bg-white/10 text-white backdrop-blur-md hover:bg-white/20" title=t("novel.back") aria-label=t("novel.back") on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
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
                        <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.play_pause"), ShortcutGroup::Player, "play_pause") aria-label=t("player.play_pause") on:click=move |_| toggle_play()>
                            {move || if playing.get() { view! { <Icon name="pause" class="h-5 w-5"/> } } else { view! { <Icon name="play" class="h-5 w-5"/> } }}
                        </button>
                        <Show when=move || has_next.get() && !guest>
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10 disabled:opacity-50" title=t("player.next") disabled=move || next_loading.get() on:click=move |_| next_episode.run(())>
                                {move || if next_loading.get() { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name="next" class="h-5 w-5"/> }.into_any() }}
                            </button>
                        </Show>
                        <div class="group/vol flex items-center">
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.mute"), ShortcutGroup::Player, "mute") aria-label=t("player.mute") on:click=move |_| {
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
                        {guest.then(|| view! { <span class="rounded-pill bg-white/10 px-3 py-1 text-xs text-white/80">{t("player.watch_party")}</span> })}
                        <Show when=move || !guest>
                            <button
                                class=move || if hosting.get() { "grid h-10 w-10 place-items-center rounded-full bg-white/15 text-accent-fg hover:bg-white/20" } else { "grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" }
                                title=move || if hosting.get() { t("player.end_party") } else { t("player.start_party") }
                                on:click=toggle_party.clone()
                            >
                                <Icon name="user" class="h-5 w-5"/>
                            </button>
                        </Show>

                        <div class="relative">
                            <button class="h-10 min-w-10 rounded-full px-2 text-sm font-medium tabular-nums hover:bg-white/10" title=t("player.speed") aria-label=t("player.speed") on:click=move |_| menu.update(|m| *m = if *m == Some("speed") { None } else { Some("speed") })>
                                {move || fmt_speed(speed.get())}
                            </button>
                            <Show when=move || menu.get() == Some("speed")>
                                <div class="absolute right-0 bottom-12 w-40 rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                                    {SPEEDS.iter().copied().map(|s| {
                                        let label = if s == 1.0 { format!("{} ({})", fmt_speed(s), t("player.normal")) } else { fmt_speed(s) };
                                        view! { <MenuItem label=label active=Signal::derive(move || (speed.get() - s).abs() < 0.01) on_click=Callback::new(move |_| { menu.set(None); set_speed(s); })/> }
                                    }).collect_view()}
                                </div>
                            </Show>
                        </div>

                        <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.screenshot"), ShortcutGroup::Player, "screenshot") aria-label=t("player.screenshot") on:click=move |_| screenshot()>
                            <Icon name="camera" class="h-5 w-5"/>
                        </button>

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
                                        let label = if label.is_empty() { tf("player.track_n", &[&id.to_string()]) } else { label };
                                        view! { <MenuItem label=label active=Signal::derive(move || track.get() == Some(id)) on_click=Callback::new(move |_| choose_track(Some(id)))/> }
                                    }).collect_view()}
                                    <div class="my-1 h-px bg-white/10"></div>
                                    <div class="flex items-center gap-1 px-3 py-1.5 text-sm text-white/80">
                                        <span class="flex-1 truncate">{t("player.sub_timing")}</span>
                                        <button class="grid h-7 w-7 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.earlier"), ShortcutGroup::Player, "sub_earlier") aria-label=t("player.earlier") on:click=move |_| set_delay(sub_delay.get_untracked() - 0.1)>
                                            <Icon name="minus" class="h-3.5 w-3.5"/>
                                        </button>
                                        <button class="w-14 rounded-md py-0.5 text-center tabular-nums hover:bg-white/10" title=t("player.reset") on:click=move |_| set_delay(0.0)>{move || fmt_delay(sub_delay.get())}</button>
                                        <button class="grid h-7 w-7 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.later"), ShortcutGroup::Player, "sub_later") aria-label=t("player.later") on:click=move |_| set_delay(sub_delay.get_untracked() + 0.1)>
                                            <Icon name="plus" class="h-3.5 w-3.5"/>
                                        </button>
                                    </div>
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
                                    <Show when=move || jimaku_on.get()>
                                        <MenuItem label=t("player.jimaku_search").to_string() active=Signal::derive(|| false) on_click=Callback::new(move |_| {
                                            let Some((media, ep)) = jimaku_target else { return };
                                            menu.set(Some("jimaku"));
                                            if jimaku.get_untracked().is_some_and(|r| r.is_ok()) {
                                                return;
                                            }
                                            jimaku.set(None);
                                            leptos::task::spawn_local(async move {
                                                let res = ipc::jimaku_search(media, ep).await;
                                                jimaku.try_set(Some(res));
                                            });
                                        })/>
                                    </Show>
                                </div>
                            </Show>
                            <Show when=move || menu.get() == Some("jimaku")>
                                <div class="absolute right-0 bottom-12 flex max-h-96 w-96 flex-col rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                                    <div class="flex items-center gap-2 px-3 py-2">
                                        <button class="grid h-7 w-7 place-items-center rounded-full text-white/70 hover:bg-white/10 hover:text-white" aria-label=t("novel.back") on:click=move |_| menu.set(Some("subs"))>
                                            <Icon name="left" class="h-4 w-4"/>
                                        </button>
                                        <span class="text-sm font-medium">{t("player.jimaku_title")}</span>
                                    </div>
                                    <div class="min-h-0 overflow-y-auto">
                                        {
                                            move || match jimaku.get() {
                                                None => view! { <div class="flex items-center gap-2 px-3 py-3 text-sm text-white/60"><Spinner class="h-4 w-4"/>{t("player.jimaku_searching")}</div> }.into_any(),
                                                Some(Err(e)) => view! { <p class="px-3 py-3 text-sm text-white/70">{e}</p> }.into_any(),
                                                Some(Ok(files)) if files.is_empty() => view! { <p class="px-3 py-3 text-sm text-white/60">{t("player.jimaku_none")}</p> }.into_any(),
                                                Some(Ok(files)) => files.into_iter().map(|f| {
                                                    let id = jimaku_session.get_value();
                                                    let (url, name) = (f.url.clone(), f.name.clone());
                                                    view! {
                                                        <button class="flex w-full flex-col rounded-lg px-3 py-2 text-left hover:bg-white/10" title=f.name.clone() on:click=move |_| {
                                                            let (id, url, name) = (id.clone(), url.clone(), name.clone());
                                                            menu.set(None);
                                                            leptos::task::spawn_local(async move {
                                                                match ipc::jimaku_load(&id, &url, &name).await {
                                                                    Ok(tr) => choose_track(Some(tr.id)),
                                                                    Err(e) => toast.error(e),
                                                                }
                                                            });
                                                        }>
                                                            <span class="truncate text-sm text-white/90">{f.name.clone()}</span>
                                                            <span class="truncate text-xs text-white/45">{format!("{} · {} KB", f.entry, f.size.div_ceil(1024))}</span>
                                                        </button>
                                                    }
                                                }).collect_view().into_any(),
                                            }
                                        }
                                    </div>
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

                        <div class="relative">
                            <button
                                class=move || if sleep.get().is_some() { "flex h-10 min-w-10 items-center justify-center gap-1.5 rounded-full bg-white/10 px-2.5 text-sm font-medium tabular-nums text-accent-fg hover:bg-white/15" } else { "grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" }
                                title=move || app_settings.titled(t("player.sleep_timer"), ShortcutGroup::Player, "sleep_timer")
                                aria-label=t("player.sleep_timer")
                                on:click=move |_| menu.update(|m| *m = if *m == Some("sleep") { None } else { Some("sleep") })
                            >
                                <Icon name="moon" class="h-5 w-5"/>
                                {move || match sleep.get() {
                                    Some(Sleep::At { deadline, .. }) => Some(fmt_time(((deadline - now.get()) / 1000.0).max(0.0))),
                                    Some(Sleep::EndOfEpisode) => Some(t("player.sleep_end_short").to_string()),
                                    None => None,
                                }}
                            </button>
                            <Show when=move || menu.get() == Some("sleep")>
                                <div class="absolute right-0 bottom-12 w-52 rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                                    <p class="px-3 pt-1.5 pb-1 text-xs font-medium text-white/50">{t("player.sleep_timer")}</p>
                                    {sleep_choices().into_iter().map(|c| view! {
                                        <MenuItem
                                            label=sleep_label(c)
                                            active=Signal::derive(move || same_choice(sleep.get(), c))
                                            on_click=Callback::new(move |_| { menu.set(None); set_sleep(c); })
                                        />
                                    }).collect_view()}
                                </div>
                            </Show>
                        </div>

                        {pip.then(|| view! {
                            <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("player.pip"), ShortcutGroup::Player, "pip") aria-label=t("player.pip") on:click=move |_| toggle_pip()>
                                <Icon name="pip" class="h-5 w-5"/>
                            </button>
                        })}
                        <button class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10" title=move || app_settings.titled(t("novel.fullscreen"), ShortcutGroup::Player, "fullscreen") aria-label=t("novel.fullscreen") on:click=move |_| toggle_fullscreen()>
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
