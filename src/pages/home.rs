use leptos::prelude::*;
use yomimi_core::{Browse, ListStatus, MediaKind};

use crate::app::LibraryVersion;
use crate::components::card::{MediaCard, Shelf, entry_progress, entry_subtitle};
use crate::components::ui::Spinner;
use crate::i18n::{t, tf};
use crate::ipc;

#[component]
pub fn Home() -> impl IntoView {
    let version = expect_context::<LibraryVersion>().0;
    let library = LocalResource::new(move || {
        version.track();
        ipc::get_library(None)
    });
    let trending_anime = LocalResource::new(|| ipc::browse(MediaKind::Anime, Browse::Trending, 1));
    let trending_manga = LocalResource::new(|| ipc::browse(MediaKind::Manga, Browse::Trending, 1));
    let season = LocalResource::new(|| ipc::browse(MediaKind::Anime, Browse::Season, 1));

    let continue_row = move |kind: MediaKind, title: &'static str| {
        move || {
            let entries: Vec<_> = library
                .get()
                .and_then(|r| r.ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|e| {
                    e.media.kind == kind
                        && matches!(e.status, ListStatus::Current | ListStatus::Repeating)
                })
                .take(20)
                .collect();
            (!entries.is_empty()).then(|| {
                view! {
                    <Shelf title=t(title).to_string()>
                        {entries
                            .into_iter()
                            .map(|e| {
                                let p = entry_progress(&e).unwrap_or(0.0);
                                let sub = entry_subtitle(&e);
                                view! { <MediaCard media=e.media progress=p subtitle=sub/> }
                            })
                            .collect_view()}
                    </Shelf>
                }
            })
        }
    };

    let remote_row = move |res: LocalResource<Result<Vec<yomimi_core::MediaSummary>, String>>,
                           title: &'static str| {
        move || {
            match res.get() {
            None => view! {
                <section class="mb-10 px-10">
                    <h2 class="mb-4 text-lg font-semibold tracking-tight">{t(title)}</h2>
                    <div class="flex gap-5">{(0..7).map(|_| view! { <div class="skeleton aspect-[2/3] w-[150px] shrink-0 rounded-card"></div> }).collect_view()}</div>
                </section>
            }
            .into_any(),
            Some(Err(_)) => ().into_any(),
            Some(Ok(items)) => view! {
                <Shelf title=t(title).to_string()>
                    {items.into_iter().map(|m| view! { <MediaCard media=m/> }).collect_view()}
                </Shelf>
            }
            .into_any(),
        }
        }
    };

    let hero = move || {
        trending_anime.get().and_then(|r| r.ok()).and_then(|v| v.into_iter().find(|m| m.banner.is_some())).map(|m| {
            let href = format!("/media/{}", m.id);
            let meta = [
                m.format.as_deref().map(crate::util::fmt_format),
                m.year.map(|y| y.to_string()),
                m.episodes.map(|e| tf("dl.episodes", &[&e.to_string()])),
                m.score.map(|s| format!("★ {s}%")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("  ·  ");
            view! {
                <div class="relative mb-10 h-[340px] overflow-hidden">
                    <img src=m.banner.clone().unwrap_or_default() class="banner-fade absolute inset-0 h-full w-full object-cover opacity-60"/>
                    <div class="absolute inset-0 bg-gradient-to-r from-bg via-bg/60 to-transparent"></div>
                    <div class="relative flex h-full max-w-2xl flex-col justify-end gap-3 px-10 pb-10">
                        <span class="text-xs font-semibold uppercase tracking-widest text-accent-fg">{t("browse.trending")}</span>
                        <h1 class="line-clamp-2 text-4xl font-bold tracking-tight">{m.title.display()}</h1>
                        <p class="text-sm text-muted">{meta}</p>
                        <a href=href class="mt-2 inline-flex w-fit items-center gap-2 rounded-pill bg-accent px-5 py-2 text-sm font-semibold text-white transition-colors duration-150 hover:bg-accent-hi">
                            {t("home.details")}
                        </a>
                    </div>
                </div>
            }
        })
    };

    view! {
        <div class="pb-10">
            {move || if trending_anime.get().is_none() {
                view! { <div class="grid h-[340px] place-items-center"><Spinner/></div> }.into_any()
            } else {
                hero().into_any()
            }}
            {continue_row(MediaKind::Anime, "home.continue_watching")}
            {continue_row(MediaKind::Manga, "home.continue_reading")}
            {remote_row(trending_anime, "home.trending_anime")}
            {remote_row(season, "home.this_season")}
            {remote_row(trending_manga, "home.trending_manga")}
            {move || {
                let failed = [trending_anime, season, trending_manga]
                    .into_iter()
                    .find_map(|r| r.get().and_then(|r| r.err()));
                failed.map(|e| view! {
                    <div class="mx-10 flex flex-wrap items-center gap-3 rounded-card bg-surface p-5">
                        <p class="min-w-0 flex-1 text-sm text-muted">{tf("home.trending_failed", &[&e])}</p>
                        <button class=crate::components::ui::BTN on:click=move |_| {
                            trending_anime.refetch();
                            season.refetch();
                            trending_manga.refetch();
                        }>{t("action.retry")}</button>
                    </div>
                })
            }}
        </div>
    }
}
