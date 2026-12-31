use std::collections::{BTreeMap, HashSet};

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{AiringEpisode, AutoRule, AutoRuleView, MediaKind, MediaSummary};

use crate::app::LibraryVersion;
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{
    BTN, BTN_GHOST, BTN_PRIMARY, Empty, ErrorBox, INPUT, Loading, PageHeader, SELECT, Spinner,
    Tabs, Toggle,
};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::pages::settings::{setting, update_settings};
use crate::util::{ago, cover_of, fmt_num};

#[derive(Clone, Copy, PartialEq)]
enum View {
    Calendar,
    Chapters,
    Auto,
}

thread_local! {
    /// The view last open, so coming back from a chapter or a title returns to it.
    static LAST_VIEW: std::cell::Cell<View> = const { std::cell::Cell::new(View::Calendar) };
}

fn local_midnight(offset_days: i32) -> i64 {
    let d = js_sys::Date::new_0();
    d.set_hours(0);
    d.set_minutes(0);
    d.set_seconds(0);
    d.set_milliseconds(0);
    d.set_date((d.get_date() as i32 + offset_days) as u32);
    (d.get_time() / 1000.0) as i64
}

pub fn day_label(ts: i64) -> String {
    let d = js_sys::Date::new(&((ts * 1000) as f64).into());
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &"weekday".into(), &"long".into());
    let _ = js_sys::Reflect::set(&opts, &"month".into(), &"short".into());
    let _ = js_sys::Reflect::set(&opts, &"day".into(), &"numeric".into());
    d.to_locale_date_string(&crate::i18n::locale(), &opts)
        .into()
}

pub fn clock(ts: i64) -> String {
    let d = js_sys::Date::new(&((ts * 1000) as f64).into());
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

#[component]
pub fn Schedule() -> impl IntoView {
    let view = RwSignal::new(LAST_VIEW.get());
    Effect::new(move |_| LAST_VIEW.set(view.get()));
    let views = vec![
        (View::Calendar, t("schedule.calendar").to_string()),
        (View::Chapters, t("chapters.title").to_string()),
        (View::Auto, t("schedule.auto_download").to_string()),
    ];
    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.schedule")>
                <Tabs options=views value=view/>
            </PageHeader>
            <div class="px-10">
                {move || match view.get() {
                    View::Calendar => view! { <Calendar/> }.into_any(),
                    View::Chapters => view! { <crate::pages::chapters::NewChapters/> }.into_any(),
                    View::Auto => view! { <AutoDownload/> }.into_any(),
                }}
            </div>
        </div>
    }
}

