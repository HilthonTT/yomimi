use std::time::Duration;

use leptos::prelude::*;
use yomimi_core::{Browse as BrowseKind, MEDIA_PAGE_SIZE, MediaKind, MediaSummary};

use crate::components::card::MediaGrid;
use crate::components::icons::Icon;
use crate::components::ui::{BTN, Empty, ErrorBox, INPUT, PageHeader, SkeletonGrid, Spinner, Tabs};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::nav::Nav;

/// What a browse page shows. Lives as long as the app, so going back finds it as it was.
#[derive(Clone, Copy)]
struct BrowseState {
    mode: RwSignal<BrowseKind>,
    query: RwSignal<String>,
    debounced: RwSignal<String>,
    items: RwSignal<Vec<MediaSummary>>,
    page: RwSignal<u32>,
    /// Whether there may be another page.
    more: RwSignal<bool>,
}

impl BrowseState {
    fn new() -> Self {
        Self {
            mode: RwSignal::new(BrowseKind::Trending),
            query: RwSignal::new(String::new()),
            debounced: RwSignal::new(String::new()),
            items: RwSignal::new(vec![]),
            page: RwSignal::new(1),
            more: RwSignal::new(false),
        }
    }

    fn reset(&self) {
        self.mode.set(BrowseKind::Trending);
        self.query.set(String::new());
        self.debounced.set(String::new());
        self.items.set(vec![]);
        self.page.set(1);
        self.more.set(false);
    }
}

#[derive(Clone, Copy)]
pub struct BrowseStates {
    anime: BrowseState,
    manga: BrowseState,
}

impl BrowseStates {
    pub fn new() -> Self {
        Self {
            anime: BrowseState::new(),
            manga: BrowseState::new(),
        }
    }
}

#[component]
pub fn Browse(kind: MediaKind) -> impl IntoView {
    let states = expect_context::<BrowseStates>();
    let (state, path) = match kind {
        MediaKind::Anime => (states.anime, "/anime"),
        MediaKind::Manga => (states.manga, "/manga"),
    };
    let BrowseState {
        mode,
        query,
        debounced,
        items,
        page,
        more,
    } = state;
    let mut restored = false;
    if expect_context::<Nav>().returning(path) {
        let typed = query.get_untracked();
        restored = typed == debounced.get_untracked() && !items.with_untracked(|i| i.is_empty());
        debounced.set(typed);
    } else {
        state.reset();
    }
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let seq = StoredValue::new(0u32);

    let load = move |reset: bool| {
        let n = seq.get_value() + 1;
        seq.set_value(n);
        let q = debounced.get_untracked();
        let m = mode.get_untracked();
        let p = if reset { 1 } else { page.get_untracked() + 1 };
        if reset {
            items.set(vec![]);
        }
        loading.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            let r = if q.trim().is_empty() {
                ipc::browse(kind, m, p).await
            } else {
                ipc::search_media(kind, &q, p).await
            };
            if seq.try_get_value() != Some(n) {
                return;
            }
            loading.set(false);
            match r {
                Ok(v) => {
                    page.set(p);
                    more.set(v.len() >= MEDIA_PAGE_SIZE);
                    items.update(|all| {
                        for item in v {
                            if !all.iter().any(|x| x.id == item.id) {
                                all.push(item);
                            }
                        }
                    });
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };

    Effect::new(move |previous: Option<()>| {
        mode.track();
        debounced.track();
        if previous.is_some() || !restored {
            load(true);
        }
    });

    let title = if kind == MediaKind::Anime {
        t("nav.anime")
    } else {
        t("nav.manga")
    };
    let mut tabs = vec![
        (BrowseKind::Trending, t("browse.trending").to_string()),
        (BrowseKind::Popular, t("browse.popular").to_string()),
    ];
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
                            return view! { <Empty message=tf("browse.no_results", &[q.trim()])/> }.into_any();
                        }
                    }
                    view! { <MediaGrid items=items.get()/> }.into_any()
                }}
                <Show when=move || more.get() && !items.get().is_empty()>
                    {move || error.get().map(|e| view! { <p class="mt-8 text-center text-sm text-danger">{tf("browse.more_failed", &[&e])}</p> })}
                    <div class="mt-10 flex justify-center">
                        <button class=BTN disabled=move || loading.get() on:click=move |_| load(false)>
                            <Show when=move || loading.get() fallback=|| t("browse.more")><Spinner class="h-4 w-4"/></Show>
                        </button>
                    </div>
                </Show>
            </div>
        </div>
    }
}
