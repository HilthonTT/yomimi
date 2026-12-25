use std::collections::HashSet;

use leptos::prelude::*;
use leptos_router::components::A;
use yomimi_core::{
    BatchRequest, Bookmark, Chapter, DownloadSettings, Grouping, MAX_PAGE_CONCURRENCY, MAX_RETRIES,
    MediaKind, OutputFormat, ReadingDirection, SourceEntry, TemplateVars, dedupe_chapters,
    output_name, parse_ranges, parse_volume_groups, plan_jobs,
};

use crate::app::{AppSettings, MediaBase};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{
    BTN, BTN_GHOST, BTN_PRIMARY, ErrorBox, INPUT, Loading, PageHeader, SELECT, Spinner, Toggle,
};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::{cover_src, fmt_num};

const CARD: &str = "mb-5 rounded-2xl bg-surface p-5 ring-1 ring-border";
const ALL_GROUPS: &str = "*";

#[derive(Clone, Debug, PartialEq)]
struct Picked {
    source_id: String,
    source_name: String,
    entry: SourceEntry,
    preselect: Option<String>,
}

#[component]
pub fn Downloader() -> impl IntoView {
    let media_base = expect_context::<MediaBase>();
    let sources = LocalResource::new(|| async {
        ipc::list_extensions().await.map(|v| {
            v.into_iter()
                .filter(|e| e.kind == MediaKind::Manga && e.enabled && e.error.is_none())
                .collect::<Vec<_>>()
        })
    });
    let url = RwSignal::new(String::new());
    let resolving = RwSignal::new(false);
    let url_error = RwSignal::new(None::<String>);
    let source = RwSignal::new(None::<String>);
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<(String, Result<Vec<SourceEntry>, String>)>);
    let search_seq = StoredValue::new(0u32);
    let searching = RwSignal::new(false);
    let picked = RwSignal::new(None::<Picked>);
    let saved = RwSignal::new(Vec::<Bookmark>::new());
    let checking = RwSignal::new(false);
    let toast = toasts();

    leptos::task::spawn_local(async move {
        if let Ok(list) = ipc::bookmarks().await {
            saved.set(list);
        }
    });

    let check = move |_| {
        checking.set(true);
        leptos::task::spawn_local(async move {
            match ipc::check_bookmarks().await {
                Ok(list) => {
                    let n = list.iter().filter(|b| b.has_new()).count();
                    toast.info(if n == 0 {
                        t("downloader.no_new_chapters").to_string()
                    } else {
                        tf("downloader.new_chapters_in", &[&n.to_string()])
                    });
                    saved.set(list);
                }
                Err(e) => toast.error(e),
            }
            checking.set(false);
        });
    };

    Effect::new(move |_| {
        if source.get_untracked().is_some() {
            return;
        }
        if let Some(Ok(list)) = sources.get() {
            let pick = list
                .iter()
                .find(|e| e.builtin)
                .or(list.first())
                .map(|e| e.id.clone());
            source.set(pick);
        }
    });

    let source_name = move |id: &str| {
        sources
            .get_untracked()
            .and_then(|r| r.ok())
            .and_then(|l| l.into_iter().find(|e| e.id == id).map(|e| e.name))
            .unwrap_or_else(|| id.to_string())
    };

    let open_url = move || {
        let u = url.get_untracked();
        if u.trim().is_empty() {
            return;
        }
        resolving.set(true);
        url_error.set(None);
        leptos::task::spawn_local(async move {
            match ipc::resolve_url(&u).await {
                Ok(r) => picked.set(Some(Picked {
                    source_id: r.source_id,
                    source_name: r.source_name,
                    entry: r.entry,
                    preselect: r.chapter_id,
                })),
                Err(e) => url_error.set(Some(e)),
            }
            resolving.set(false);
        });
    };

    let search = move || {
        let (Some(src), q) = (source.get_untracked(), query.get_untracked()) else {
            return;
        };
        if q.trim().is_empty() {
            return;
        }
        search_seq.update_value(|n| *n += 1);
        let request = search_seq.get_value();
        searching.set(true);
        results.set(None);
        leptos::task::spawn_local(async move {
            let found = ipc::source_search(&src, q.trim()).await;
            if search_seq.try_get_value() == Some(request) {
                results.set(Some((src, found)));
                searching.set(false);
            }
        });
    };

    view! {
        <div class="pb-16">
            <PageHeader title=t("downloader.title")/>
            <div class="max-w-5xl px-10">
                <section class=CARD>
                    <h2 class="text-[15px] font-semibold">{t("downloader.paste_link")}</h2>
                    <p class="mt-1 text-xs leading-relaxed text-muted">{t("downloader.paste_link_hint")}</p>
                    <div class="mt-4 flex gap-2">
                        <div class="relative flex-1">
                            <Icon name="link" class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint"/>
                            <input class=format!("{INPUT} pl-9") placeholder="https://mangadex.org/title/…" prop:value=move || url.get()
                                on:input=move |e| url.set(event_target_value(&e))
                                on:keydown=move |e| if e.key() == "Enter" { open_url() }/>
                        </div>
                        <button class=BTN_PRIMARY disabled=move || resolving.get() || url.get().trim().is_empty() on:click=move |_| open_url()>
                            <Show when=move || resolving.get() fallback=|| t("downloader.open")><Spinner class="h-4 w-4"/></Show>
                        </button>
                    </div>
                    {move || url_error.get().map(|e| view! { <p class="mt-2 text-xs text-danger">{e}</p> })}

                    <div class="my-5 flex items-center gap-3 text-xs text-faint">
                        <span class="h-px flex-1 bg-border"></span>{t("downloader.or_search")}<span class="h-px flex-1 bg-border"></span>
                    </div>
                    {move || match sources.get() {
                        None => view! { <Spinner/> }.into_any(),
                        Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                        Some(Ok(list)) if list.is_empty() => view! {
                            <p class="text-sm text-muted">{t("downloader.no_sources")}</p>
                        }.into_any(),
                        Some(Ok(list)) => view! {
                            <div class="flex flex-wrap gap-2">
                                <select class=SELECT on:change=move |e| {
                                    source.set(Some(event_target_value(&e)));
                                    search_seq.update_value(|n| *n += 1);
                                    results.set(None);
                                    searching.set(false);
                                }>
                                    {list.into_iter().map(|s| {
                                        let id = s.id.clone();
                                        view! { <option value=s.id.clone() selected=move || source.get().as_deref() == Some(id.as_str())>{s.name}</option> }
                                    }).collect_view()}
                                </select>
                                <input class=INPUT style="flex:1 1 16rem" placeholder=t("downloader.series_title") prop:value=move || query.get()
                                    on:input=move |e| query.set(event_target_value(&e))
                                    on:keydown=move |e| if e.key() == "Enter" { search() }/>
                                <button class=BTN disabled=move || searching.get() || query.get().trim().is_empty() on:click=move |_| search()>
                                    <Icon name="search" class="h-4 w-4"/>{t("nav.search")}
                                </button>
                            </div>
                        }.into_any(),
                    }}
                    {move || match results.get() {
                        None if searching.get() => view! { <Loading/> }.into_any(),
                        None => ().into_any(),
                        Some((_, Err(e))) => view! { <p class="mt-3 text-sm text-danger">{tf("downloader.search_failed", &[&e])}</p> }.into_any(),
                        Some((_, Ok(found))) if found.is_empty() => view! { <p class="mt-3 text-sm text-faint">{t("downloader.no_results")}</p> }.into_any(),
                        Some((src, Ok(found))) => view! {
                            <div class="mt-4 grid grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-4">
                                {found.into_iter().take(24).map(|e| {
                                    let e2 = e.clone();
                                    let src = src.clone();
                                    view! {
                                        <button class="group flex flex-col gap-2 text-left" on:click=move |_| {
                                            let name = source_name(&src);
                                            picked.set(Some(Picked { source_id: src.clone(), source_name: name, entry: e2.clone(), preselect: None }));
                                        }>
                                            <div class="aspect-[2/3] overflow-hidden rounded-xl bg-raised transition duration-150 group-hover:scale-[1.03]">
                                                {e.cover.clone().map(|c| view! { <img src=move || cover_src(&media_base.0.get(), &c) class="h-full w-full object-cover" loading="lazy" referrerpolicy="no-referrer"/> })}
                                            </div>
                                            <span class="line-clamp-2 text-xs text-muted group-hover:text-text">{e.title.clone()}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any(),
                    }}
                </section>
                <Show when=move || saved.with(|s| !s.is_empty())>
                    <section class=CARD>
                        <div class="flex items-center gap-3">
                            <h2 class="flex-1 text-[15px] font-semibold">{t("downloader.bookmarks")}</h2>
                            <button class=BTN_GHOST disabled=move || checking.get() on:click=check>
                                <Show when=move || checking.get() fallback=|| view! { <Icon name="refresh" class="h-4 w-4"/> }><Spinner class="h-4 w-4"/></Show>
                                {t("downloader.check_new")}
                            </button>
                        </div>
                        <div class="mt-4 grid grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-4">
                            {move || saved.get().into_iter().map(|b| {
                                let open = b.clone();
                                let fresh = b.has_new();
                                let (source_id, entry_id) = (b.source_id.clone(), b.entry.id.clone());
                                view! {
                                    <div class="group relative flex flex-col gap-2">
                                        <button class="flex flex-col gap-2 text-left" on:click=move |_| picked.set(Some(Picked {
                                            source_id: open.source_id.clone(),
                                            source_name: open.source_name.clone(),
                                            entry: open.entry.clone(),
                                            preselect: None,
                                        }))>
                                            <div class="relative aspect-[2/3] w-full overflow-hidden rounded-xl bg-raised transition duration-150 group-hover:scale-[1.03]">
                                                {b.entry.cover.clone().map(|c| view! { <img src=move || cover_src(&media_base.0.get(), &c) class="h-full w-full object-cover" loading="lazy" referrerpolicy="no-referrer"/> })}
                                                {fresh.then(|| view! {
                                                    <span class="absolute top-2 left-2 rounded-md bg-accent px-1.5 py-0.5 text-[11px] font-semibold text-white">
                                                        {tf("downloader.new_badge", &[&b.latest.map(fmt_num).unwrap_or_default()])}
                                                    </span>
                                                })}
                                            </div>
                                            <span class="line-clamp-2 text-xs text-muted group-hover:text-text">{b.entry.title.clone()}</span>
                                            <span class="-mt-1.5 truncate text-[11px] text-faint">{b.source_name.clone()}</span>
                                        </button>
                                        <button class="absolute top-1.5 right-1.5 grid h-7 w-7 place-items-center rounded-full bg-black/60 text-white opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
                                            title=t("downloader.remove_bookmark") aria-label=t("downloader.remove_bookmark")
                                            on:click=move |_| {
                                                let (s, e) = (source_id.clone(), entry_id.clone());
                                                leptos::task::spawn_local(async move {
                                                    match ipc::remove_bookmark(&s, &e).await {
                                                        Ok(()) => saved.update(|l| l.retain(|b| !(b.source_id == s && b.entry.id == e))),
                                                        Err(err) => toast.error(err),
                                                    }
                                                });
                                            }>
                                            <Icon name="x" class="h-3.5 w-3.5"/>
                                        </button>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </section>
                </Show>
                {move || picked.get().map(|p| view! { <Batch picked=p saved=saved/> })}
            </div>
        </div>
    }
}

fn unique<'a>(items: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut v: Vec<String> = items.map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

#[component]
fn Batch(picked: Picked, saved: RwSignal<Vec<Bookmark>>) -> impl IntoView {
    let toast = toasts();
    let media_base = expect_context::<MediaBase>();
    let entry = StoredValue::new(picked.entry.clone());
    let settings = expect_context::<AppSettings>().0;
    let source_id = StoredValue::new(picked.source_id.clone());
    let entry_id = StoredValue::new(picked.entry.id.clone());
    let preselect = StoredValue::new(picked.preselect.clone());
    let preview = LocalResource::new(move || async move {
        ipc::download_preview(&source_id.get_value(), &entry_id.get_value()).await
    });

    let language = RwSignal::new(String::new());
    let group = RwSignal::new(ALL_GROUPS.to_string());
    let range = RwSignal::new(String::new());
    let range_error = RwSignal::new(None::<String>);
    let checked = RwSignal::new(HashSet::<String>::new());
    let series = RwSignal::new(picked.entry.title.clone());
    let opts = RwSignal::new(
        settings
            .get_untracked()
            .map(|s| s.downloads)
            .unwrap_or_default(),
    );
    let advanced = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let queued = RwSignal::new(None::<usize>);

    let all = Memo::new(move |_| {
        preview
            .get()
            .and_then(|r| r.ok())
            .map(|p| p.chapters)
            .unwrap_or_default()
    });
    let novel = Memo::new(move |_| preview.get().and_then(|r| r.ok()).is_some_and(|p| p.novel));
    Effect::new(move |_| {
        if novel.get() {
            opts.update(|o| {
                o.format = OutputFormat::Epub;
                if o.grouping == Grouping::Chapter {
                    o.grouping = Grouping::Bundle;
                }
            });
        }
    });
    let newest = Memo::new(move |_| {
        all.with(|a| {
            a.iter()
                .map(|c| c.number)
                .filter(|n| n.is_finite())
                .reduce(f64::max)
        })
    });
    let is_saved = Memo::new(move |_| {
        let (s, e) = (source_id.get_value(), entry_id.get_value());
        saved.with(|l| l.iter().any(|b| b.source_id == s && b.entry.id == e))
    });
    Effect::new(move |_| {
        let Some(n) = newest.get() else { return };
        let (s, e) = (source_id.get_value(), entry_id.get_value());
        saved.update(|l| {
            for b in l.iter_mut().filter(|b| b.source_id == s && b.entry.id == e) {
                let top = b.latest.map_or(n, |l| l.max(n));
                b.latest = Some(top);
                b.seen = Some(top);
            }
        });
    });
    let toggle_bookmark = move |_| {
        let (s, e) = (source_id.get_value(), entry.get_value());
        let latest = newest.get_untracked();
        let remove = is_saved.get_untracked();
        leptos::task::spawn_local(async move {
            let res = if remove {
                ipc::remove_bookmark(&s, &e.id).await
            } else {
                ipc::add_bookmark(&s, &e, latest).await
            };
            match res {
                Ok(()) => match ipc::bookmarks().await {
                    Ok(list) => saved.set(list),
                    Err(err) => toast.error(err),
                },
                Err(err) => toast.error(err),
            }
        });
    };
    let languages =
        Memo::new(move |_| all.with(|a| unique(a.iter().filter_map(|c| c.language.as_deref()))));
    let in_language = Memo::new(move |_| {
        let l = language.get();
        all.with(|a| {
            a.iter()
                .filter(|c| l.is_empty() || c.language.as_deref() == Some(l.as_str()))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let groups = Memo::new(move |_| {
        in_language.with(|a| unique(a.iter().filter_map(|c| c.group.as_deref())))
    });
    let visible = Memo::new(move |_| {
        let g = group.get();
        in_language.with(|list| match g.as_str() {
            ALL_GROUPS => list.clone(),
            "" => dedupe_chapters(list, None),
            g => dedupe_chapters(list, Some(g)),
        })
    });
    let selected = Memo::new(move |_| {
        let ids = checked.get();
        visible.with(|v| {
            v.iter()
                .filter(|c| ids.contains(&c.id))
                .cloned()
                .collect::<Vec<Chapter>>()
        })
    });

    Effect::new(move |_| {
        let Some(id) = preselect.get_value() else {
            return;
        };
        let found = all.with(|a| a.iter().find(|c| c.id == id).cloned());
        if let Some(c) = found {
            preselect.set_value(None);
            language.set(c.language.clone().unwrap_or_default());
            range.set(fmt_num(c.number));
            checked.set(HashSet::from([c.id]));
        }
    });

    Effect::new(move |_| {
        let r = range.get();
        if r.trim().is_empty() {
            range_error.set(None);
            return;
        }
        match parse_ranges(&r) {
            Ok(m) => {
                range_error.set(None);
                let ids: HashSet<String> = visible.with(|v| {
                    v.iter()
                        .filter(|c| m.contains(c.number))
                        .map(|c| c.id.clone())
                        .collect()
                });
                checked.set(ids);
            }
            Err(e) => range_error.set(Some(e.0)),
        }
    });

    let plan = Memo::new(move |_| {
        let o = opts.get();
        let chosen = selected.get();
        let sample = if chosen.is_empty() {
            visible.with(|v| v.first().cloned().into_iter().collect())
        } else {
            chosen
        };
        plan_jobs(&sample, o.grouping, &o.volume_ranges).map_err(|e| e.0)
    });
    let file_preview = move || {
        let o = opts.get();
        let s = series.get();
        match plan.get() {
            Err(e) => Err(e),
            Ok(jobs) if jobs.is_empty() => Ok(String::new()),
            Ok(jobs) => {
                let j = &jobs[0];
                let name = output_name(
                    &o,
                    j.kind,
                    &TemplateVars::for_job(&s, j.kind, j.volume.as_deref(), &j.items),
                );
                let folder = if o.series_folder {
                    format!("{}/", yomimi_core::safe_name(&s))
                } else {
                    String::new()
                };
                let more = if jobs.len() > 1 {
                    tf("downloader.plus_more", &[&(jobs.len() - 1).to_string()])
                } else {
                    String::new()
                };
                Ok(format!("{folder}{name}{more}"))
            }
        }
    };
    let volume_error = move || {
        let o = opts.get();
        (o.grouping == Grouping::Volume && !o.volume_ranges.trim().is_empty())
            .then(|| parse_volume_groups(&o.volume_ranges).err().map(|e| e.0))
            .flatten()
    };

    let download = move |_| {
        let chosen = selected.get_untracked();
        if chosen.is_empty() {
            toast.info(t("downloader.select_one"));
            return;
        }
        let request = BatchRequest {
            source_id: source_id.get_value(),
            entry_id: entry_id.get_value(),
            series: series.get_untracked(),
            media_id: None,
            chapter_ids: chosen.into_iter().map(|c| c.id).collect(),
            range: None,
            language: Some(language.get_untracked()).filter(|l| !l.is_empty()),
            group: Some(group.get_untracked()).filter(|g| g != ALL_GROUPS && !g.is_empty()),
            options: opts.get_untracked(),
        };
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::queue_batch(&request).await {
                Ok(n) => {
                    queued.set(Some(n));
                    toast.info(if n == 0 {
                        t("downloader.already_queued").to_string()
                    } else {
                        tf("downloader.queued_toast", &[&n.to_string()])
                    });
                }
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };

    let set_opts = move |f: Box<dyn FnOnce(&mut DownloadSettings)>| opts.update(|o| f(o));
    let cover = picked.entry.cover.clone();
    let source_name = picked.source_name.clone();

    view! {
        <section class=CARD>
            <div class="flex gap-5">
                <div class="aspect-[2/3] w-24 shrink-0 overflow-hidden rounded-xl bg-raised">
                    {cover.map(|c| view! { <img src=move || cover_src(&media_base.0.get(), &c) class="h-full w-full object-cover" referrerpolicy="no-referrer"/> })}
                </div>
                <div class="min-w-0 flex-1">
                    <p class="text-xs font-semibold uppercase tracking-wider text-faint">{tf("downloader.from_source", &[&source_name])}</p>
                    <div class="mt-1 flex items-start gap-3">
                        <h2 class="min-w-0 flex-1 text-lg font-semibold tracking-tight">{picked.entry.title.clone()}</h2>
                        <button class=BTN on:click=toggle_bookmark>
                            <Show when=move || is_saved.get() fallback=|| view! { <Icon name="star" class="h-4 w-4"/> }>
                                <Icon name="star" class="h-4 w-4 fill-current text-accent-fg"/>
                            </Show>
                            {move || if is_saved.get() { t("downloader.bookmarked") } else { t("downloader.bookmark") }}
                        </button>
                    </div>
                    {move || preview.get().and_then(|r| r.ok()).and_then(|p| p.credit).map(|c| view! { <p class="mt-1 text-xs leading-relaxed text-muted">{c}</p> })}
                    {move || {
                        let g = groups.get();
                        (!g.is_empty()).then(|| {
                            let shown: Vec<String> = g.iter().take(6).cloned().collect();
                            let extra = g.len().saturating_sub(6);
                            let text = if extra > 0 { tf("downloader.and_more", &[&shown.join(", "), &extra.to_string()]) } else { shown.join(", ") };
                            view! { <p class="mt-1 text-xs text-faint">{tf("downloader.scanlation", &[&text])}</p> }
                        })
                    }}
                    <div class="mt-3 flex items-center gap-2">
                        <span class="text-xs text-muted">{t("downloader.save_as")}</span>
                        <input class=format!("{INPUT} h-9 max-w-sm") prop:value=move || series.get() on:input=move |e| series.set(event_target_value(&e))/>
                    </div>
                </div>
            </div>
        </section>

        {move || match preview.get() {
            None => view! { <Loading/> }.into_any(),
            Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| preview.refetch())/> }.into_any(),
            Some(Ok(p)) if p.chapters.is_empty() => view! {
                <p class="rounded-card bg-surface p-6 text-sm text-muted">{t("downloader.no_chapters")}</p>
            }.into_any(),
            Some(Ok(_)) => view! {
                <section class=CARD>
                    <div class="flex flex-wrap items-end gap-3">
                        <label class="flex flex-col gap-1 text-xs text-muted">{t("downloader.language")}
                            <select class=SELECT on:change=move |e| language.set(event_target_value(&e))>
                                <option value="" selected=move || language.get().is_empty()>{t("downloader.all_languages")}</option>
                                {move || languages.get().into_iter().map(|l| {
                                    let l2 = l.clone();
                                    view! { <option value=l.clone() selected=move || language.get() == l2>{l.clone()}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                        <label class="flex flex-col gap-1 text-xs text-muted">{t("downloader.scanlation_group")}
                            <select class=SELECT on:change=move |e| group.set(event_target_value(&e))>
                                <option value=ALL_GROUPS selected=move || group.get() == ALL_GROUPS>{t("downloader.every_release")}</option>
                                <option value="" selected=move || group.get().is_empty()>{t("downloader.one_per_chapter")}</option>
                                {move || groups.get().into_iter().map(|g| {
                                    let g2 = g.clone();
                                    view! { <option value=g.clone() selected=move || group.get() == g2>{tf("downloader.prefer", &[&g])}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                        <label class="flex min-w-48 flex-1 flex-col gap-1 text-xs text-muted">{t("details.chapters")}
                            <input class=INPUT placeholder="all, 1-10, 3,5,7, 100-" prop:value=move || range.get() on:input=move |e| range.set(event_target_value(&e))/>
                        </label>
                    </div>
                    <div class="mt-2 flex flex-wrap items-center gap-2 text-xs">
                        {move || match range_error.get() {
                            Some(e) => view! { <span class="text-danger">{e}</span> }.into_any(),
                            None => view! {
                                <span class="font-medium tabular-nums text-accent-fg">{move || {
                                    let n = selected.with(|s| s.len());
                                    if n == 1 { t("downloader.selected_one").to_string() } else { tf("downloader.selected_many", &[&n.to_string()]) }
                                }}</span>
                                <span class="text-faint">{move || tf("downloader.of_total", &[&visible.with(|v| v.len()).to_string()])}</span>
                            }.into_any(),
                        }}
                        <span class="flex-1"></span>
                        <button class=BTN_GHOST on:click=move |_| { range.set(String::new()); checked.set(visible.with(|v| v.iter().map(|c| c.id.clone()).collect())); }>{t("downloader.select_all")}</button>
                        <button class=BTN_GHOST on:click=move |_| { range.set(String::new()); checked.set(HashSet::new()); }>{t("downloader.clear")}</button>
                    </div>
                    <div class="mt-3 max-h-[26rem] overflow-y-auto rounded-xl ring-1 ring-border">
                        {move || visible.get().into_iter().map(|c| {
                            let id = c.id.clone();
                            let id2 = c.id.clone();
                            let is_checked = move || checked.with(|s| s.contains(&id));
                            view! {
                                <label class="flex cursor-pointer items-center gap-3 border-b border-border px-4 py-2 last:border-b-0 hover:bg-hover">
                                    <input type="checkbox" class="h-4 w-4 shrink-0 accent-[var(--accent-9)]" prop:checked=is_checked
                                        on:change=move |_| checked.update(|s| if !s.remove(&id2) { s.insert(id2.clone()); })/>
                                    <span class="w-14 shrink-0 text-sm tabular-nums text-accent-fg">{fmt_num(c.number)}</span>
                                    <span class="min-w-0 flex-1 truncate text-sm">
                                        {c.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| tf("downloader.chapter_n", &[&fmt_num(c.number)]))}
                                    </span>
                                    {c.volume.clone().map(|v| view! { <span class="shrink-0 text-xs text-faint">{tf("downloader.vol", &[&v])}</span> })}
                                    <span class="hidden max-w-48 truncate text-xs text-faint md:block">{c.group.clone().unwrap_or_default()}</span>
                                    {c.language.clone().map(|l| view! { <span class="shrink-0 rounded-md bg-raised px-1.5 py-0.5 text-[11px] uppercase text-muted">{l}</span> })}
                                    <span class="w-20 shrink-0 text-right text-xs text-faint">{c.date.clone().unwrap_or_default()}</span>
                                </label>
                            }
                        }).collect_view()}
                    </div>
                </section>

                <section class=CARD>
                    <h2 class="text-[15px] font-semibold">{t("downloader.output")}</h2>
                    <div class="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-3">
                        <label class="flex flex-col gap-1 text-xs text-muted">{t("downloader.format")}
                            <select class=SELECT on:change=move |e| { let f = OutputFormat::parse(&event_target_value(&e)); set_opts(Box::new(move |o| o.format = f)) }>
                                {move || OutputFormat::ALL.into_iter().filter(|f| !novel.get() || *f == OutputFormat::Epub).map(|f| view! {
                                    <option value=f.as_str() selected=move || opts.with(|o| o.format == f)>{f.label()}</option>
                                }).collect_view()}
                            </select>
                        </label>
                        <label class="flex flex-col gap-1 text-xs text-muted">{t("downloader.files")}
                            <select class=SELECT on:change=move |e| { let g = Grouping::parse(&event_target_value(&e)); set_opts(Box::new(move |o| o.grouping = g)) }>
                                <option value="chapter" selected=move || opts.with(|o| o.grouping == Grouping::Chapter)>{t("downloader.one_per_chapter")}</option>
                                <option value="bundle" selected=move || opts.with(|o| o.grouping == Grouping::Bundle)>{t("downloader.one_bundle")}</option>
                                <option value="volume" selected=move || opts.with(|o| o.grouping == Grouping::Volume)>{t("downloader.one_per_volume")}</option>
                            </select>
                        </label>
                        <Show when=move || !novel.get()>
                            <label class="flex flex-col gap-1 text-xs text-muted">{t("downloader.reading_direction")}
                                <select class=SELECT on:change=move |e| {
                                    let d = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                                    set_opts(Box::new(move |o| o.direction = d))
                                }>
                                    <option value="rtl" selected=move || opts.with(|o| o.direction == ReadingDirection::Rtl)>{t("reader.rtl")}</option>
                                    <option value="ltr" selected=move || opts.with(|o| o.direction == ReadingDirection::Ltr)>{t("reader.ltr")}</option>
                                </select>
                            </label>
                        </Show>
                    </div>
                    <Show when=move || opts.with(|o| o.grouping == Grouping::Volume)>
                        <label class="mt-4 flex flex-col gap-1 text-xs text-muted">{t("downloader.volumes")}
                            <input class=INPUT placeholder=t("downloader.volumes_placeholder")
                                prop:value=move || opts.with(|o| o.volume_ranges.clone())
                                on:input=move |e| { let v = event_target_value(&e); set_opts(Box::new(move |o| o.volume_ranges = v)) }/>
                        </label>
                        {move || volume_error().map(|e| view! { <p class="mt-1 text-xs text-danger">{e}</p> })}
                    </Show>
                    <label class="mt-4 flex flex-col gap-1 text-xs text-muted">{t("downloader.file_name")}
                        <input class=format!("{INPUT} font-mono") prop:value=move || opts.with(|o| o.template(o.grouping).to_string())
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                set_opts(Box::new(move |o| match o.grouping {
                                    Grouping::Chapter => o.chapter_template = v,
                                    Grouping::Bundle => o.bundle_template = v,
                                    Grouping::Volume => o.volume_template = v,
                                }))
                            }/>
                    </label>
                    <p class="mt-1 text-xs text-faint">{format!("{} {{series}} {{number}} {{title}} {{group}} {{volume}} {{range}}", t("downloader.placeholders"))}</p>
                    <p class="mt-2 truncate rounded-lg bg-raised px-3 py-2 font-mono text-xs">
                        {move || match file_preview() {
                            Ok(name) if name.is_empty() => view! { <span class="text-faint">{t("downloader.preview_hint")}</span> }.into_any(),
                            Ok(name) => view! { <span class="text-text">{name}</span> }.into_any(),
                            Err(e) => view! { <span class="text-danger">{e}</span> }.into_any(),
                        }}
                    </p>
                    {move || opts.with(|o| o.format == OutputFormat::Pdf).then(|| view! {
                        <p class="mt-2 text-xs text-faint">{t("downloader.pdf_avif")}</p>
                    })}

                    <button class=format!("{BTN_GHOST} mt-3 -ml-3") on:click=move |_| advanced.update(|a| *a = !*a)>
                        {move || if advanced.get() { view! { <Icon name="down" class="h-4 w-4"/> } } else { view! { <Icon name="right" class="h-4 w-4"/> } }}{t("downloader.more_options")}
                    </button>
                    <Show when=move || advanced.get()>
                        <div class="mt-2 flex flex-col gap-4">
                            <OptionRow label=t("downloader.skip_existing")>
                                <Toggle value=Signal::derive(move || opts.with(|o| o.skip_existing)) on_change=Callback::new(move |v| set_opts(Box::new(move |o| o.skip_existing = v)))/>
                            </OptionRow>
                            <OptionRow label=t("downloader.series_folder")>
                                <Toggle value=Signal::derive(move || opts.with(|o| o.series_folder)) on_change=Callback::new(move |v| set_opts(Box::new(move |o| o.series_folder = v)))/>
                            </OptionRow>
                            <OptionRow label=t("downloader.pages_at_once") hint=t("downloader.per_chapter")>
                                <input type="number" min="1" max=MAX_PAGE_CONCURRENCY.to_string() class=format!("{INPUT} w-20")
                                    prop:value=move || opts.with(|o| o.page_concurrency.to_string())
                                    on:change=move |e| {
                                        match event_target_value(&e).trim().parse::<u8>() {
                                            Ok(v) if (1..=MAX_PAGE_CONCURRENCY).contains(&v) => set_opts(Box::new(move |o| o.page_concurrency = v)),
                                            _ => crate::pages::settings::reject_input(&e, opts.with_untracked(|o| o.page_concurrency.to_string()), &tf("downloader.whole_number", &["1", &MAX_PAGE_CONCURRENCY.to_string()])),
                                        }
                                    }/>
                            </OptionRow>
                            <OptionRow label=t("downloader.retries") hint=t("downloader.retries_hint")>
                                <input type="number" min="0" max=MAX_RETRIES.to_string() class=format!("{INPUT} w-20")
                                    prop:value=move || opts.with(|o| o.retries.to_string())
                                    on:change=move |e| {
                                        match event_target_value(&e).trim().parse::<u8>() {
                                            Ok(v) if v <= MAX_RETRIES => set_opts(Box::new(move |o| o.retries = v)),
                                            _ => crate::pages::settings::reject_input(&e, opts.with_untracked(|o| o.retries.to_string()), &tf("downloader.whole_number", &["0", &MAX_RETRIES.to_string()])),
                                        }
                                    }/>
                            </OptionRow>
                            <p class="text-xs text-faint">{t("downloader.concurrency_hint")}</p>
                        </div>
                    </Show>
                </section>

                <div class="flex flex-wrap items-center gap-3">
                    <button class=BTN_PRIMARY disabled=move || busy.get() || selected.with(|s| s.is_empty()) || plan.with(|p| p.is_err()) on:click=download>
                        <Icon name="download" class="h-4 w-4"/>
                        {move || {
                            let n = plan.with(|p| p.as_ref().map(|j| j.len()).unwrap_or(0));
                            if selected.with(|s| s.is_empty()) { t("details.download").to_string() } else if n == 1 { t("downloader.download_one").to_string() } else { tf("downloader.download_many", &[&n.to_string()]) }
                        }}
                    </button>
                    {move || queued.get().map(|n| view! {
                        <span class="text-sm text-muted">{tf("downloader.queued_n", &[&n.to_string()])}</span>
                        <A href="/downloads" attr:class=BTN>{t("downloader.open_downloads")}</A>
                    })}
                </div>
            }.into_any(),
        }}
    }
}

#[component]
fn OptionRow(
    #[prop(into)] label: String,
    #[prop(optional, into)] hint: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="flex items-center justify-between gap-6">
            <div class="min-w-0">
                <p class="text-sm">{label}</p>
                {hint.map(|h| view! { <p class="mt-0.5 text-xs text-faint">{h}</p> })}
            </div>
            <div class="flex shrink-0 items-center gap-2">{children()}</div>
        </div>
    }
}
