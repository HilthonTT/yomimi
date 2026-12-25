//! Playing on a TV: choosing one, and the remote control shown while it plays.

use super::*;

/// What to play with on the TV. Set for as long as the player should use it.
#[derive(Clone, Debug, PartialEq)]
pub struct CastSetup {
    pub(super) device: CastDevice,
    /// The session the choices below were made in. Other episodes get the same subtitle track.
    pub(super) session: String,
    pub(super) audio: usize,
    pub(super) track: Option<u64>,
    pub(super) delay: f64,
    pub(super) key: Option<TrackKey>,
}

#[derive(Clone, Copy)]
pub struct CastCtx {
    pub(super) status: RwSignal<Option<CastStatus>>,
    pub(super) setup: RwSignal<Option<CastSetup>>,
    /// The remote control is on the screen, and takes care of what comes after the episode.
    viewing: StoredValue<bool>,
}

impl CastCtx {
    pub fn provide() -> Self {
        let ctx = Self {
            status: RwSignal::new(None),
            setup: RwSignal::new(None),
            viewing: StoredValue::new(false),
        };
        provide_context(ctx);
        if !ipc::is_tauri() {
            return ctx;
        }
        let playback = expect_context::<Playback>().0;
        ipc::on_event("cast-changed", move |p| {
            if let Ok(s) = serde_wasm_bindgen::from_value::<CastStatus>(p) {
                ctx.status.set(Some(s));
                ctx.tidy(playback);
            }
        });
        // The window was reloaded, for example by the app lock, while the TV went on.
        leptos::task::spawn_local(async move {
            if let Ok(Some(now)) = ipc::cast_now().await {
                ctx.setup.set(Some(CastSetup {
                    device: now.status.device.clone(),
                    session: now.session.id.clone(),
                    audio: now.request.audio,
                    track: now.request.track,
                    delay: now.request.delay,
                    key: None,
                }));
                playback.set(Some(now.session));
                ctx.status.set(Some(now.status));
                ctx.tidy(playback);
            }
        });
        ctx
    }

    /// Whether something is on a TV.
    pub fn active(self) -> bool {
        self.setup.with_untracked(|s| s.is_some())
            && self
                .status
                .with_untracked(|s| s.as_ref().is_some_and(CastStatus::active))
    }

    /// Lets go of the TV and the episode when playback is over and nobody is looking.
    fn tidy(self, playback: RwSignal<Option<PlaybackSession>>) {
        let over = self.status.get_untracked().filter(|s| !s.active());
        let Some(status) = over
            .filter(|_| !self.viewing.get_value() && self.setup.with_untracked(|s| s.is_some()))
        else {
            return;
        };
        self.setup.set(None);
        if playback.with_untracked(|p| p.as_ref().is_some_and(|p| p.id == status.session)) {
            playback.set(None);
        }
        leptos::task::spawn_local(async move {
            let _ = ipc::cast_stop().await;
            let _ = ipc::close_session(&status.session, status.position).await;
        });
    }
}

/// Shown on the other pages while something is on a TV.
#[component]
pub fn CastPill() -> impl IntoView {
    let ctx = expect_context::<CastCtx>();
    let immersive = expect_context::<Immersive>().0;
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let on = Memo::new(move |_| {
        let status = ctx.status.get().filter(CastStatus::active)?;
        (!immersive.get() && ctx.setup.with(|s| s.is_some())).then_some(status.device.name)
    });
    view! {
        {move || on.get().map(|name| {
            let navigate = navigate.clone();
            let title = playback.with(|p| p.as_ref().map(|p| p.title.clone()));
            view! {
                <button
                    class="animate-fade-in fixed right-6 bottom-6 z-40 flex max-w-sm items-center gap-3 rounded-2xl bg-accent px-4 py-3 text-left text-white shadow-2xl transition hover:bg-accent-hi"
                    on:click=move |_| navigate("/watch", Default::default())
                >
                    <span class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-white/15"><Icon name="cast" class="h-4 w-4"/></span>
                    <span class="min-w-0">
                        <span class="block text-xs opacity-80">{tf("cast.playing_on", &[&name])}</span>
                        <span class="block truncate text-sm font-semibold">{title}</span>
                    </span>
                </button>
            }
        })}
    }
}

