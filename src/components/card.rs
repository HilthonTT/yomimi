use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{LibraryEntry, MediaSummary};

use crate::components::icons::Icon;
use crate::i18n::{t, tf};
use crate::nav::Nav;
use crate::util::{cover_of, fmt_num};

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
    let cover = cover_of(&media);
    let color = media.color.clone().unwrap_or_else(|| "#212225".into());
    let sub = subtitle.unwrap_or_else(|| {
        [
            media.format.as_deref().map(crate::util::fmt_format),
            media.year.map(|y| y.to_string()),
        ]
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
    (total > 0).then_some((e.progress / total as f64) as f32)
}

pub fn entry_subtitle(e: &LibraryEntry) -> String {
    let anime = e.media.kind == yomimi_core::MediaKind::Anime;
    let progress = fmt_num(e.progress);
    match e.media.total_units() {
        Some(total) => tf(
            if anime { "card.ep_of" } else { "card.ch_of" },
            &[&progress, &total.to_string()],
        ),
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

const SHELF_ARROW: &str = "grid h-7 w-7 place-items-center rounded-full bg-raised text-muted transition-colors duration-150 hover:bg-hover hover:text-text disabled:pointer-events-none disabled:opacity-40";

/// A horizontally scrolling row of cards, with arrows for people without a horizontal wheel.
#[component]
pub fn Shelf(title: String, children: Children) -> impl IntoView {
    let row = NodeRef::<leptos::html::Div>::new();
    let nav = expect_context::<Nav>();
    let path = leptos_router::hooks::use_location()
        .pathname
        .get_untracked();
    let key = StoredValue::new((path, title.clone()));
    let can_left = RwSignal::new(false);
    let can_right = RwSignal::new(false);
    let measure = move || {
        let Some(el) = row.try_get_untracked().flatten() else {
            return;
        };
        let left = el.scroll_left();
        // Fractional display scaling can leave the end a pixel short.
        let room = el.scroll_width() - el.client_width() - left;
        can_left.maybe_update(|v| std::mem::replace(v, left > 1) != (left > 1));
        can_right.maybe_update(|v| std::mem::replace(v, room > 1) != (room > 1));
    };
    Effect::new(move |_| {
        if row.get().is_some() {
            request_animation_frame(move || {
                if let Some(el) = row.try_get_untracked().flatten()
                    && let Some(left) = key.try_get_value().and_then(|k| nav.row(&k))
                {
                    el.set_scroll_left(left);
                }
                measure();
            });
        }
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| measure());
    on_cleanup(move || resize.remove());

    let scroll = move |direction: f64| {
        let Some(el) = row.get_untracked() else {
            return;
        };
        let opts = web_sys::ScrollToOptions::new();
        opts.set_left(direction * f64::from(el.client_width()) * 0.8);
        opts.set_behavior(web_sys::ScrollBehavior::Smooth);
        el.scroll_by_with_scroll_to_options(&opts);
    };

    view! {
        <section class="mb-10">
            <div class="mb-4 flex items-center justify-between gap-4 px-10">
                <h2 class="text-lg font-semibold tracking-tight">{title}</h2>
                <Show when=move || can_left.get() || can_right.get()>
                    <div class="flex shrink-0 gap-2">
                        <button class=SHELF_ARROW title=t("shelf.left") aria-label=t("shelf.left") disabled=move || !can_left.get() on:click=move |_| scroll(-1.0)>
                            <Icon name="left" class="h-4 w-4"/>
                        </button>
                        <button class=SHELF_ARROW title=t("shelf.right") aria-label=t("shelf.right") disabled=move || !can_right.get() on:click=move |_| scroll(1.0)>
                            <Icon name="right" class="h-4 w-4"/>
                        </button>
                    </div>
                </Show>
            </div>
            <div node_ref=row on:scroll=move |_| {
                measure();
                if let Some(el) = row.get_untracked() {
                    nav.remember_row(key.get_value(), el.scroll_left());
                }
            } class="no-scrollbar flex gap-5 overflow-x-auto px-10 pb-2 [&>*]:w-[150px] [&>*]:shrink-0">
                {children()}
            </div>
        </section>
    }
}
