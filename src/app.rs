use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;
use yomimi_core::{AuthState, Chapter, PlaybackSession, Settings};

use crate::components::palette::Palette;
use crate::components::rail::Rail;
use crate::components::toasts::{Toasts, ToastHost};
use crate::pages::{browse::Browse, details::Details, downloads::Downloads, home::Home, library::Library, player::Player, reader::Reader, settings::SettingsPage};
use crate::{i18n, ipc};

/// Bumped whenever the backend says the library changed, so views refetch.
#[derive(Clone, Copy)]
pub struct LibraryVersion(pub RwSignal<u32>);

#[derive(Clone, Copy)]
pub struct Auth(pub RwSignal<Option<AuthState>>);

#[derive(Clone, Copy)]
pub struct PaletteOpen(pub RwSignal<bool>);

/// Hides the rail while the player or reader owns the screen.
#[derive(Clone, Copy)]
pub struct Immersive(pub RwSignal<bool>);

#[derive(Clone, Copy)]
pub struct AppSettings(pub RwSignal<Option<Settings>>);

#[derive(Clone, Copy)]
pub struct Playback(pub RwSignal<Option<PlaybackSession>>);

#[derive(Clone, Debug, PartialEq)]
pub struct ReaderState {
    pub media_id: Option<i64>,
    pub title: String,
    pub source_id: String,
    pub chapters: Vec<Chapter>,
    pub index: usize,
    pub start_page: Option<usize>,
}

#[derive(Clone, Copy)]
pub struct ReaderCtx(pub RwSignal<Option<ReaderState>>);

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
    let toasts = Toasts::provide();
    let library = LibraryVersion(RwSignal::new(0));
    let auth = Auth(RwSignal::new(None));
    let palette = PaletteOpen(RwSignal::new(false));
    let immersive = Immersive(RwSignal::new(false));
    let settings = AppSettings(RwSignal::new(None));
    provide_context(library);
    provide_context(auth);
    provide_context(palette);
    provide_context(immersive);
    provide_context(settings);
    provide_context(Playback(RwSignal::new(None)));
    provide_context(ReaderCtx(RwSignal::new(None)));

    let (ready, set_ready) = signal(false);
    leptos::task::spawn_local(async move {
        if let Ok(s) = ipc::get_settings().await {
            lang.0.set(s.language.clone());
            settings.0.set(Some(s));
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
    ipc::on_event("library-changed", move |_| library.0.update(|v| *v += 1));
    ipc::on_event("auth-changed", move |_| {
        leptos::task::spawn_local(async move {
            if let Ok(a) = ipc::auth_state().await {
                auth.0.set(Some(a));
            }
        });
    });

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
            <div class="flex h-screen w-screen overflow-hidden bg-bg font-sans text-text">
                <Show when=move || !immersive.0.get()>
                    <Rail/>
                </Show>
                <main class="relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden" id="main">
                    <Show when=move || ready.get() fallback=|| view! { <div class="h-full"></div> }>
                        <Routes fallback=|| view! { <p class="p-10 text-muted">"Page not found."</p> }>
                            <Route path=path!("/") view=Home/>
                            <Route path=path!("/anime") view=|| view! { <Browse kind=yomimi_core::MediaKind::Anime/> }/>
                            <Route path=path!("/manga") view=|| view! { <Browse kind=yomimi_core::MediaKind::Manga/> }/>
                            <Route path=path!("/library") view=Library/>
                            <Route path=path!("/downloads") view=Downloads/>
                            <Route path=path!("/settings") view=SettingsPage/>
                            <Route path=path!("/media/:id") view=Details/>
                            <Route path=path!("/watch") view=Player/>
                            <Route path=path!("/read") view=Reader/>
                        </Routes>
                    </Show>
                </main>
                <Palette/>
                <ToastHost/>
            </div>
        </Router>
    }
}