#[component]
pub(super) fn CastMenu(
    menu: RwSignal<Option<&'static str>>,
    on_choose: Callback<CastDevice>,
) -> impl IntoView {
    let found = RwSignal::new(None::<Result<Vec<CastDevice>, String>>);
    let search = move || {
        found.set(None);
        leptos::task::spawn_local(async move {
            let res = ipc::cast_devices().await;
            found.try_set(Some(res));
        });
    };
    view! {
        <div class="relative">
            <button
                class="grid h-10 w-10 place-items-center rounded-full hover:bg-white/10"
                title=t("cast.title")
                aria-label=t("cast.title")
                on:click=move |_| {
                    if menu.get_untracked() == Some("cast") {
                        menu.set(None);
                    } else {
                        menu.set(Some("cast"));
                        search();
                    }
                }
            >
                <Icon name="cast" class="h-5 w-5"/>
            </button>
            <Show when=move || menu.get() == Some("cast")>
                <div class="absolute right-0 bottom-12 w-72 rounded-xl bg-[#18191b]/95 p-1.5 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
                    <p class="px-3 pt-1.5 pb-1 text-xs font-medium text-white/50">{t("cast.title")}</p>
                    {move || match found.get() {
                        None => view! { <div class="flex items-center gap-2 px-3 py-3 text-sm text-white/60"><Spinner class="h-4 w-4"/>{t("cast.searching")}</div> }.into_any(),
                        Some(Ok(list)) if !list.is_empty() => list.into_iter().map(|d| view! {
                            <MenuItem label=d.name.clone() active=Signal::derive(|| false) on_click=Callback::new(move |_| { menu.set(None); on_choose.run(d.clone()); })/>
                        }).collect_view().into_any(),
                        res => view! {
                            <p class="px-3 py-2 text-sm text-white/70">{match res { Some(Err(e)) => e, _ => t("cast.none").to_string() }}</p>
                            <MenuItem label=t("cast.search_again").to_string() active=Signal::derive(|| false) on_click=Callback::new(move |_| search())/>
                        }.into_any(),
                    }}
                </div>
            </Show>
        </div>
    }
}

const ROUND: &str =
    "grid h-11 w-11 place-items-center rounded-full hover:bg-white/10 disabled:opacity-40";

