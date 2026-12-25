//! In-app updates: the notice shown when a new version is found at startup, the download
//! progress, and the "What's new" window shown once after updating.

use leptos::prelude::*;
use yomimi_core::{Settings, UpdateInfo, UpdateProgress};

use crate::app::Immersive;
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_PRIMARY, Spinner};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::fmt_bytes;

#[derive(Clone, Copy)]
pub struct Updates {
    /// The newer version found by the last check.
    pub available: RwSignal<Option<UpdateInfo>>,
    pub installing: RwSignal<bool>,
    pub progress: RwSignal<Option<UpdateProgress>>,
    /// The startup notice was put off with "Later".
    pub later: RwSignal<bool>,
    pub whats_new: RwSignal<Option<UpdateInfo>>,
}

impl Updates {
    pub fn provide() -> Self {
        let u = Self {
            available: RwSignal::new(None),
            installing: RwSignal::new(false),
            progress: RwSignal::new(None),
            later: RwSignal::new(false),
            whats_new: RwSignal::new(None),
        };
        ipc::on_event("update-progress", move |p| {
            u.progress.set(serde_wasm_bindgen::from_value(p).ok())
        });
        provide_context(u);
        u
    }

    /// Shows the notes of a version just installed, and looks for a newer one when the
    /// settings allow it. Only in the app window: a browser on the network can't install.
    pub fn on_startup(self, settings: &Settings) {
        if !ipc::is_tauri() {
            return;
        }
        let check = settings.check_updates && !settings.offline_mode;
        leptos::task::spawn_local(async move {
            if let Ok(Some(n)) = ipc::whats_new().await {
                self.whats_new.set(Some(n));
            }
            if check {
                match ipc::check_update().await {
                    Ok(v) => self.available.set(v),
                    Err(e) => leptos::logging::warn!("update check failed: {e}"),
                }
            }
        });
    }

    /// Downloads and installs the update, then yomimi restarts.
    pub fn install(self) {
        let toast = toasts();
        self.installing.set(true);
        self.progress.set(None);
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::install_update().await {
                toast.error(e);
            }
            self.installing.set(false);
            self.progress.set(None);
        });
    }
}

pub fn updates() -> Updates {
    expect_context::<Updates>()
}

/// The install button, or the download progress while installing.
#[component]
pub fn InstallButton(version: String) -> impl IntoView {
    let u = updates();
    let percent = move || {
        u.progress.get().and_then(|p| {
            p.total
                .filter(|t| *t > 0)
                .map(|t| (p.downloaded as f64 / t as f64 * 100.0).min(100.0))
        })
    };
    let status = move || match u.progress.get() {
        Some(p) if p.total.is_some_and(|t| p.downloaded >= t) => t("update.starting").to_string(),
        Some(p) => match p.total {
            Some(total) => tf(
                "update.downloading",
                &[&fmt_bytes(p.downloaded), &fmt_bytes(total)],
            ),
            None => tf("update.downloading_unknown", &[&fmt_bytes(p.downloaded)]),
        },
        None => t("update.preparing").to_string(),
    };
    view! {
        <Show
            when=move || u.installing.get()
            fallback=move || {
                let v = version.clone();
                view! {
                    <button class=BTN_PRIMARY on:click=move |_| u.install()>
                        <Icon name="download" class="h-4 w-4"/>
                        {tf("settings.install_restart", &[&v])}
                    </button>
                }
            }
        >
            <div class="flex w-64 flex-col gap-1.5" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=move || percent().map(|p| p.round().to_string())>
                <div class="h-1.5 overflow-hidden rounded-full bg-raised">
                    {move || match percent() {
                        Some(p) => view! { <div class="h-full rounded-full bg-accent transition-[width] duration-150" style=format!("width: {p:.1}%")></div> }.into_any(),
                        None => view! { <div class="skeleton h-full w-full"></div> }.into_any(),
                    }}
                </div>
                <p class="flex items-center gap-1.5 text-xs text-muted"><Spinner class="h-3 w-3"/>{status}</p>
            </div>
        </Show>
    }
}

