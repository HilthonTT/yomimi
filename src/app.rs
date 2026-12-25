use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;
use wasm_bindgen::JsCast;
use yomimi_core::{ACCENTS, Appearance, AuthState, Chapter, PartyState, PlaybackSession, Settings};

use crate::components::palette::Palette;
use crate::components::rail::Rail;
use crate::components::toasts::{ToastHost, Toasts};
use crate::components::updates::{UpdateNotice, Updates, WhatsNew};
use crate::nav::{Nav, ScrollMemory};
use crate::pages::settings::{keep_settings, reload_settings, settings_loaded};
use crate::pages::{
    browse::{Browse, BrowseStates},
    details::Details,
    downloader::Downloader,
    downloads::Downloads,
    history::History,
    home::Home,
    library::{Library, LibraryFilters},
    local::Local,
    player::{CastCtx, CastPill, Player},
    reader::Reader,
    schedule::Schedule,
    settings::SettingsPage,
    stats::Stats,
};
use crate::{i18n, ipc};

/// Bumped whenever the backend says the library changed, so views refetch.
#[derive(Clone, Copy)]
pub struct LibraryVersion(pub RwSignal<u32>);

#[derive(Clone, Copy)]
pub struct LocalVersion(pub RwSignal<u32>);

#[derive(Clone, Copy)]
pub struct Auth(pub RwSignal<Option<AuthState>>);

#[derive(Clone, Copy)]
pub struct PaletteOpen(pub RwSignal<bool>);

/// Hides the rail while the player or reader owns the screen.
#[derive(Clone, Copy)]
pub struct Immersive(pub RwSignal<bool>);

#[derive(Clone, Copy)]
pub struct AppSettings(pub RwSignal<Option<Settings>>);

impl AppSettings {
    pub fn client_name(&self) -> Option<&'static str> {
        self.0.with(|s| {
            s.as_ref().filter(|s| s.torrent_client.enabled()).map(|s| {
                match s.torrent_client.kind.as_str() {
                    "qbittorrent" => "qBittorrent",
                    _ => "Transmission",
                }
            })
        })
    }

    pub fn debrid_name(&self) -> Option<&'static str> {
        self.0.with(|s| s.as_ref().and_then(|s| s.debrid.label()))
    }
}

#[derive(Clone, Copy)]
pub struct MediaBase(pub RwSignal<String>);

/// File names of the covers the person picked, by title.
#[derive(Clone, Copy)]
pub struct CustomCovers(pub RwSignal<std::collections::HashMap<i64, String>>);

#[derive(Clone, Copy)]
pub struct Playback(pub RwSignal<Option<PlaybackSession>>);

#[derive(Clone, Copy)]
pub struct ExternalEnded(pub RwSignal<Option<String>>);

#[derive(Clone, Copy)]
pub struct PartyCtx(pub RwSignal<Option<PartyState>>);

pub fn client_id() -> String {
    thread_local! {
        static ID: String = format!("{:x}", (js_sys::Math::random() * 1e15) as u64);
    }
    ID.with(|id| id.clone())
}

