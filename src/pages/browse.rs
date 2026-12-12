use std::time::Duration;

use leptos::prelude::*;
use yomimi_core::{Browse as BrowseKind, MediaKind, MediaSummary};

use crate::components::card::MediaGrid;
use crate::components::icons::Icon;
use crate::components::ui::{BTN, Empty, ErrorBox, INPUT, PageHeader, SkeletonGrid, Spinner, Tabs};
use crate::i18n::t;
use crate::ipc;

#[component]
pub fn Browse(kind: MediaKind) -> impl IntoView {
    let mode = RwSignal::new(BrowseKind::Trending);
    let query = RwSignal::new(String::new());
    let debounced = RwSignal::new(String::new());
    let items = RwSignal::new(Vec::<MediaSummary>::new());
    let page = RwSignal::new(1u32);
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let seq = StoredValue::new(0u32);

    let load = move |reset: bool| {
        let n = seq.get_value() + 1;
        seq.set_value(n);
        let q = debounced.get_untracked();
        let m = mode.get_untracked();
        if reset {
            page.set(1);
            items.set(vec![]);
        }
        let p = page.get_untracked();
        loading.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            let r = if q.trim().is_empty() { ipc::browse(kind, m, p).await } else { ipc::search_media(kind, &q).await };
            if seq.try_get_value() != Some(n) {
                return;
            }
            loading.set(false);
            match r {
                Ok(v) => items.update(|all| {
                    for item in v {
                        if !all.iter().any(|x| x.id == item.id) {
                            all.push(item);
                        }
                    }
                }),
                Err(e) => {
                    if p > 1 {
                        page.set(p - 1);
                    }
                    error.set(Some(e));
                }
            }
        });
    };

    Effect::new(move |_| {
        mode.track();
        debounced.track();
        load(true);
    });

    let title = if kind == MediaKind::Anime { t("nav.anime") } else { t("nav.manga") };
    let mut tabs = vec![(BrowseKind::Trending, t("browse.trending").to_string()), (BrowseKind::Popular, t("browse.popular").to_string())];
    if kind == MediaKind::Anime {
        tabs.push((BrowseKind::Season, t("browse.season").to_string()));
    }
    tabs.push((BrowseKind::TopRated, t("browse.top").to_string()));

    view! {
        <div class="pb-12">
            <PageHeader title=title>
                <div class="relative w-72">
                    <Icon name="search" class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint"/>
                    <input
                        class=format!("{INPUT} pl-9")
                        placeholder=t("browse.search")
                        prop:value=move || query.get()
                        on:input=move |e| {
                            let v = event_target_value(&e);
                            query.set(v.clone());
                            set_timeout(move || if query.get_untracked() == v { debounced.set(v) }, Duration::from_millis(350));
                        }
                    />
                </div>
            </PageHeader>
            <div class="px-10">
                <Show when=move || debounced.get().trim().is_empty()>
                    <div class="mb-6"><Tabs options=tabs.clone() value=mode/></div>
                </Show>
                {move || {
                    if items.get().is_empty() {
                        if let Some(e) = error.get() {
                            return view! { <ErrorBox message=e retry=Callback::new(move |_| load(true))/> }.into_any();
                        }
                        if loading.get() {
                            return view! { <SkeletonGrid count=18/> }.into_any();
                        }
                        let q = debounced.get();
                        if !q.trim().is_empty() {
                            return view! { <Empty message=format!("No results for \u{201c}{}\u{201d}. Try a shorter title or another spelling.", q.trim())/> }.into_any();
                        }
                    }
                    view! { <MediaGrid items=items.get()/> }.into_any()
                }}
                <Show when=move || debounced.get().trim().is_empty() && !items.get().is_empty()>
                    {move || error.get().map(|e| view! { <p class="mt-8 text-center text-sm text-danger">{format!("Couldn't load more: {e}")}</p> })}
                    <div class="mt-10 flex justify-center">
                        <button class=BTN disabled=move || loading.get() on:click=move |_| {
                            page.update(|p| *p += 1);
                            load(false);
                        }>
                            <Show when=move || loading.get() fallback=|| t("browse.more")><Spinner class="h-4 w-4"/></Show>
                        </button>
                    </div>
                </Show>
            </div>
        </div>
    }
}
