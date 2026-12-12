use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{LibraryEntry, MediaSummary};

use crate::i18n::tf;
use crate::util::fmt_num;

/// Cover-first 2:3 poster with the title below the art.
#[component]
pub fn MediaCard(
    media: MediaSummary,
    #[prop(optional)] progress: Option<f32>,
    #[prop(optional, into)] subtitle: Option<String>,
) -> impl IntoView {
    let navigate = use_navigate();
    let id = media.id;
    let title = media.title.display();
    let cover = media.cover.clone().unwrap_or_default();
    let color = media.color.clone().unwrap_or_else(|| "#212225".into());
    let sub = subtitle.unwrap_or_else(|| {
        [media.format.as_deref().map(crate::util::fmt_format), media.year.map(|y| y.to_string())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    });
    view! {
        <button
            class="group flex w-full flex-col gap-2 text-left focus:outline-none"
            on:click=move |_| navigate(&format!("/media/{id}"), Default::default())
        >
            <div
                class="relative aspect-[2/3] w-full overflow-hidden rounded-card bg-raised ring-0 ring-accent transition duration-150 ease-out group-hover:scale-[1.03] group-focus-visible:ring-2"
                style=format!("background-color:{color}")
            >
                <img src=cover class="h-full w-full object-cover" loading="lazy" alt=""/>
                {media.score.map(|s| view! {
                    <span class="absolute top-2 right-2 rounded-md bg-black/60 px-1.5 py-0.5 text-[11px] font-medium text-white backdrop-blur-sm">{format!("{s}%")}</span>
                })}
                {progress.map(|p| view! {
                    <div class="absolute inset-x-0 bottom-0 h-1 bg-black/40">
                        <div class="h-full bg-accent" style=format!("width:{}%", (p.clamp(0.0, 1.0) * 100.0))></div>
                    </div>
                })}
            </div>
            <div class="min-w-0 px-0.5">
                <p class="line-clamp-2 text-sm leading-snug text-muted transition-colors duration-150 group-hover:text-text">{title}</p>
                <p class="mt-0.5 truncate text-xs text-faint">{sub}</p>
            </div>
        </button>
    }
}

pub fn entry_progress(e: &LibraryEntry) -> Option<f32> {
    let total = e.media.total_units()?;
    (total > 0).then(|| (e.progress / total as f64) as f32)
}

pub fn entry_subtitle(e: &LibraryEntry) -> String {
    let anime = e.media.kind == yomimi_core::MediaKind::Anime;
    let progress = fmt_num(e.progress);
    match e.media.total_units() {
        Some(total) => tf(if anime { "card.ep_of" } else { "card.ch_of" }, &[&progress, &total.to_string()]),
        None => tf(if anime { "card.ep" } else { "card.ch" }, &[&progress]),
    }
}

#[component]
pub fn MediaGrid(items: Vec<MediaSummary>) -> impl IntoView {
    view! {
        <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-7">
            {items.into_iter().map(|m| view! { <MediaCard media=m/> }).collect_view()}
        </div>
    }
}

#[component]
pub fn EntryGrid(items: Vec<LibraryEntry>) -> impl IntoView {
    view! {
        <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-7">
            {items
                .into_iter()
                .map(|e| {
                    let p = entry_progress(&e);
                    let sub = entry_subtitle(&e);
                    match p {
                        Some(p) => view! { <MediaCard media=e.media progress=p subtitle=sub/> }.into_any(),
                        None => view! { <MediaCard media=e.media subtitle=sub/> }.into_any(),
                    }
                })
                .collect_view()}
        </div>
    }
}

/// A horizontally scrolling row of cards.
#[component]
pub fn Shelf(title: String, children: Children) -> impl IntoView {
    view! {
        <section class="mb-10">
            <h2 class="mb-4 px-10 text-lg font-semibold tracking-tight">{title}</h2>
            <div class="no-scrollbar flex gap-5 overflow-x-auto px-10 pb-2 [&>*]:w-[150px] [&>*]:shrink-0">
                {children()}
            </div>
        </section>
    }
}
