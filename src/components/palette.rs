use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{MediaSummary, PaletteResults};

use crate::app::PaletteOpen;
use crate::components::icons::Icon;
use crate::components::ui::Spinner;
use crate::i18n::t;
use crate::ipc;

/// Global search over AniList anime, manga and the local library (Ctrl/⌘ + K).
#[component]
pub fn Palette() -> impl IntoView {
    let open = expect_context::<PaletteOpen>().0;
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<PaletteResults>);
    let loading = RwSignal::new(false);
    let selected = RwSignal::new(0usize);
    let seq = StoredValue::new(0u32);
    let input = NodeRef::<html::Input>::new();
    let navigate = use_navigate();

    Effect::new(move |_| {
        if open.get() {
            // A search from last time may still be running.
            seq.update_value(|n| *n += 1);
            loading.set(false);
            query.set(String::new());
            results.set(None);
            selected.set(0);
            request_animation_frame(move || {
                if let Some(i) = input.get() {
                    let _ = i.focus();
                }
            });
        }
    });

    let run_search = move |q: String| {
        let n = seq.get_value() + 1;
        seq.set_value(n);
        if q.trim().is_empty() {
            results.set(None);
            loading.set(false);
            return;
        }
        loading.set(true);
        set_timeout(
            move || {
                if seq.get_value() != n {
                    return;
                }
                leptos::task::spawn_local(async move {
                    let r = ipc::palette_search(&q).await;
                    if seq.get_value() == n {
                        loading.set(false);
                        selected.set(0);
                        match r {
                            Ok(r) => results.set(Some(r)),
                            Err(e) => results.set(Some(PaletteResults {
                                library: vec![],
                                anime: vec![],
                                manga: vec![],
                                error: Some(e),
                            })),
                        }
                    }
                });
            },
            Duration::from_millis(250),
        );
    };

    let flat = move || -> Vec<MediaSummary> {
        results
            .get()
            .map(|r| {
                r.library
                    .into_iter()
                    .map(|e| e.media)
                    .chain(r.anime)
                    .chain(r.manga)
                    .collect()
            })
            .unwrap_or_default()
    };

    let go = Callback::new(move |id: i64| {
        open.set(false);
        navigate(&format!("/media/{id}"), Default::default());
    });

    let on_key = move |e: web_sys::KeyboardEvent| match e.key().as_str() {
        "Escape" => open.set(false),
        "ArrowDown" => {
            e.prevent_default();
            let n = flat().len();
            if n > 0 {
                selected.update(|s| *s = (*s + 1) % n);
            }
        }
        "ArrowUp" => {
            e.prevent_default();
            let n = flat().len();
            if n > 0 {
                selected.update(|s| *s = (*s + n - 1) % n);
            }
        }
        // While it's searching, the list is still the one for the text before.
        "Enter" if loading.get_untracked() => {}
        "Enter" => {
            if let Some(m) = flat().get(selected.get_untracked()) {
                go.run(m.id);
            }
        }
        _ => {}
    };

    let row = move |m: MediaSummary, index: usize| {
        let id = m.id;
        let meta = [
            m.format.as_deref().map(crate::util::fmt_format),
            m.year.map(|y| y.to_string()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        view! {
            <button
                class=move || if selected.get() == index {
                    "flex w-full items-center gap-3 rounded-xl bg-hover px-3 py-2 text-left"
                } else {
                    "flex w-full items-center gap-3 rounded-xl px-3 py-2 text-left hover:bg-raised"
                }
                on:mouseenter=move |_| selected.set(index)
                on:click=move |_| go.run(id)
            >
                <img src=crate::util::cover_of(&m) class="h-12 w-8 shrink-0 rounded-md bg-raised object-cover" loading="lazy"/>
                <div class="min-w-0">
                    <p class="truncate text-sm">{m.title.display()}</p>
                    <p class="truncate text-xs text-faint">{meta}</p>
                </div>
            </button>
        }
    };

    view! {
        <Show when=move || open.get()>
            <div class="fixed inset-0 z-[90] flex items-start justify-center bg-black/60 pt-[12vh] backdrop-blur-sm" on:click=move |_| open.set(false)>
                <div class="animate-fade-in w-[640px] max-w-[calc(100vw-3rem)] overflow-hidden rounded-2xl bg-surface shadow-2xl ring-1 ring-white/5" on:click=|e| e.stop_propagation()>
                    <div class="flex items-center gap-3 px-4">
                        <Icon name="search" class="h-5 w-5 shrink-0 text-faint"/>
                        <input
                            node_ref=input
                            class="h-14 flex-1 bg-transparent text-[15px] text-text placeholder:text-faint focus:outline-none"
                            placeholder=t("palette.placeholder")
                            prop:value=move || query.get()
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                query.set(v.clone());
                                run_search(v);
                            }
                            on:keydown=on_key
                        />
                        <Show when=move || loading.get()><Spinner class="h-4 w-4"/></Show>
                        <kbd class="rounded-md bg-raised px-1.5 py-0.5 text-[11px] text-faint">"Esc"</kbd>
                    </div>
                    <div class="max-h-[60vh] overflow-y-auto border-t border-white/5 p-2">
                        {move || {
                            match results.get() {
                                None => view! { <p class="px-3 py-6 text-center text-sm text-faint">{t("palette.hint")}</p> }.into_any(),
                                Some(r) => {
                                    let mut i = 0usize;
                                    let mut groups = vec![];
                                    for (label, items) in [
                                        (t("palette.library"), r.library.into_iter().map(|e| e.media).collect::<Vec<_>>()),
                                        (t("nav.anime"), r.anime),
                                        (t("nav.manga"), r.manga),
                                    ] {
                                        if items.is_empty() {
                                            continue;
                                        }
                                        let rows = items
                                            .into_iter()
                                            .map(|m| {
                                                let v = row(m, i);
                                                i += 1;
                                                v
                                            })
                                            .collect_view();
                                        groups.push(view! {
                                            <div class="mb-2">
                                                <p class="px-3 pt-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-faint">{label}</p>
                                                {rows}
                                            </div>
                                        });
                                    }
                                    let empty = groups.is_empty();
                                    view! {
                                        {groups}
                                        {r.error.map(|e| view! { <p class="px-3 py-2 text-xs text-danger">{e}</p> })}
                                        <Show when=move || empty><p class="px-3 py-6 text-center text-sm text-faint">{t("palette.no_results")}</p></Show>
                                    }.into_any()
                                }
                            }
                        }}
                    </div>
                </div>
            </div>
        </Show>
    }
}
