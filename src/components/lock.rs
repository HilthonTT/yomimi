//! The app lock's screen, and what triggers it.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use yomimi_core::LockStatus;

use crate::app::{App, AppSettings, ExternalEnded, Playback, apply_accent};
use crate::components::icons::Icon;
use crate::components::ui::{BTN_PRIMARY, INPUT};
use crate::i18n::{self, t};
use crate::ipc;

/// Whether the app lock is on. Always off in a browser, which has its own sign-in.
#[derive(Clone, Copy)]
pub struct AppLock(pub RwSignal<LockStatus>);

/// Mounts the app only once it's unlocked. Locking and unlocking both reload the page, so nothing
/// of the app stays behind the lock screen.
#[component]
pub fn Gate() -> impl IntoView {
    let lock = AppLock(RwSignal::new(LockStatus::default()));
    provide_context(lock);
    let lang = i18n::provide();
    let ready = RwSignal::new(!ipc::is_tauri());
    if ipc::is_tauri() {
        leptos::task::spawn_local(async move {
            // If the backend can't say, stay locked.
            let status = ipc::lock_status().await.unwrap_or(LockStatus {
                enabled: true,
                locked: true,
            });
            if status.locked
                && let Ok(s) = ipc::get_settings().await
            {
                lang.0.set(s.language.clone());
                apply_accent(&s.appearance);
            }
            lock.0.set(status);
            ready.set(true);
        });
    }
    let locked = Memo::new(move |_| lock.0.get().locked);
    view! {
        <Show when=move || ready.get() fallback=|| view! { <div class="h-screen w-screen bg-bg"></div> }>
            <Show when=move || !locked.get() fallback=LockScreen>
                <App/>
            </Show>
        </Show>
    }
}

#[component]
fn LockScreen() -> impl IntoView {
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(el) = input.get() {
            let _ = el.focus();
        }
    });
    let unlock = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::unlock(&password.get_untracked()).await {
                Ok(()) => {
                    let _ = window().location().reload();
                }
                Err(e) => {
                    error.set(Some(e));
                    password.set(String::new());
                    busy.set(false);
                }
            }
        });
    };
    view! {
        <div class="grid h-screen w-screen place-items-center bg-bg font-sans text-text">
            <div class="flex w-72 flex-col items-center gap-4 text-center">
                <img src="/mark.svg" alt="" class="h-16 w-16" draggable="false"/>
                <h1 class="flex items-center gap-2 text-lg font-semibold"><Icon name="lock" class="h-5 w-5"/>{t("lock.title")}</h1>
                <input class=INPUT type="password" autocomplete="off" placeholder=t("settings.password") aria-label=t("settings.password") node_ref=input
                    prop:value=move || password.get()
                    on:input=move |e| password.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { unlock() }/>
                <button class=format!("{BTN_PRIMARY} w-full") disabled=move || busy.get() || password.with(|p| p.is_empty()) on:click=move |_| unlock()>{t("lock.unlock")}</button>
                <p class="min-h-5 text-sm text-danger" role="alert">{move || error.get()}</p>
            </div>
        </div>
    }
}

pub fn lock_now() {
    leptos::task::spawn_local(async {
        let _ = ipc::lock_now().await;
    });
}

/// Locks after a while without input, and reloads into the lock screen whenever the backend locks.
#[component]
pub fn LockWatch() -> impl IntoView {
    if !ipc::is_tauri() {
        return;
    }
    let lock = expect_context::<AppLock>().0;
    let settings = expect_context::<AppSettings>().0;
    let playback = expect_context::<Playback>().0;
    let external_ended = expect_context::<ExternalEnded>().0;
    let external = move || {
        playback.with_untracked(|s| s.as_ref().is_some_and(|s| s.external.is_some()))
            && external_ended.with_untracked(|e| e.is_none())
    };
    let cast = expect_context::<crate::pages::player::CastCtx>();
    // Watching somewhere else, where this window sees no input.
    let elsewhere = move || external() || cast.active();

    let navigate = leptos_router::hooks::use_navigate();
    ipc::on_event("app-locked", move |_| {
        // Leaving the player or reader first lets it save its place and close its stream. An
        // external player keeps its stream, since it plays on in its own window.
        if !external()
            && window()
                .location()
                .pathname()
                .is_ok_and(|p| p == "/watch" || p == "/read")
        {
            navigate(
                "/",
                leptos_router::NavigateOptions {
                    replace: true,
                    ..Default::default()
                },
            );
        }
        set_timeout(
            || {
                let _ = window().location().reload();
            },
            std::time::Duration::from_millis(300),
        );
    });

    let last = StoredValue::new(js_sys::Date::now());
    let expired = move || {
        let minutes = settings.with_untracked(|s| s.as_ref().map_or(0, |s| s.lock_after_minutes));
        lock.with_untracked(|l| l.enabled)
            && minutes > 0
            && js_sys::Date::now() - last.get_value() >= f64::from(minutes) * 60_000.0
    };
    // Coming back after the computer slept counts as time away, so check before starting over.
    let active = move || {
        if expired() {
            lock_now();
        } else {
            last.set_value(js_sys::Date::now());
        }
    };
    let handler = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(active);
    let f: js_sys::Function = handler.as_ref().unchecked_ref::<js_sys::Function>().clone();
    const EVENTS: [&str; 5] = ["pointermove", "pointerdown", "keydown", "wheel", "scroll"];
    let doc = document();
    for event in EVENTS {
        // Capturing, because scroll events don't bubble. They keep auto-scroll from locking.
        let _ = doc.add_event_listener_with_callback_and_bool(event, &f, true);
    }
    let held = send_wrapper::SendWrapper::new((handler, f));
    let tick = set_interval_with_handle(
        move || {
            if watching() || elsewhere() {
                last.set_value(js_sys::Date::now());
            } else if expired() {
                lock_now();
            }
        },
        std::time::Duration::from_secs(5),
    );
    on_cleanup(move || {
        for event in EVENTS {
            let _ = document().remove_event_listener_with_callback_and_bool(event, &held.1, true);
        }
        if let Ok(t) = tick {
            t.clear();
        }
    });
}

/// Whether a video plays or a book is read aloud, which takes no input.
fn watching() -> bool {
    let aloud = document()
        .query_selector("[data-reading-aloud]")
        .ok()
        .flatten()
        .is_some();
    aloud
        || document()
            .query_selector("video")
            .ok()
            .flatten()
            .and_then(|v| v.dyn_into::<web_sys::HtmlVideoElement>().ok())
            .is_some_and(|v| !v.paused())
}