/// Release notes: `###` headings and `-` lists, the form `scripts/release-notes.sh` writes.
#[component]
pub fn Notes(text: String) -> impl IntoView {
    let mut blocks: Vec<AnyView> = Vec::new();
    let mut items: Vec<String> = Vec::new();
    let flush = |items: &mut Vec<String>, blocks: &mut Vec<AnyView>| {
        if !items.is_empty() {
            let list = std::mem::take(items);
            blocks.push(
                view! {
                    <ul class="mb-3 list-disc space-y-1 pl-5 text-sm text-muted">
                        {list.into_iter().map(|i| view! { <li>{i}</li> }).collect_view()}
                    </ul>
                }
                .into_any(),
            );
        }
    };
    for line in text.lines().map(str::trim) {
        if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            items.push(item.to_string());
            continue;
        }
        flush(&mut items, &mut blocks);
        if line.is_empty() {
            continue;
        }
        let heading = line.trim_start_matches('#');
        if heading.len() < line.len() {
            blocks.push(view! { <h3 class="mb-1.5 text-xs font-semibold uppercase tracking-wide text-faint">{heading.trim().to_string()}</h3> }.into_any());
        } else {
            blocks.push(
                view! { <p class="mb-3 text-sm text-muted">{line.to_string()}</p> }.into_any(),
            );
        }
    }
    flush(&mut items, &mut blocks);
    view! { <div class="text-left">{blocks}</div> }
}

/// Card shown when a newer version was found at startup.
#[component]
pub fn UpdateNotice() -> impl IntoView {
    let u = updates();
    let immersive = expect_context::<Immersive>().0;
    let expanded = RwSignal::new(false);
    let visible = move || {
        u.available
            .get()
            .filter(|_| !u.later.get() && !immersive.get())
    };
    view! {
        {move || visible().map(|info| {
            let has_notes = !info.notes.is_empty();
            let notes = info.notes.clone();
            view! {
                <div class="animate-fade-in fixed top-5 right-5 z-40 w-96 max-w-[calc(100vw-2.5rem)] rounded-2xl bg-surface p-4 shadow-2xl ring-1 ring-border" role="dialog" aria-labelledby="update-title">
                    <div class="flex items-start gap-3">
                        <span class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-accent-bg text-accent-fg"><Icon name="download" class="h-4 w-4"/></span>
                        <div class="min-w-0 flex-1">
                            <p id="update-title" class="text-sm font-semibold">{tf("update.available", &[&info.version])}</p>
                            <p class="text-xs text-muted">{t("update.available_hint")}</p>
                        </div>
                        <Show when=move || !u.installing.get()>
                            <button class="rounded-full p-1 text-faint hover:bg-hover hover:text-text" title=t("update.later") aria-label=t("update.later") on:click=move |_| u.later.set(true)>
                                <Icon name="x" class="h-4 w-4"/>
                            </button>
                        </Show>
                    </div>
                    <Show when=move || has_notes && expanded.get()>
                        <div class="mt-3 max-h-64 overflow-y-auto rounded-xl bg-bg/50 p-3"><Notes text=notes.clone()/></div>
                    </Show>
                    <div class="mt-3 flex flex-wrap items-center gap-2">
                        <InstallButton version=info.version.clone()/>
                        <Show when=move || has_notes && !u.installing.get()>
                            <button class=BTN on:click=move |_| expanded.update(|e| *e = !*e)>
                                {move || if expanded.get() { t("update.hide_notes") } else { t("update.show_notes") }}
                            </button>
                        </Show>
                    </div>
                </div>
            }
        })}
    }
}

/// Shown once after yomimi was updated, with the notes of the new version.
#[component]
pub fn WhatsNew() -> impl IntoView {
    let u = updates();
    let close = move || {
        u.whats_new.set(None);
        leptos::task::spawn_local(async {
            let _ = ipc::dismiss_whats_new().await;
        });
    };
    let on_key = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && u.whats_new.get_untracked().is_some() {
            close();
        }
    });
    on_cleanup(move || on_key.remove());
    view! {
        {move || u.whats_new.get().map(|info| view! {
            <div class="fixed inset-0 z-[90] flex items-center justify-center bg-black/60 backdrop-blur-sm" on:click=move |_| close()>
                <div
                    class="animate-fade-in flex max-h-[80vh] w-[520px] max-w-[calc(100vw-3rem)] flex-col rounded-2xl bg-surface p-6 shadow-2xl ring-1 ring-white/5"
                    role="dialog" aria-modal="true" aria-labelledby="whats-new-title"
                    on:click=|e| e.stop_propagation()
                >
                    <img src="/mark.svg" alt="" class="mb-3 h-10 w-10"/>
                    <h2 id="whats-new-title" class="mb-4 text-lg font-semibold">{tf("update.whats_new", &[&info.version])}</h2>
                    <div class="min-h-0 flex-1 overflow-y-auto pr-1"><Notes text=info.notes.clone()/></div>
                    <div class="mt-4 flex justify-end">
                        <button class=BTN_PRIMARY on:click=move |_| close()>{t("update.got_it")}</button>
                    </div>
                </div>
            </div>
        })}
    }
}
