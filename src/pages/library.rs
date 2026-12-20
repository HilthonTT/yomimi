use leptos::prelude::*;
use yomimi_core::{ListStatus, MediaKind};

use crate::app::LibraryVersion;
use crate::components::card::EntryGrid;
use crate::components::ui::{Empty, ErrorBox, PageHeader, SkeletonGrid, Tabs};
use crate::i18n::{status_key, t, tf};
use crate::ipc;
use crate::nav::Nav;

/// What the Library page shows. Lives as long as the app, so going back finds it as it was.
#[derive(Clone, Copy)]
pub struct LibraryFilters {
    kind: RwSignal<Option<MediaKind>>,
    status: RwSignal<Option<ListStatus>>,
    custom: RwSignal<Option<String>>,
}

impl LibraryFilters {
    pub fn new() -> Self {
        Self { kind: RwSignal::new(None), status: RwSignal::new(None), custom: RwSignal::new(None) }
    }

    fn reset(&self) {
        self.kind.set(None);
        self.status.set(None);
        self.custom.set(None);
    }
}

#[component]
pub fn Library() -> impl IntoView {
    let version = expect_context::<LibraryVersion>().0;
    let filters = expect_context::<LibraryFilters>();
    if !expect_context::<Nav>().returning("/library") {
        filters.reset();
    }
    let LibraryFilters { kind, status, custom } = filters;
    let data = LocalResource::new(move || {
        version.track();
        ipc::get_library(kind.get())
    });
    let lists = LocalResource::new(move || {
        version.track();
        ipc::custom_lists(kind.get())
    });

    let kinds = vec![
        (None, t("library.all").to_string()),
        (Some(MediaKind::Anime), t("nav.anime").to_string()),
        (Some(MediaKind::Manga), t("nav.manga").to_string()),
    ];

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.library")>
                <Tabs options=kinds value=kind/>
                <leptos_router::components::A href="/stats" attr:class=crate::components::ui::BTN_GHOST>
                    <crate::components::icons::Icon name="chart" class="h-4 w-4"/>{t("stats.title")}
                </leptos_router::components::A>
            </PageHeader>
            <div class="px-10">
                {move || match data.get() {
                    None => view! { <SkeletonGrid/> }.into_any(),
                    Some(Err(e)) => view! { <ErrorBox message=tf("library.load_failed", &[&e]) retry=Callback::new(move |_| data.refetch())/> }.into_any(),
                    Some(Ok(all)) if all.is_empty() => view! { <Empty message=t("library.empty")/> }.into_any(),
                    Some(Ok(all)) => {
                        let counts: Vec<(ListStatus, usize)> = ListStatus::ALL
                            .iter()
                            .map(|s| (*s, all.iter().filter(|e| e.status == *s).count()))
                            .filter(|(_, n)| *n > 0)
                            .collect();
                        let total = all.len();
                        if status.get_untracked().is_some_and(|s| !counts.iter().any(|(c, _)| *c == s)) {
                            status.set(None);
                        }
                        let mut named: Vec<(String, Vec<i64>)> = Vec::new();
                        let loaded = lists.get().and_then(|r| r.ok());
                        let lists_known = loaded.is_some();
                        for l in loaded.unwrap_or_default() {
                            match named.iter_mut().find(|(n, _)| *n == l.name) {
                                Some((_, ids)) => ids.extend(l.media_ids),
                                None => named.push((l.name, l.media_ids)),
                            }
                        }
                        if lists_known && custom.get_untracked().is_some_and(|c| !named.iter().any(|(n, _)| *n == c)) {
                            custom.set(None);
                        }
                        let in_list = custom.get().and_then(|c| named.iter().find(|(n, _)| *n == c).map(|(_, ids)| ids.clone()));
                        let shown: Vec<_> = all
                            .into_iter()
                            .filter(|e| status.get().is_none_or(|s| s == e.status))
                            .filter(|e| in_list.as_ref().is_none_or(|ids| ids.contains(&e.media.id)))
                            .collect();
                        view! {
                            <div class="mb-6 flex flex-wrap gap-2">
                                <Chip label=format!("{} · {total}", t("library.all")) active=Signal::derive(move || status.get().is_none()) on_click=Callback::new(move |_| status.set(None))/>
                                {counts.into_iter().map(|(s, n)| view! {
                                    <Chip label=format!("{} · {n}", t(status_key(s))) active=Signal::derive(move || status.get() == Some(s)) on_click=Callback::new(move |_| status.set(Some(s)))/>
                                }).collect_view()}
                            </div>
                            {(!named.is_empty()).then(|| view! {
                                <div class="-mt-3 mb-6 flex flex-wrap items-center gap-2">
                                    <span class="mr-1 text-xs font-medium uppercase tracking-wider text-faint">{t("library.custom_lists")}</span>
                                    {named.into_iter().map(|(name, ids)| {
                                        let key = name.clone();
                                        let pick = name.clone();
                                        view! {
                                            <Chip label=format!("{name} · {}", ids.len()) active=Signal::derive(move || custom.get().as_deref() == Some(key.as_str())) on_click=Callback::new(move |_| custom.update(|c| *c = if c.as_deref() == Some(pick.as_str()) { None } else { Some(pick.clone()) }))/>
                                        }
                                    }).collect_view()}
                                </div>
                            })}
                            {if shown.is_empty() {
                                view! { <Empty message=t("library.nothing_here")/> }.into_any()
                            } else {
                                view! { <EntryGrid items=shown/> }.into_any()
                            }}
                        }
                        .into_any()
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn Chip(label: String, active: Signal<bool>, on_click: Callback<()>) -> impl IntoView {
    view! {
        <button
            class=move || if active.get() {
                "rounded-pill bg-accent-bg px-3.5 py-1.5 text-sm text-accent-fg"
            } else {
                "rounded-pill bg-surface px-3.5 py-1.5 text-sm text-muted transition-colors duration-150 hover:bg-raised hover:text-text"
            }
            on:click=move |_| on_click.run(())
        >{label}</button>
    }
}
