use leptos::prelude::*;
use yomimi_core::{ListStatus, MediaKind};

use crate::app::LibraryVersion;
use crate::components::card::EntryGrid;
use crate::components::ui::{Empty, ErrorBox, PageHeader, SkeletonGrid, Tabs};
use crate::i18n::{status_key, t, tf};
use crate::ipc;

#[component]
pub fn Library() -> impl IntoView {
    let version = expect_context::<LibraryVersion>().0;
    let kind = RwSignal::new(None::<MediaKind>);
    let status = RwSignal::new(None);
    let data = LocalResource::new(move || {
        version.track();
        ipc::get_library(kind.get())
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
                        let shown: Vec<_> = all.into_iter().filter(|e| status.get().is_none_or(|s| s == e.status)).collect();
                        view! {
                            <div class="mb-6 flex flex-wrap gap-2">
                                <Chip label=format!("{} · {total}", t("library.all")) active=Signal::derive(move || status.get().is_none()) on_click=Callback::new(move |_| status.set(None))/>
                                {counts.into_iter().map(|(s, n)| view! {
                                    <Chip label=format!("{} · {n}", t(status_key(s))) active=Signal::derive(move || status.get() == Some(s)) on_click=Callback::new(move |_| status.set(Some(s)))/>
                                }).collect_view()}
                            </div>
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
