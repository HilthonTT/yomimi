use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use yomimi_core::{HistoryEntry, MediaKind};

use crate::app::{LibraryVersion, ResumeRequest};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN_GHOST, Empty, ErrorBox, INPUT, PageHeader, Spinner, Tabs};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::{fmt_num, fmt_time};

fn day_label(ts: i64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ts as f64 * 1000.0));
    let today = js_sys::Date::new_0();
    let start = |d: &js_sys::Date| {
        js_sys::Date::new_with_year_month_day(
            d.get_full_year(),
            d.get_month() as i32,
            d.get_date() as i32,
        )
        .get_time()
    };
    let days = ((start(&today) - start(&date)) / 86_400_000.0).round() as i64;
    match days {
        0 => t("history.today").into(),
        1 => t("history.yesterday").into(),
        2..=6 => tf("history.days_ago", &[&days.to_string()]),
        _ => date
            .to_locale_date_string(&crate::i18n::locale(), &wasm_bindgen::JsValue::UNDEFINED)
            .into(),
    }
}

fn clock(ts: i64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ts as f64 * 1000.0));
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

fn detail(h: &HistoryEntry) -> (String, Option<f64>) {
    match h.media.kind {
        MediaKind::Manga => {
            let mut s = tf("downloader.chapter_n", &[&fmt_num(h.unit)]);
            let ratio = match (h.position, h.total) {
                (Some(p), Some(n)) if n > 0.0 => {
                    let shown = (p.floor() + 1.0).min(n);
                    s.push_str(&tf(
                        "history.page_of",
                        &[&shown.to_string(), &n.to_string()],
                    ));
                    Some(((p + 1.0) / n).clamp(0.0, 1.0))
                }
                _ => None,
            };
            (s, ratio)
        }
        MediaKind::Anime => {
            let mut s = tf("history.episode", &[&fmt_num(h.unit)]);
            let ratio = match (h.position, h.total) {
                (Some(p), Some(d)) if d > 0.0 => {
                    s.push_str(&format!(" · {} / {}", fmt_time(p), fmt_time(d)));
                    Some((p / d).clamp(0.0, 1.0))
                }
                (Some(p), _) => {
                    s.push_str(&format!(" · {}", fmt_time(p)));
                    None
                }
                _ => None,
            };
            (s, ratio)
        }
    }
}