#[component]
fn PartyJoin() -> impl IntoView {
    let party = expect_context::<PartyCtx>().0;
    let playback = expect_context::<Playback>().0;
    let immersive = expect_context::<Immersive>().0;
    let navigate = leptos_router::hooks::use_navigate();
    let visible = move || {
        party.get().filter(|p| {
            p.host != client_id()
                && !immersive.get()
                && playback.with(|s| s.as_ref().is_none_or(|s| !s.party || s.id != p.session.id))
        })
    };
    view! {
        {move || visible().map(|p| {
            let navigate = navigate.clone();
            let session = p.session.clone();
            view! {
                <button
                    class="animate-fade-in fixed right-6 bottom-6 z-40 flex max-w-sm items-center gap-3 rounded-2xl bg-accent px-4 py-3 text-left text-white shadow-2xl transition hover:bg-accent-hi"
                    on:click=move |_| {
                        playback.set(Some(PlaybackSession { party: true, ..session.clone() }));
                        navigate("/watch", Default::default());
                    }
                >
                    <span class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-white/15">
                        <crate::components::icons::Icon name="play" class="h-4 w-4"/>
                    </span>
                    <span class="min-w-0">
                        <span class="block text-xs opacity-80">{i18n::t("app.party_join")}</span>
                        <span class="block truncate text-sm font-semibold">{p.session.title.clone()}</span>
                    </span>
                </button>
            }
        })}
    }
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct DebridStep {
    pub service: String,
    pub name: String,
    pub status: String,
    pub progress: f64,
}

#[derive(Clone, Copy)]
pub struct DebridProgress(pub RwSignal<Option<DebridStep>>);

#[derive(Clone, Debug, PartialEq)]
pub struct ReaderState {
    pub media_id: Option<i64>,
    pub title: String,
    pub source_id: String,
    pub chapters: Vec<Chapter>,
    pub index: usize,
    pub start_page: Option<f64>,
    pub autoscroll: bool,
    /// The chapters are text from an online source.
    pub novel: bool,
}

#[derive(Clone, Copy)]
pub struct ReaderCtx(pub RwSignal<Option<ReaderState>>);

#[derive(Clone, Copy)]
pub struct ResumeRequest(pub RwSignal<Option<i64>>);

pub fn apply_accent(appearance: &Appearance) {
    let (_, c9, c10, c11) = ACCENTS
        .iter()
        .find(|a| a.0 == appearance.accent)
        .unwrap_or(&ACCENTS[0]);
    let Some(root) = document()
        .document_element()
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let style = root.style();
    let rgb = u32::from_str_radix(c9.trim_start_matches('#'), 16).unwrap_or(0);
    let a3 = format!(
        "rgb({} {} {} / 0.2)",
        rgb >> 16,
        (rgb >> 8) & 0xff,
        rgb & 0xff
    );
    for (k, v) in [
        ("--accent-9", *c9),
        ("--accent-10", *c10),
        ("--accent-11", *c11),
        ("--accent-a3", a3.as_str()),
    ] {
        let _ = style.set_property(k, v);
    }
}

pub fn refresh_auth() {
    let auth = expect_context::<Auth>();
    leptos::task::spawn_local(async move {
        if let Ok(a) = ipc::auth_state().await {
            auth.0.set(Some(a));
        }
    });
}

#[component]
pub fn App() -> impl IntoView {
    let lang = i18n::provide();
    let nav = Nav::provide();
    provide_context(BrowseStates::new());
    provide_context(LibraryFilters::new());
    let toasts = Toasts::provide();
    let updates = Updates::provide();
    let library = LibraryVersion(RwSignal::new(0));
    let auth = Auth(RwSignal::new(None));
    let palette = PaletteOpen(RwSignal::new(false));
    let immersive = Immersive(RwSignal::new(false));
    let settings = AppSettings(RwSignal::new(None));
    provide_context(library);
    let local = LocalVersion(RwSignal::new(0));
    provide_context(local);
    provide_context(auth);
    provide_context(palette);
    provide_context(immersive);
    provide_context(settings);
    keep_settings(settings, toasts);
    let playback = Playback(RwSignal::new(None));
    provide_context(playback);
    let external_ended = ExternalEnded(RwSignal::new(None));
    provide_context(external_ended);
    CastCtx::provide();
    let debrid_progress = DebridProgress(RwSignal::new(None));
    provide_context(debrid_progress);
    let party = PartyCtx(RwSignal::new(None));
    provide_context(party);
    leptos::task::spawn_local(async move {
        if let Ok(p) = ipc::party_state().await {
            party.0.set(p);
        }
    });
    let media_base = MediaBase(RwSignal::new(String::new()));
    provide_context(media_base);
    leptos::task::spawn_local(async move {
        if let Ok(m) = ipc::media_server().await {
            media_base.0.set(m.base);
        }
    });
    let covers = CustomCovers(RwSignal::new(Default::default()));
    provide_context(covers);
    let load_covers = move || {
        leptos::task::spawn_local(async move {
            if let Ok(c) = ipc::custom_covers().await {
                covers.0.set(c.into_iter().collect());
            }
        });
    };
    load_covers();
    ipc::on_event("covers-changed", move |_| load_covers());
    Effect::new(move |_| {
        if let Some(s) = settings.0.read().as_ref() {
            apply_accent(&s.appearance);
        }
    });
    let background = move || {
        let s = settings.0.read();
        let a = s.as_ref().map(|s| s.appearance.clone())?;
        let name = a.background?;
        let base = media_base.0.get();
        (!base.is_empty() && !immersive.0.get()).then(|| {
            let blur = if a.background_blur {
                "filter: blur(18px); transform: scale(1.08);"
            } else {
                ""
            };
            format!(
                "background-image: url('{base}/background?v={name}'); opacity: {}; {blur}",
                f32::from(a.background_opacity.min(100)) / 100.0
            )
        })
    };
    provide_context(ReaderCtx(RwSignal::new(None)));
    provide_context(ResumeRequest(RwSignal::new(None)));

    let (ready, set_ready) = signal(false);
    leptos::task::spawn_local(async move {
        if let Ok(s) = ipc::get_settings().await {
            lang.0.set(s.language.clone());
            updates.on_startup(&s);
            settings_loaded(s);
        }
        set_ready.set(true);
        if let Ok(a) = ipc::auth_state().await {
            auth.0.set(Some(a));
        }
    });

    ipc::on_event("toast", move |p| {
        if let Some(msg) = p.as_string() {
            toasts.info(msg);
        }
    });
    ipc::on_event("settings-changed", |_| reload_settings());
    ipc::on_event("library-changed", move |_| library.0.update(|v| *v += 1));
    ipc::on_event("local-changed", move |_| local.0.update(|v| *v += 1));
    ipc::on_event("external-ended", move |p| {
        external_ended.0.set(p.as_string())
    });
    ipc::on_event("party-state", move |p| {
        party.0.set(
            serde_wasm_bindgen::from_value::<Option<PartyState>>(p)
                .ok()
                .flatten(),
        )
    });
    ipc::on_event("debrid-progress", move |p| {
        debrid_progress
            .0
            .set(serde_wasm_bindgen::from_value(p).ok())
    });
    ipc::on_event("playback-changed", move |p| {
        if let Ok(s) = serde_wasm_bindgen::from_value::<PlaybackSession>(p) {
            external_ended.0.set(None);
            playback.0.set(Some(s));
        }
    });
    for event in ["auth-changed", "sync-changed"] {
        ipc::on_event(event, move |_| {
            leptos::task::spawn_local(async move {
                if let Ok(a) = ipc::auth_state().await {
                    auth.0.set(Some(a));
                }
            });
        });
    }

    let mac = ipc::is_mac();
    let handle = window_event_listener(leptos::ev::keydown, move |e| {
        let modifier = if mac { e.meta_key() } else { e.ctrl_key() };
        if modifier && e.key().eq_ignore_ascii_case("k") {
            e.prevent_default();
            palette.0.update(|o| *o = !*o);
        }
    });
    on_cleanup(move || handle.remove());

    view! {
        <Router>
            <div class="relative flex h-screen w-screen overflow-hidden bg-bg font-sans text-text">
                {move || background().map(|style| view! {
                    <div class="pointer-events-none absolute inset-0 bg-cover bg-center" style=style></div>
                })}
                <Show when=move || !immersive.0.get()>
                    // Labels are read once, so these wait until the language is known.
                    <Show when=move || ready.get() fallback=|| view! { <div class="h-full w-[68px] shrink-0 bg-surface"></div> }>
                        <Rail/>
                    </Show>
                </Show>
                <main class="relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden" id="main" on:scroll=move |_| nav.remember()>
                    <Show when=move || ready.get() fallback=|| view! { <div class="h-full"></div> }>
                        <Routes fallback=|| view! { <p class="p-10 text-muted">{i18n::t("app.not_found")}</p> }>
                            <Route path=path!("/") view=Home/>
                            <Route path=path!("/anime") view=|| view! { <Browse kind=yomimi_core::MediaKind::Anime/> }/>
                            <Route path=path!("/manga") view=|| view! { <Browse kind=yomimi_core::MediaKind::Manga/> }/>
                            <Route path=path!("/library") view=Library/>
                            <Route path=path!("/local") view=Local/>
                            <Route path=path!("/schedule") view=Schedule/>
                            <Route path=path!("/download") view=Downloader/>
                            <Route path=path!("/downloads") view=Downloads/>
                            <Route path=path!("/history") view=History/>
                            <Route path=path!("/stats") view=Stats/>
                            <Route path=path!("/settings") view=SettingsPage/>
                            <Route path=path!("/media/:id") view=Details/>
                            <Route path=path!("/watch") view=Player/>
                            <Route path=path!("/read") view=Reader/>
                        </Routes>
                    </Show>
                </main>
                <ScrollMemory/>
                <crate::components::lock::LockWatch/>
                <Show when=move || ready.get()>
                    <Palette/>
                </Show>
                <PartyJoin/>
                <CastPill/>
                <UpdateNotice/>
                <WhatsNew/>
                <ToastHost/>
            </div>
        </Router>
    }
}
