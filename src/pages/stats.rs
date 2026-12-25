use leptos::prelude::*;
use leptos_router::components::A;
use yomimi_core::{KindStats, LibraryStats, MediaKind};

use crate::app::LibraryVersion;
use crate::components::icons::Icon;
use crate::components::ui::{BTN_GHOST, Empty, ErrorBox, PageHeader, Spinner};
use crate::i18n::{status_label, t, tf};
use crate::ipc;
use crate::util::fmt_num;

fn fmt_minutes(minutes: f64) -> String {
    let hours = (minutes / 60.0).round() as i64;
    if hours >= 48 {
        tf(
            "stats.days_hours",
            &[&(hours / 24).to_string(), &(hours % 24).to_string()],
        )
    } else {
        tf("stats.hours", &[&hours.to_string()])
    }
}

#[component]
fn Tile(
    #[prop(into)] label: String,
    #[prop(into)] value: String,
    #[prop(optional, into)] hint: Option<String>,
) -> impl IntoView {
    view! {
        <div class="rounded-2xl bg-surface px-5 py-4">
            <p class="text-xs text-muted">{label}</p>
            <p class="mt-1 text-2xl font-semibold tabular-nums tracking-tight">{value}</p>
            {hint.map(|h| view! { <p class="mt-0.5 text-xs text-faint">{h}</p> })}
        </div>
    }
}

#[component]
fn BarList(#[prop(into)] title: String, rows: Vec<(String, u32)>) -> impl IntoView {
    let max = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1) as f64;
    view! {
        <section class="rounded-2xl bg-surface p-5">
            <h3 class="mb-4 text-sm font-semibold">{title}</h3>
            <div class="flex flex-col gap-2.5">
                {rows.into_iter().map(|(label, n)| {
                    let width = format!("width: max(4px, {:.1}%)", n as f64 / max * 100.0);
                    view! {
                        <div class="grid grid-cols-[8rem_1fr_2.5rem] items-center gap-3 text-sm" title=format!("{label}: {n}")>
                            <span class="truncate text-muted">{label.clone()}</span>
                            <div class="h-2 rounded-full bg-raised">
                                <div class="h-2 rounded-full bg-accent" style=width></div>
                            </div>
                            <span class="text-right tabular-nums">{n}</span>
                        </div>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

#[component]
fn Scores(scores: [u32; 10]) -> impl IntoView {
    let max = scores.iter().copied().max().unwrap_or(1).max(1) as f64;
    view! {
        <section class="rounded-2xl bg-surface p-5">
            <h3 class="mb-4 text-sm font-semibold">{t("stats.scores")}</h3>
            <div class="flex h-36 items-end gap-1.5">
                {scores.into_iter().enumerate().map(|(i, n)| {
                    let height = if n == 0 { "height: 0".to_string() } else { format!("height: max(3px, {:.1}%)", n as f64 / max * 100.0) };
                    view! {
                        <div class="group flex h-full flex-1 flex-col items-center justify-end gap-1" title=tf("stats.score_bar", &[&(i + 1).to_string(), &n.to_string()])>
                            <span class="text-[11px] tabular-nums text-faint opacity-0 transition-opacity group-hover:opacity-100">{n}</span>
                            <div class="w-full rounded-t bg-accent transition-colors group-hover:bg-accent-hi" style=height></div>
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="mt-1.5 flex gap-1.5 border-t border-raised pt-1.5">
                {(1..=10).map(|i| view! { <span class="flex-1 text-center text-[11px] tabular-nums text-faint">{i}</span> }).collect_view()}
            </div>
        </section>
    }
}

fn kind_section(kind: MediaKind, k: KindStats) -> impl IntoView {
    let anime = kind == MediaKind::Anime;
    let statuses: Vec<(String, u32)> = k
        .by_status
        .iter()
        .map(|(s, n)| (status_label(*s, kind).to_string(), *n))
        .collect();
    let scored = k.scores.iter().any(|n| *n > 0);
    view! {
        <section class="flex flex-col gap-4">
            <h2 class="text-lg font-semibold tracking-tight">{if anime { t("nav.anime") } else { t("nav.manga") }}</h2>
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                <Tile label=t("stats.titles") value=k.titles.to_string()/>
                <Tile label=if anime { t("stats.episodes") } else { t("stats.chapters") } value=fmt_num(k.units.floor())/>
                {anime.then(|| view! { <Tile label=t("stats.time") value=fmt_minutes(k.minutes) hint=t("stats.time_hint")/> })}
                <Tile label=t("stats.mean_score") value=k.mean_score.map_or("—".into(), |s| format!("{s:.1}"))/>
            </div>
            <div class="grid gap-4 lg:grid-cols-2">
                <BarList title=t("stats.by_status") rows=statuses/>
                {scored.then(|| view! { <Scores scores=k.scores/> })}
            </div>
        </section>
    }
}

#[component]
pub fn Stats() -> impl IntoView {
    let version = expect_context::<LibraryVersion>().0;
    let data = LocalResource::new(move || {
        version.track();
        ipc::library_stats()
    });
    view! {
        <div class="pb-16">
            <PageHeader title=t("stats.title") width="max-w-6xl">
                <A href="/library" attr:class=BTN_GHOST><Icon name="library" class="h-4 w-4"/>{t("nav.library")}</A>
            </PageHeader>
            <div class="max-w-6xl px-10">
                {move || match data.get() {
                    None => view! { <div class="flex items-center gap-3 py-8 text-sm text-muted"><Spinner class="h-4 w-4"/></div> }.into_any(),
                    Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| data.refetch())/> }.into_any(),
                    Some(Ok(s)) if s.anime.titles + s.manga.titles == 0 => view! { <Empty message=t("stats.empty")/> }.into_any(),
                    Some(Ok(LibraryStats { anime, manga, genres, formats })) => view! {
                        <div class="flex flex-col gap-10">
                            {(anime.titles > 0).then(|| kind_section(MediaKind::Anime, anime))}
                            {(manga.titles > 0).then(|| kind_section(MediaKind::Manga, manga))}
                            <div class="grid gap-4 lg:grid-cols-2">
                                {(!genres.is_empty()).then(|| view! { <BarList title=t("stats.genres") rows=genres/> })}
                                {(!formats.is_empty()).then(|| view! { <BarList title=t("stats.formats") rows=formats.into_iter().map(|(f, n)| (crate::util::fmt_format(&f), n)).collect()/> })}
                            </div>
                        </div>
                    }.into_any(),
                }}
            </div>
        </div>
    }
}