#[component]
pub(super) fn CastView(session: PlaybackSession) -> impl IntoView {
    let toast = toasts();
    let ctx = expect_context::<CastCtx>();
    let settings = expect_context::<AppSettings>();
    let playback = expect_context::<Playback>().0;
    let sleep = expect_context::<SleepTimer>().0;
    let next = next_episode(&session);
    let id = StoredValue::new(session.id.clone());
    let duration = session.probe.duration.unwrap_or(0.0);
    let resume = session.resume_at.unwrap_or(0.0);
    let setup = ctx.setup.get_untracked();
    let name = StoredValue::new(
        setup
            .as_ref()
            .map(|s| s.device.name.clone())
            .unwrap_or_default(),
    );

    // What the TV says about this episode. Nothing until it's asked to play it.
    let status = Memo::new(move |_| ctx.status.get().filter(|s| s.session == id.get_value()));
    let error = RwSignal::new(None::<String>);
    let state = Memo::new(move |_| {
        if error.with(|e| e.is_some()) {
            CastState::Ended
        } else {
            status.with(|s| s.as_ref().map_or(CastState::Loading, |s| s.state))
        }
    });
    let position = Memo::new(move |_| status.with(|s| s.as_ref().map_or(resume, |s| s.position)));
    let volume = move || status.with(|s| s.as_ref().map_or(1.0, |s| s.volume));
    let muted = move || status.with(|s| s.as_ref().is_some_and(|s| s.muted));
    let connected = move || state.get() != CastState::Ended;
    let scrub = RwSignal::new(None::<f64>);
    let menu = RwSignal::new(None::<&'static str>);

    let own = setup.as_ref().is_some_and(|s| s.session == id.get_value());
    let audio = RwSignal::new(setup.as_ref().filter(|_| own).map_or(0, |s| s.audio));
    let track = RwSignal::new(setup.as_ref().filter(|_| own).and_then(|s| s.track));
    let delay = RwSignal::new(setup.as_ref().filter(|_| own).map_or(0.0, |s| s.delay));
    let tracks = RwSignal::new(Vec::<SubtitleTrack>::new());

    // For coming back to this page, and for the next episode.
    let remember = move || {
        let chosen = track.get_untracked();
        let key = chosen.and_then(|id| tracks.with_untracked(|l| TrackKey::of(l, id)));
        ctx.setup.update(|s| {
            if let Some(s) = s {
                (s.session, s.audio, s.track, s.delay) = (
                    id.get_value(),
                    audio.get_untracked(),
                    chosen,
                    delay.get_untracked(),
                );
                // The tracks may not be known yet.
                if key.is_some() || chosen.is_none() {
                    s.key = key;
                }
            }
        });
    };
    let act = move |a: CastAction| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::cast_action(&a).await {
                toast.error(e);
            }
        });
    };
    let seek = move |to: f64| {
        act(CastAction::Seek {
            to: if duration > 0.0 {
                to.clamp(0.0, duration)
            } else {
                to.max(0.0)
            },
        })
    };
    let toggle = move || match state.get_untracked() {
        CastState::Playing => act(CastAction::Pause),
        CastState::Loading | CastState::Ended => {}
        _ => act(CastAction::Play),
    };
    let set_volume = move |level: f64| {
        act(CastAction::Volume {
            level: level.clamp(0.0, 1.0),
        })
    };

    ctx.viewing.set_value(true);
    let subs_url = session.subs_url.clone();
    let start = {
        let device = setup.map(|s| (s.device, s.key));
        let subs_url = subs_url.clone();
        Callback::new(move |from: f64| {
            let Some((device, key)) = device.clone() else {
                return;
            };
            let subs_url = subs_url.clone();
            error.set(None);
            leptos::task::spawn_local(async move {
                // The next episode's tracks may take a moment to be read.
                for _ in 0..6 {
                    let Ok(snap) =
                        ipc::fetch_json::<SubtitleSnapshot>(&format!("{subs_url}?cursor=0")).await
                    else {
                        break;
                    };
                    let done = !snap.tracks.is_empty() || snap.complete;
                    if tracks.try_set(snap.tracks).is_some() {
                        return;
                    }
                    if own || done {
                        break;
                    }
                    gloo_timers::future::TimeoutFuture::new(500).await;
                }
                if !own
                    && track.get_untracked().is_none()
                    && let Some(key) = key
                {
                    track.set(
                        tracks.with_untracked(|l| key.find(l).or_else(|| pick_default_track(l))),
                    );
                }
                remember();
                let request = CastRequest {
                    session: id.get_value(),
                    device,
                    position: from,
                    audio: audio.get_untracked(),
                    track: track.get_untracked(),
                    delay: delay.get_untracked(),
                };
                if let Err(e) = ipc::cast_start(&request).await {
                    error.try_set(Some(e));
                }
            });
        })
    };
    // Coming back to this page finds it playing already.
    if !status.with_untracked(|s| s.as_ref().is_some_and(CastStatus::active)) {
        start.run(resume);
    }
    let poll = move || {
        let subs_url = subs_url.clone();
        leptos::task::spawn_local(async move {
            if let Ok(snap) =
                ipc::fetch_json::<SubtitleSnapshot>(&format!("{subs_url}?cursor=0")).await
                && tracks.try_with_untracked(|l| *l != snap.tracks) == Some(true)
            {
                tracks.set(snap.tracks);
                remember();
            }
        });
    };
    poll();
    let poll_timer = set_interval_with_handle(poll, Duration::from_secs(3)).ok();
    let send_subs = move || {
        remember();
        act(CastAction::Subtitles {
            track: track.get_untracked(),
            delay: delay.get_untracked(),
        });
    };
    let set_delay = Callback::new(move |d: f64| {
        delay.set((d * 10.0).round() / 10.0);
        send_subs();
    });

    Effect::new(move |was: Option<CastState>| {
        let now = state.get();
        if now == CastState::Finished && was != Some(CastState::Finished) {
            if sleep.get_untracked() == Some(Sleep::EndOfEpisode) {
                sleep.set(None);
            } else if settings.0.get_untracked().is_some_and(|s| s.autoplay_next)
                && next.available.get_untracked()
            {
                next.run.run(());
            }
        }
        now
    });
    let sleep_timer = set_interval_with_handle(
        move || {
            if let Some(Sleep::At { deadline, .. }) = sleep.get_untracked()
                && js_sys::Date::now() >= deadline
            {
                sleep.set(None);
                act(CastAction::Pause);
            }
        },
        Duration::from_secs(1),
    )
    .ok();

    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.ctrl_key()
            || e.meta_key()
            || e.alt_key()
            || !matches!(
                state.get_untracked(),
                CastState::Loading | CastState::Playing | CastState::Paused
            )
        {
            return;
        }
        match settings.shortcut(ShortcutGroup::Player, &e.key()) {
            Some("play_pause") => toggle(),
            Some("back") => seek(position.get_untracked() - 5.0),
            Some("forward") => seek(position.get_untracked() + 5.0),
            Some("volume_up") => {
                set_volume(status.with_untracked(|s| s.as_ref().map_or(1.0, |s| s.volume)) + 0.05)
            }
            Some("volume_down") => {
                set_volume(status.with_untracked(|s| s.as_ref().map_or(1.0, |s| s.volume)) - 0.05)
            }
            Some("next_episode") if next.available.get_untracked() => next.run.run(()),
            _ => return,
        }
        e.prevent_default();
    });

    // Set when the episode goes on in the app's own player.
    let handed_over = StoredValue::new(false);
    on_cleanup(move || {
        keys.remove();
        for h in [poll_timer, sleep_timer].into_iter().flatten() {
            h.clear();
        }
        ctx.viewing.set_value(false);
        // Another episode was chosen: the TV gets that one and lets go of this.
        if playback.with_untracked(|p| p.as_ref().is_none_or(|p| p.id != id.get_value()))
            && connected()
        {
            return;
        }
        if !handed_over.get_value()
            && !matches!(
                state.get_untracked(),
                CastState::Loading | CastState::Playing | CastState::Paused
            )
        {
            let id = id.get_value();
            let at = position.get_untracked();
            ctx.setup.set(None);
            if playback.with_untracked(|p| p.as_ref().is_some_and(|p| p.id == id)) {
                playback.set(None);
            }
            leptos::task::spawn_local(async move {
                let _ = ipc::cast_stop().await;
                let _ = ipc::close_session(&id, at).await;
            });
        }
    });
    let watch_here = move |_| {
        let at = position.get_untracked();
        handed_over.set_value(true);
        leptos::task::spawn_local(async move {
            // Both would read the same stream.
            let _ = ipc::cast_stop().await;
            playback.update(|s| {
                if let Some(s) = s {
                    s.resume_at = Some(if duration > 0.0 && at >= duration - 1.0 {
                        0.0
                    } else {
                        at
                    });
                }
            });
            ctx.setup.set(None);
        });
    };
    let stop = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::cast_stop().await;
        });
    };

    let audio_items: Vec<(usize, String)> = session
        .probe
        .audio
        .iter()
        .map(|a| {
            (
                a.index,
                [a.title.clone(), a.language.clone(), Some(a.codec.clone())]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · "),
            )
        })
        .collect();
    let many_audio = audio_items.len() > 1;
    let audio_items = StoredValue::new(audio_items);
    let toggle_menu = move |which: &'static str| {
        menu.update(|m| *m = if *m == Some(which) { None } else { Some(which) })
    };
    const POPOVER: &str = "absolute right-0 bottom-13 max-h-80 w-72 overflow-y-auto rounded-xl bg-[#18191b]/95 p-1.5 text-left shadow-2xl ring-1 ring-white/10 backdrop-blur-xl";

    view! {
        <div class="relative grid h-full place-items-center p-8 text-center text-white">
            <button class="absolute top-5 left-6 grid h-10 w-10 place-items-center rounded-full bg-white/10 hover:bg-white/20" title=t("novel.back") aria-label=t("novel.back") on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
                <Icon name="back" class="h-5 w-5"/>
            </button>
            <div class="w-full max-w-xl">
                <div class="mx-auto mb-6 grid h-16 w-16 place-items-center rounded-full bg-white/10 text-accent-fg"><Icon name="cast" class="h-7 w-7"/></div>
                <h1 class="text-xl font-semibold tracking-tight">{session.title.clone()}</h1>
                <p class="mt-2 text-sm text-white/60" data-cast-state>
                    {move || error.get().unwrap_or_else(|| {
                        let key = match state.get() {
                            CastState::Loading => "cast.loading_on",
                            CastState::Playing => "cast.playing_on",
                            CastState::Paused => "cast.paused_on",
                            CastState::Finished => "cast.finished_on",
                            CastState::Failed => "cast.failed_on",
                            CastState::Ended => "cast.ended_on",
                        };
                        tf(key, &[&name.get_value()])
                    })}
                </p>
                <Show when=connected>
                    <div class="mt-8">
                        <input
                            type="range"
                            class="w-full cursor-pointer accent-white"
                            aria-label=t("cast.position")
                            min="0"
                            max=duration.max(1.0).to_string()
                            step="1"
                            prop:value=move || scrub.get().unwrap_or_else(|| position.get()).to_string()
                            on:input=move |e| scrub.set(event_target_value(&e).parse().ok())
                            on:change=move |e| {
                                scrub.set(None);
                                if let Ok(to) = event_target_value(&e).parse::<f64>() { seek(to) }
                            }
                        />
                        <div class="mt-1 flex justify-between text-xs tabular-nums text-white/60">
                            <span>{move || fmt_time(scrub.get().unwrap_or_else(|| position.get()))}</span>
                            <span>{fmt_time(duration)}</span>
                        </div>
                    </div>
                    <div class="mt-3 flex items-center justify-center gap-1">
                        <button class=ROUND title=move || settings.titled(t("player.play_pause"), ShortcutGroup::Player, "play_pause") aria-label=t("player.play_pause") disabled=move || state.get() == CastState::Loading on:click=move |_| toggle()>
                            {move || match state.get() {
                                CastState::Loading => view! { <Spinner class="h-5 w-5"/> }.into_any(),
                                CastState::Playing => view! { <Icon name="pause" class="h-6 w-6"/> }.into_any(),
                                _ => view! { <Icon name="play" class="h-6 w-6"/> }.into_any(),
                            }}
                        </button>
                        <Show when=move || next.available.get()>
                            <button class=ROUND title=t("player.next") aria-label=t("player.next") disabled=move || next.loading.get() on:click=move |_| next.run.run(())>
                                {move || if next.loading.get() { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name="next" class="h-5 w-5"/> }.into_any() }}
                            </button>
                        </Show>
                        <button class=ROUND title=t("player.mute") aria-label=t("player.mute") on:click=move |_| act(CastAction::Mute { on: !status.with_untracked(|s| s.as_ref().is_some_and(|s| s.muted)) })>
                            {move || if muted() { view! { <Icon name="mute" class="h-5 w-5"/> } } else { view! { <Icon name="volume" class="h-5 w-5"/> } }}
                        </button>
                        <input type="range" min="0" max="1" step="0.02" class="w-24 accent-white" aria-label=t("cast.volume")
                            prop:value=move || volume().to_string()
                            on:change=move |e| if let Ok(v) = event_target_value(&e).parse() { set_volume(v) }/>
                        <div class="relative">
                            <button class=ROUND title=t("player.subtitles") aria-label=t("player.subtitles") on:click=move |_| toggle_menu("subs")><Icon name="captions" class="h-5 w-5"/></button>
                            <Show when=move || menu.get() == Some("subs")>
                                <div class=POPOVER>
                                    <MenuItem label=t("player.off").to_string() active=Signal::derive(move || track.get().is_none()) on_click=Callback::new(move |_| { menu.set(None); track.set(None); send_subs(); })/>
                                    {move || tracks.get().into_iter().map(|tr| {
                                        let id = tr.id;
                                        view! { <MenuItem label=track_label(&tr) active=Signal::derive(move || track.get() == Some(id)) on_click=Callback::new(move |_| { menu.set(None); track.set(Some(id)); send_subs(); })/> }
                                    }).collect_view()}
                                    <Show when=move || track.get().is_some()>
                                        <div class="my-1 h-px bg-white/10"></div>
                                        <DelayRow delay set=set_delay earlier=t("player.earlier").to_string() later=t("player.later").to_string()/>
                                    </Show>
                                </div>
                            </Show>
                        </div>
                        <Show when=move || many_audio>
                            <div class="relative">
                                <button class=ROUND title=t("player.audio") aria-label=t("player.audio") on:click=move |_| toggle_menu("audio")><Icon name="audio" class="h-5 w-5"/></button>
                                <Show when=move || menu.get() == Some("audio")>
                                    <div class=POPOVER>
                                        {audio_items.get_value().into_iter().map(|(i, label)| view! {
                                            <MenuItem label active=Signal::derive(move || audio.get() == i) on_click=Callback::new(move |_| {
                                                menu.set(None);
                                                if audio.get_untracked() != i {
                                                    audio.set(i);
                                                    remember();
                                                    act(CastAction::Audio { index: i });
                                                }
                                            })/>
                                        }).collect_view()}
                                    </div>
                                </Show>
                            </div>
                        </Show>
                    </div>
                </Show>
                <div class="mt-8 flex flex-wrap justify-center gap-3">
                    <Show when=move || !connected()>
                        <button class=BTN on:click=move |_| start.run(position.get_untracked())><Icon name="cast" class="h-4 w-4"/>{t("cast.again")}</button>
                    </Show>
                    <Show when=connected>
                        <button class=BTN on:click=stop><Icon name="x" class="h-4 w-4"/>{t("cast.stop")}</button>
                    </Show>
                    <button class=BTN_PRIMARY on:click=watch_here><Icon name="play" class="h-4 w-4"/>{t("cast.watch_here")}</button>
                </div>
            </div>
        </div>
    }
}