#[component]
pub fn History() -> impl IntoView {
    let toast = toasts();
    let version = expect_context::<LibraryVersion>().0;
    let resume = expect_context::<ResumeRequest>().0;
    let navigate = use_navigate();
    let kind = RwSignal::new(None::<MediaKind>);
    let reload = RwSignal::new(0u32);
    let data = LocalResource::new(move || {
        version.track();
        reload.track();
        ipc::history(kind.get())
    });
    let confirm_clear = RwSignal::new(false);
    let query = RwSignal::new(String::new());

    let remove = move |id: Option<i64>| {
        leptos::task::spawn_local(async move {
            match ipc::delete_history(id).await {
                Ok(()) => {
                    confirm_clear.set(false);
                    reload.update(|v| *v += 1);
                }
                Err(e) => toast.error(e),
            }
        });
    };

    let kinds = vec![
        (None, t("library.all").to_string()),
        (Some(MediaKind::Anime), t("nav.anime").to_string()),
        (Some(MediaKind::Manga), t("nav.manga").to_string()),
    ];

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.history") width="max-w-4xl">
                <div class="flex items-center gap-3">
                    <Tabs options=kinds value=kind/>
                    {move || if confirm_clear.get() {
                        view! {
                            <span class="flex items-center gap-2 text-sm">
                                <span class="text-muted">{t("history.clear_confirm")}</span>
                                <button class="rounded-pill bg-danger px-3 py-1.5 text-sm font-medium text-white hover:opacity-90" on:click=move |_| remove(None)>{t("history.clear")}</button>
                                <button class=BTN_GHOST on:click=move |_| confirm_clear.set(false)>{t("action.cancel")}</button>
                            </span>
                        }.into_any()
                    } else {
                        view! {
                            <button class=BTN_GHOST on:click=move |_| confirm_clear.set(true)>
                                <Icon name="trash" class="h-4 w-4"/>{t("history.clear")}
                            </button>
                        }.into_any()
                    }}
                </div>
            </PageHeader>
            <div class="max-w-4xl px-10">
                <div class="relative mb-6 w-72">
                    <Icon name="search" class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint"/>
                    <input class=format!("{INPUT} pl-9") placeholder=t("history.search") aria-label=t("history.search")
                        prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
                </div>
                {move || match data.get() {
                    None => view! { <div class="grid h-40 place-items-center"><Spinner/></div> }.into_any(),
                    Some(Err(e)) => view! { <ErrorBox message=tf("history.load_failed", &[&e]) retry=Callback::new(move |_| data.refetch())/> }.into_any(),
                    Some(Ok(items)) if items.is_empty() => view! { <Empty message=t("history.empty")/> }.into_any(),
                    Some(Ok(items)) => {
                        let wanted = query.get();
                        let items: Vec<HistoryEntry> = items.into_iter().filter(|h| h.media.title.matches(&wanted)).collect();
                        if items.is_empty() {
                            return view! { <Empty message=tf("history.no_match", &[wanted.trim()])/> }.into_any();
                        }
                        let mut groups: Vec<(String, Vec<HistoryEntry>)> = vec![];
                        for h in items {
                            let label = day_label(h.updated_at);
                            match groups.last_mut() {
                                Some((l, v)) if *l == label => v.push(h),
                                _ => groups.push((label, vec![h])),
                            }
                        }
                        let navigate = navigate.clone();
                        groups.into_iter().map(|(label, rows)| {
                            let navigate = navigate.clone();
                            view! {
                                <section class="mb-8">
                                    <h2 class="mb-2 text-xs font-semibold uppercase tracking-wider text-faint">{label}</h2>
                                    <div class="flex flex-col gap-1">
                                        {rows.into_iter().map(|h| {
                                            let navigate = navigate.clone();
                                            let id = h.media.id;
                                            let is_manga = h.media.kind == MediaKind::Manga;
                                            let href = format!("/media/{id}");
                                            let (line, ratio) = detail(&h);
                                            let when = clock(h.updated_at);
                                            let cover = crate::util::cover_of(&h.media);
                                            let go = href.clone();
                                            view! {
                                                <div class="group flex items-center gap-4 rounded-xl px-3 py-2.5 transition-colors duration-150 hover:bg-surface">
                                                    <A href=href.clone() attr:class="h-16 w-11 shrink-0 overflow-hidden rounded-lg bg-raised">
                                                        {move || Some(cover()).filter(|c| !c.is_empty()).map(|c| view! { <img src=c class="h-full w-full object-cover" loading="lazy"/> })}
                                                    </A>
                                                    <div class="min-w-0 flex-1">
                                                        <A href=href attr:class="block truncate text-sm font-medium hover:underline">{h.media.title.display()}</A>
                                                        <p class="mt-0.5 truncate text-xs text-muted">
                                                            <span class="mr-2 rounded bg-raised px-1.5 py-0.5 text-[10px] uppercase tracking-wide text-faint">{if is_manga { t("nav.manga") } else { t("nav.anime") }}</span>
                                                            {line}
                                                        </p>
                                                        {ratio.map(|r| view! {
                                                            <div class="mt-1.5 h-1 w-40 max-w-full overflow-hidden rounded-full bg-raised">
                                                                <div class="h-full rounded-full bg-accent" style=format!("width: {:.1}%", r * 100.0)></div>
                                                            </div>
                                                        })}
                                                    </div>
                                                    <span class="hidden w-12 shrink-0 text-right text-xs tabular-nums text-faint sm:block">{when}</span>
                                                    <button class="inline-flex items-center gap-1.5 rounded-pill bg-accent-bg px-3 py-1.5 text-xs font-medium text-accent-fg hover:bg-accent hover:text-white"
                                                        on:click=move |_| {
                                                            if is_manga {
                                                                resume.set(Some(id));
                                                            }
                                                            navigate(&go, Default::default());
                                                        }>
                                                        <Icon name=if is_manga { "book" } else { "play" } class="h-3.5 w-3.5"/>
                                                        {if is_manga { t("details.continue") } else { t("downloader.open") }}
                                                    </button>
                                                    <button class="grid h-8 w-8 place-items-center rounded-full text-faint opacity-0 transition hover:bg-hover hover:text-text group-hover:opacity-100 focus-visible:opacity-100" title=t("history.remove") aria-label=t("history.remove") on:click=move |_| remove(Some(id))>
                                                        <Icon name="x" class="h-4 w-4"/>
                                                    </button>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                </section>
                            }
                        }).collect_view().into_any()
                    }
                }}
            </div>
        </div>
    }
}