#[component]
fn Calendar() -> impl IntoView {
    let navigate = use_navigate();
    let library_version = expect_context::<LibraryVersion>().0;
    let mine_only = RwSignal::new(false);
    let behind = LocalResource::new(move || {
        library_version.track();
        ipc::behind_list()
    });
    let library = LocalResource::new(move || {
        library_version.track();
        ipc::get_library(Some(MediaKind::Anime))
    });
    let from = local_midnight(-1);
    let to = local_midnight(7);
    let schedule = LocalResource::new(move || ipc::airing_schedule(from, to));
    let today = local_midnight(0);
    let toast = toasts();
    // The episodes of the person's own shows that are still to come.
    let export = move |_| {
        let mine: HashSet<i64> = library
            .get_untracked()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.media.id)
            .collect();
        let now = (js_sys::Date::now() / 1000.0) as i64;
        let episodes: Vec<AiringEpisode> = schedule
            .get_untracked()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.airing_at > now && mine.contains(&a.media.id))
            .collect();
        if episodes.is_empty() {
            toast.info(t("schedule.export_empty"));
            return;
        }
        let content = yomimi_core::calendar_file(&episodes, now, |a| {
            tf(
                "schedule.show_episode",
                &[&a.media.title.display(), &a.episode.to_string()],
            )
        });
        leptos::task::spawn_local(async move {
            match ipc::save_calendar(&content).await {
                Ok(Some(path)) => toast.info(tf("settings.saved_to", &[&path])),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };

    let open = {
        let navigate = navigate.clone();
        move |id: i64| navigate(&format!("/media/{id}"), Default::default())
    };

    view! {
        {
            let open = open.clone();
            move || behind.get().and_then(|r| r.ok()).filter(|b| !b.is_empty()).map(|items| {
                let open = open.clone();
                view! {
                    <section class="mb-10">
                        <h2 class="mb-1 text-lg font-semibold tracking-tight">{t("schedule.catch_up")}</h2>
                        <p class="mb-4 text-sm text-muted">{t("schedule.catch_up_hint")}</p>
                        <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-2">
                            {items.into_iter().map(|b| {
                                let open = open.clone();
                                let id = b.media.id;
                                let left = b.latest_aired - b.progress.floor() as i64;
                                view! {
                                    <button class="flex items-center gap-3 rounded-xl bg-surface px-3 py-2.5 text-left transition-colors duration-150 hover:bg-raised" on:click=move |_| open(id)>
                                        <img src=cover_of(&b.media) class="h-14 w-10 shrink-0 rounded-md bg-raised object-cover" loading="lazy"/>
                                        <div class="min-w-0 flex-1">
                                            <p class="truncate text-sm font-medium">{b.media.title.display()}</p>
                                            <p class="mt-0.5 text-xs text-faint">{tf("schedule.watched_aired", &[&fmt_num(b.progress), &b.latest_aired.to_string()])}</p>
                                        </div>
                                        <span class="shrink-0 rounded-pill bg-accent-bg px-2.5 py-0.5 text-xs text-accent-fg">{tf("schedule.new_count", &[&left.to_string()])}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </section>
                }
            })
        }

        <div class="mb-4 flex items-center justify-between gap-4">
            <h2 class="text-lg font-semibold tracking-tight">{t("schedule.this_week")}</h2>
            <div class="flex items-center gap-4">
                <button class=BTN_GHOST title=t("schedule.export_hint") on:click=export>
                    <Icon name="calendar" class="h-4 w-4"/>{t("schedule.export")}
                </button>
                <label class="flex items-center gap-3 text-sm text-muted">
                    <Toggle value=mine_only.into() on_change=Callback::new(move |v| mine_only.set(v))/>
                    {t("schedule.only_mine")}
                </label>
            </div>
        </div>

        {move || match schedule.get() {
            None => view! { <Loading/> }.into_any(),
            Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| schedule.refetch())/> }.into_any(),
            Some(Ok(all)) => {
                let mine: HashSet<i64> = library.get().and_then(|r| r.ok()).unwrap_or_default().into_iter().map(|e| e.media.id).collect();
                let only = mine_only.get();
                let mut days: BTreeMap<i64, Vec<AiringEpisode>> = BTreeMap::new();
                for a in all.into_iter().filter(|a| !only || mine.contains(&a.media.id)) {
                    let mut day = from;
                    for i in 0..9 {
                        let next = local_midnight(i);
                        if a.airing_at >= next {
                            day = next;
                        }
                    }
                    days.entry(day).or_default().push(a);
                }
                if days.is_empty() {
                    return view! { <Empty message=t("schedule.empty")/> }.into_any();
                }
                let open = open.clone();
                view! {
                    <div class="flex flex-col gap-8">
                        {days.into_iter().map(|(day, eps)| {
                            let open = open.clone();
                            let mine = mine.clone();
                            let label = match day {
                                d if d == today => tf("schedule.today", &[&day_label(d)]),
                                d if d < today => tf("schedule.yesterday", &[&day_label(d)]),
                                d => day_label(d),
                            };
                            view! {
                                <section>
                                    <h3 class=if day == today { "mb-3 text-sm font-semibold text-accent-fg" } else { "mb-3 text-sm font-semibold text-muted" }>{label}</h3>
                                    <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-2">
                                        {eps.into_iter().map(|a| {
                                            let open = open.clone();
                                            let id = a.media.id;
                                            let in_list = mine.contains(&id);
                                            let aired = a.airing_at <= (js_sys::Date::now() / 1000.0) as i64;
                                            view! {
                                                <button class="flex items-center gap-3 rounded-xl bg-surface px-3 py-2 text-left transition-colors duration-150 hover:bg-raised" on:click=move |_| open(id)>
                                                    <span class=if aired { "w-11 shrink-0 text-xs tabular-nums text-faint" } else { "w-11 shrink-0 text-xs tabular-nums text-text" }>{clock(a.airing_at)}</span>
                                                    <img src=cover_of(&a.media) class="h-12 w-9 shrink-0 rounded-md bg-raised object-cover" loading="lazy"/>
                                                    <div class="min-w-0 flex-1">
                                                        <p class="truncate text-sm">{a.media.title.display()}</p>
                                                        <p class="text-xs text-faint">
                                                            {tf("schedule.episode", &[&a.episode.to_string()])}
                                                            {a.media.episodes.map(|n| format!(" / {n}"))}
                                                        </p>
                                                    </div>
                                                    {in_list.then(|| view! { <span class="h-2 w-2 shrink-0 rounded-full bg-accent" title=t("palette.library")></span> })}
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </section>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }
        }}
    }
}

#[component]
fn AutoDownload() -> impl IntoView {
    let toast = toasts();
    let version = RwSignal::new(0u32);
    ipc::on_event_scoped("auto-download-changed", move |_| {
        version.update(|v| *v += 1)
    });
    let rules = LocalResource::new(move || {
        version.track();
        ipc::auto_rules()
    });
    let history = LocalResource::new(move || {
        version.track();
        ipc::auto_history()
    });
    let sources = LocalResource::new(ipc::list_extensions);
    let adding = RwSignal::new(false);

    let enabled = setting(|s| s.auto_download_enabled);
    let notify_new = setting(|s| s.notifications.new_episodes);
    let notify_dl = setting(|s| s.notifications.auto_downloads);

    let check = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::check_airing_now().await {
                Ok(()) => toast.info(t("schedule.checking")),
                Err(e) => toast.error(e),
            }
        });
    };

    view! {
        <section class="mb-8 rounded-2xl bg-surface p-5 ring-1 ring-border">
            <div class="flex flex-wrap items-start justify-between gap-4">
                <div class="max-w-xl">
                    <h2 class="text-[15px] font-semibold">{t("schedule.auto_download")}</h2>
                    <p class="mt-1 text-xs text-muted">
                        {t("schedule.auto_hint")}
                    </p>
                </div>
                <button class=BTN on:click=check><Icon name="refresh" class="h-4 w-4"/>{t("schedule.check_now")}</button>
            </div>
            <div class="mt-4 flex flex-wrap gap-x-8 gap-y-3 border-t border-border pt-4 text-sm">
                <label class="flex items-center gap-3">
                    <Toggle value=enabled on_change=Callback::new(move |v| update_settings(move |s| s.auto_download_enabled = v))/>
                    {t("schedule.download_auto")}
                </label>
                <label class="flex items-center gap-3">
                    <Toggle value=notify_new on_change=Callback::new(move |v| update_settings(move |s| s.notifications.new_episodes = v))/>
                    {t("schedule.notify_new")}
                </label>
                <label class="flex items-center gap-3">
                    <Toggle value=notify_dl on_change=Callback::new(move |v| update_settings(move |s| s.notifications.auto_downloads = v))/>
                    {t("schedule.notify_dl")}
                </label>
            </div>
        </section>

        <div class="mb-4 flex items-center justify-between gap-4">
            <h2 class="text-lg font-semibold tracking-tight">{t("schedule.rules")}</h2>
            <button class=BTN on:click=move |_| adding.update(|a| *a = !*a)>
                {move || if adding.get() {
                    view! { <Icon name="x" class="h-4 w-4"/>{t("action.cancel")} }.into_any()
                } else {
                    view! { <Icon name="plus" class="h-4 w-4"/>{t("schedule.add_rule")} }.into_any()
                }}
            </button>
        </div>

        <Show when=move || adding.get()>
            <AddRule on_added=Callback::new(move |_| {
                adding.set(false);
                version.update(|v| *v += 1);
            })/>
        </Show>

        {move || match rules.get() {
            None => view! { <Loading/> }.into_any(),
            Some(Err(e)) => view! { <ErrorBox message=tf("schedule.rules_error", &[&e]) retry=Callback::new(move |_| version.update(|v| *v += 1))/> }.into_any(),
            Some(Ok(list)) if list.is_empty() => view! {
                <p class="rounded-card bg-surface p-6 text-sm text-muted">{t("schedule.no_rules")}</p>
            }.into_any(),
            Some(Ok(list)) => {
                let srcs: Vec<(String, String)> = sources.get().and_then(|r| r.ok()).unwrap_or_default()
                    .into_iter().filter(|s| s.kind == MediaKind::Anime).map(|s| (s.id, s.name)).collect();
                view! {
                    <div class="flex flex-col gap-2">
                        {list.into_iter().map(|r| view! {
                            <RuleRow view=r sources=srcs.clone() on_change=Callback::new(move |_| version.update(|v| *v += 1))/>
                        }).collect_view()}
                    </div>
                }.into_any()
            }
        }}

        {move || history.get().and_then(|r| r.ok()).filter(|h| !h.is_empty()).map(|items| {
            let names: BTreeMap<i64, String> = rules.get().and_then(|r| r.ok()).unwrap_or_default()
                .into_iter().filter_map(|r| r.media.map(|m| (m.id, m.title.display()))).collect();
            view! {
                <h2 class="mt-12 mb-4 text-lg font-semibold tracking-tight">{t("schedule.recent")}</h2>
                <div class="flex flex-col gap-0.5">
                    {items.into_iter().map(|h| {
                        let show = names.get(&h.media_id).cloned().unwrap_or_else(|| format!("#{}", h.media_id));
                        let failed = h.error.is_some();
                        view! {
                            <div class="flex items-center gap-4 rounded-xl px-4 py-2.5 hover:bg-surface">
                                <span class=if failed { "grid h-6 w-6 shrink-0 place-items-center text-danger" } else { "grid h-6 w-6 shrink-0 place-items-center text-success" }>
                                    <Icon name=if failed { "x" } else { "check" } class="h-4 w-4"/>
                                </span>
                                <div class="min-w-0 flex-1">
                                    <p class="truncate text-sm">{tf("schedule.show_episode", &[&show, &fmt_num(h.episode)])}</p>
                                    <p class="truncate text-xs text-faint">{h.error.clone().unwrap_or(h.title.clone())}</p>
                                </div>
                                <span class="shrink-0 text-xs text-faint">{ago(h.at)}</span>
                            </div>
                        }
                    }).collect_view()}
                </div>
            }
        })}
    }
}

fn split_words(s: &str) -> Vec<String> {
    s.split(',')
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

#[component]
fn RuleRow(
    view: AutoRuleView,
    sources: Vec<(String, String)>,
    on_change: Callback<()>,
) -> impl IntoView {
    let toast = toasts();
    let navigate = use_navigate();
    let rule = RwSignal::new(view.rule.clone());
    let saved = RwSignal::new(view.rule.clone());
    let include = RwSignal::new(view.rule.include.join(", "));
    let exclude = RwSignal::new(view.rule.exclude.join(", "));
    let open = RwSignal::new(false);
    let title = view
        .media
        .as_ref()
        .map(|m| m.title.display())
        .unwrap_or_else(|| format!("#{}", view.rule.media_id));
    let cover = view.media.as_ref().map(cover_of);
    let media_id = view.rule.media_id;

    let save = move |r: AutoRule| {
        leptos::task::spawn_local(async move {
            match ipc::save_auto_rule(&r).await {
                Ok(_) => on_change.run(()),
                Err(e) => toast.error(e),
            }
        });
    };
    let save_now = move || {
        let mut r = rule.get_untracked();
        r.include = split_words(&include.get_untracked());
        r.exclude = split_words(&exclude.get_untracked());
        rule.set(r.clone());
        saved.set(r.clone());
        save(r);
    };
    let discard = move || {
        let r = saved.get_untracked();
        include.set(r.include.join(", "));
        exclude.set(r.exclude.join(", "));
        rule.set(r);
    };
    let remove = move |_| {
        let id = rule.get_untracked().id;
        leptos::task::spawn_local(async move {
            match ipc::delete_auto_rule(id).await {
                Ok(()) => on_change.run(()),
                Err(e) => toast.error(e),
            }
        });
    };
    let summary = move || {
        let r = saved.get();
        let mut parts = vec![if r.resolution.is_empty() {
            t("schedule.any_quality").to_string()
        } else {
            format!("{}p", r.resolution)
        }];
        parts.push(tf("schedule.from_episode", &[&r.from_episode.to_string()]));
        if !r.include.is_empty() {
            parts.push(tf("schedule.with", &[&r.include.join(", ")]));
        }
        if r.delay_minutes > 0 {
            parts.push(tf("schedule.wait", &[&r.delay_minutes.to_string()]));
        }
        parts.join(" · ")
    };

    view! {
        <div class="rounded-xl bg-surface px-3 py-2.5">
            <div class="flex items-center gap-3">
                <button class="shrink-0" title=t("schedule.open_details") aria-label=t("schedule.open_details") on:click=move |_| navigate(&format!("/media/{media_id}"), Default::default())>
                    <img src=move || cover.as_ref().map(|c| c()).unwrap_or_default() alt="" class="h-14 w-10 rounded-md bg-raised object-cover" loading="lazy"/>
                </button>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium">{title}</p>
                    <p class="mt-0.5 truncate text-xs text-faint">
                        {summary}
                        {view.last_episode.map(|e| tf("schedule.last_got", &[&fmt_num(e)]))}
                    </p>
                </div>
                <Toggle value=Signal::derive(move || saved.get().enabled) on_change=Callback::new(move |v| {
                    saved.update(|r| r.enabled = v);
                    rule.update(|r| r.enabled = v);
                    save(saved.get_untracked());
                })/>
                <button class=BTN_GHOST on:click=move |_| {
                    if open.get_untracked() {
                        discard();
                    }
                    open.update(|o| *o = !*o);
                }>{move || if open.get() { t("action.cancel") } else { t("schedule.edit") }}</button>
                <button class="grid h-8 w-8 place-items-center rounded-full text-faint hover:bg-hover hover:text-danger" title=t("schedule.delete_rule") aria-label=t("schedule.delete_rule") on:click=remove>
                    <Icon name="trash" class="h-4 w-4"/>
                </button>
            </div>
            <Show when=move || open.get()>
                <div class="mt-4 grid gap-4 border-t border-border pt-4 sm:grid-cols-2">
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.quality")}
                        <select class=SELECT on:change=move |e| rule.update(|r| r.resolution = event_target_value(&e))>
                            {[("", t("schedule.any")), ("2160", "2160p"), ("1080", "1080p"), ("720", "720p"), ("480", "480p")].into_iter().map(|(v, l)| view! {
                                <option value=v selected=move || rule.get().resolution == v>{l}</option>
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.extension")}
                        <select class=SELECT on:change=move |e| {
                            let v = event_target_value(&e);
                            rule.update(|r| r.source_id = (!v.is_empty()).then_some(v));
                        }>
                            <option value="" selected=move || rule.get().source_id.is_none()>{t("schedule.all_extensions")}</option>
                            {sources.clone().into_iter().map(|(id, name)| {
                                let id2 = id.clone();
                                view! { <option value=id selected=move || rule.get().source_id.as_deref() == Some(id2.as_str())>{name}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.must_contain")}
                        <input class=INPUT placeholder="SubsPlease, HEVC" prop:value=move || include.get() on:input=move |e| include.set(event_target_value(&e))/>
                    </label>
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.must_not_contain")}
                        <input class=INPUT placeholder="batch, dub" prop:value=move || exclude.get() on:input=move |e| exclude.set(event_target_value(&e))/>
                    </label>
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.start_from")}
                        <input class=INPUT type="number" min="1" prop:value=move || rule.get().from_episode.to_string()
                            on:change=move |e| rule.update(|r| r.from_episode = event_target_value(&e).parse().unwrap_or(1).max(1))/>
                    </label>
                    <label class="flex flex-col gap-1.5 text-xs text-muted">
                        {t("schedule.wait_after")}
                        <input class=INPUT type="number" min="0" prop:value=move || rule.get().delay_minutes.to_string()
                            on:change=move |e| rule.update(|r| r.delay_minutes = event_target_value(&e).parse().unwrap_or(0))/>
                    </label>
                    <div class="flex justify-end sm:col-span-2">
                        <button class=BTN_PRIMARY on:click=move |_| { save_now(); open.set(false); }>{t("action.save")}</button>
                    </div>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn AddRule(on_added: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<Vec<MediaSummary>>);
    let searching = RwSignal::new(false);
    let watching = LocalResource::new(|| ipc::get_library(Some(MediaKind::Anime)));

    let search = move || {
        let q = query.get_untracked();
        if q.trim().is_empty() {
            return;
        }
        searching.set(true);
        leptos::task::spawn_local(async move {
            match ipc::search_media(MediaKind::Anime, &q, 1).await {
                Ok(r) => results.set(Some(r)),
                Err(e) => toast.error(e),
            }
            searching.set(false);
        });
    };
    let adding = RwSignal::new(false);
    let add = move |m: MediaSummary, progress: f64| {
        if adding.get_untracked() {
            return;
        }
        adding.set(true);
        let rule = AutoRule {
            media_id: m.id,
            from_episode: progress.floor() as i64 + 1,
            ..Default::default()
        };
        leptos::task::spawn_local(async move {
            match ipc::save_auto_rule(&rule).await {
                Ok(_) => {
                    toast.info(tf("schedule.auto_downloading", &[&m.title.display()]));
                    on_added.run(());
                }
                Err(e) => toast.error(tf("schedule.add_failed", &[&e])),
            }
            adding.set(false);
        });
    };
    let grid = move |items: Vec<(MediaSummary, f64)>| {
        view! {
            <div class="grid grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-4">
                {items.into_iter().take(18).map(|(m, p)| {
                    let m2 = m.clone();
                    view! {
                        <button class="group flex flex-col gap-2 text-left disabled:opacity-50" disabled=move || adding.get() on:click=move |_| add(m2.clone(), p)>
                            <div class="aspect-[2/3] overflow-hidden rounded-xl bg-raised transition duration-150 group-hover:scale-[1.03]">
                                <img src=cover_of(&m) class="h-full w-full object-cover" loading="lazy"/>
                            </div>
                            <span class="line-clamp-2 text-xs text-muted group-hover:text-text">{m.title.display()}</span>
                        </button>
                    }
                }).collect_view()}
            </div>
        }
    };

    view! {
        <div class="mb-6 rounded-2xl bg-surface p-5">
            <form class="flex gap-2" on:submit=move |e| { e.prevent_default(); search(); }>
                <input class=INPUT placeholder=t("schedule.search_placeholder") prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
                <button class=BTN type="submit">{move || searching.get().then(|| view! { <Spinner class="h-4 w-4"/> })}{t("nav.search")}</button>
            </form>
            <div class="mt-5">
                {move || match results.get() {
                    Some(r) if r.is_empty() => view! { <p class="text-sm text-faint">{t("schedule.no_results")}</p> }.into_any(),
                    Some(r) => grid(r.into_iter().map(|m| (m, 0.0)).collect()).into_any(),
                    None => {
                        let airing: Vec<(MediaSummary, f64)> = watching.get().and_then(|r| r.ok()).unwrap_or_default().into_iter()
                            .filter(|e| matches!(e.media.status.as_deref(), Some("RELEASING") | Some("NOT_YET_RELEASED")))
                            .map(|e| (e.media, e.progress)).collect();
                        if airing.is_empty() {
                            ().into_any()
                        } else {
                            view! {
                                <p class="mb-3 text-xs text-muted">{t("schedule.airing_in_library")}</p>
                                {grid(airing)}
                            }.into_any()
                        }
                    }
                }}
            </div>
        </div>
    }
}
