use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;

use crate::app::{AppSettings, Auth, PaletteOpen};
use crate::components::icons::Icon;
use crate::components::lock::{AppLock, lock_now};
use crate::i18n::t;
use crate::pages::settings::update_settings;

/// Slim left icon rail that expands on hover and while the keyboard is in it.
#[component]
pub fn Rail() -> impl IntoView {
    let palette = expect_context::<PaletteOpen>();
    let auth = expect_context::<Auth>();
    let settings = expect_context::<AppSettings>().0;
    let incognito = Memo::new(move |_| settings.with(|s| s.as_ref().is_some_and(|s| s.incognito)));
    let lock = expect_context::<AppLock>().0;
    let location = use_location();
    let items: [(&str, &str, &str); 10] = [
        ("/", "home", "nav.home"),
        ("/anime", "tv", "nav.anime"),
        ("/manga", "book", "nav.manga"),
        ("/library", "library", "nav.library"),
        ("/schedule", "calendar", "nav.schedule"),
        ("/history", "history", "nav.history"),
        ("/local", "folder", "nav.local"),
        ("/download", "link", "nav.download"),
        ("/downloads", "download", "nav.downloads"),
        ("/settings", "settings", "nav.settings"),
    ];
    let shortcut = if crate::ipc::is_mac() {
        "⌘K"
    } else {
        "Ctrl K"
    };

    view! {
        <nav class="group/rail relative z-40 h-full w-[68px] shrink-0">
            <div class="absolute inset-y-0 left-0 flex w-[68px] flex-col gap-1 overflow-hidden bg-surface px-3 py-4 transition-[width] duration-150 ease-out group-hover/rail:w-56 group-has-[:focus-visible]/rail:w-56 group-hover/rail:shadow-2xl group-has-[:focus-visible]/rail:shadow-2xl group-hover/rail:shadow-black/50 group-has-[:focus-visible]/rail:shadow-black/50">
                <div class="mb-4 flex h-10 items-center gap-3 px-1.5">
                    <img src="/mark.svg" alt="" class="h-9 w-9 shrink-0 -ml-0.5" draggable="false"/>
                    <span class="whitespace-nowrap text-[15px] font-semibold tracking-tight opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">"yomimi"</span>
                </div>

                <button
                    class="mb-2 flex h-10 items-center gap-3 rounded-xl px-2.5 text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                    on:click=move |_| palette.0.set(true)
                >
                    <Icon name="search" class="h-5 w-5 shrink-0"/>
                    <span class="flex-1 whitespace-nowrap text-left text-sm opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{t("nav.search")}</span>
                    <kbd class="whitespace-nowrap rounded-md bg-raised px-1.5 py-0.5 text-[11px] text-faint opacity-0 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{shortcut}</kbd>
                </button>

                {items
                    .into_iter()
                    .map(|(href, icon, label)| {
                        let active = move || {
                            let p = location.pathname.get();
                            if href == "/" { p == "/" } else { p == href || p.strip_prefix(href).is_some_and(|rest| rest.starts_with('/')) }
                        };
                        view! {
                            <A href=href attr:class=move || {
                                if active() {
                                    "relative flex h-10 items-center gap-3 rounded-xl bg-accent-bg px-2.5 text-accent-fg"
                                } else {
                                    "relative flex h-10 items-center gap-3 rounded-xl px-2.5 text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                                }
                            }>
                                <Icon name=icon class="h-5 w-5 shrink-0"/>
                                <span class="whitespace-nowrap text-sm font-medium opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{t(label)}</span>
                            </A>
                        }
                    })
                    .collect_view()}

                <div class="flex-1"></div>
                <Show when=move || lock.get().enabled>
                    <button
                        class="flex h-10 shrink-0 items-center gap-3 rounded-xl px-2.5 text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                        aria-label=t("lock.lock")
                        on:click=move |_| lock_now()
                    >
                        <Icon name="lock" class="h-5 w-5 shrink-0"/>
                        <span class="whitespace-nowrap text-sm font-medium opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{t("lock.lock")}</span>
                    </button>
                </Show>
                <button
                    class=move || {
                        if incognito.get() {
                            "flex h-10 shrink-0 items-center gap-3 rounded-xl bg-accent px-2.5 text-white transition-colors duration-150 hover:bg-accent-hi"
                        } else {
                            "flex h-10 shrink-0 items-center gap-3 rounded-xl px-2.5 text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                        }
                    }
                    title=t("settings.incognito_hint")
                    aria-label=t("settings.incognito")
                    aria-pressed=move || incognito.get().to_string()
                    on:click=move |_| update_settings(|s| s.incognito = !s.incognito)
                >
                    <Icon name="eye_off" class="h-5 w-5 shrink-0"/>
                    <span class="whitespace-nowrap text-sm font-medium opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{t("settings.incognito")}</span>
                </button>
                {move || {
                    let viewer = auth.0.get().and_then(|a| a.viewer);
                    let pending = auth.0.get().map(|a| a.pending_sync).unwrap_or(0);
                    viewer.map(|v| view! {
                        <A href="/settings" attr:class="flex h-11 items-center gap-3 rounded-xl px-1.5 hover:bg-hover">
                            <div class="relative shrink-0">
                                <img src=v.avatar.unwrap_or_default() class="h-8 w-8 rounded-full bg-raised object-cover"/>
                                <Show when=move || { pending > 0 }>
                                    <span class="absolute -top-0.5 -right-0.5 h-2.5 w-2.5 rounded-full bg-accent ring-2 ring-surface" title=t("rail.pending_sync")></span>
                                </Show>
                            </div>
                            <span class="truncate whitespace-nowrap text-sm opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{v.name}</span>
                        </A>
                    })
                }}
            </div>
        </nav>
    }
}
