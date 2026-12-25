use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{LocalSeries, MediaKind, MediaSummary, ScanProgress};

use crate::app::{AppSettings, LocalVersion, ReaderCtx, ReaderState};
use crate::components::card::MediaCard;
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{
    BTN, BTN_GHOST, BTN_PRIMARY, Empty, ErrorBox, INPUT, PageHeader, SkeletonGrid, Spinner, Tabs,
    Toggle,
};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::pages::settings::{update_settings, update_settings_then};
use crate::util::fmt_num;

// Scanning goes on after leaving the page.
thread_local! {
    static LOOPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static RESCAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[component]
pub fn Local() -> impl IntoView {
    let toast = toasts();
    let version = expect_context::<LocalVersion>().0;
    let settings = expect_context::<AppSettings>().0;
    let kind = RwSignal::new(MediaKind::Anime);
    let scan = RwSignal::new(None::<ScanProgress>);
    let scanning = RwSignal::new(false);
    let data = LocalResource::new(move || {
        version.track();
        ipc::local_library()
    });
    let has_matched_anime = Memo::new(move |prev: Option<&bool>| {
        data.get()
            .and_then(|r| r.ok())
            .map(|all| {
                all.iter()
                    .any(|s| s.kind == MediaKind::Anime && s.media.is_some())
            })
            .unwrap_or(prev.copied().unwrap_or(false))
    });
    let dirs = move |k: MediaKind| {
        settings.with(|s| {
            s.as_ref()
                .map(|s| {
                    if k == MediaKind::Anime {
                        s.local.anime_dirs.clone()
                    } else {
                        s.local.manga_dirs.clone()
                    }
                })
                .unwrap_or_default()
        })
    };

    leptos::task::spawn_local(async move {
        if let Ok(true) = ipc::is_scanning().await {
            scanning.set(true);
        }
    });
    ipc::on_event_scoped("scan-progress", move |p| {
        if let Ok(p) = serde_wasm_bindgen::from_value::<ScanProgress>(p) {
            let done = p.stage == "done";
            scanning.set(!done);
            scan.set((!done).then_some(p));
        }
    });

    let run_scan = move || {
        if LOOPING.get() {
            RESCAN.set(true);
            toast.info(t("local.rescan_queued"));
            return;
        }
        // A folder can finish saving after the page is gone.
        if scanning.try_get_untracked() == Some(true) {
            toast.info(t("local.scan_running"));
            return;
        }
        LOOPING.set(true);
        scanning.try_set(true);
        leptos::task::spawn_local(async move {
            loop {
                match ipc::scan_local_library().await {
                    Ok(s) => {
                        toast.info(tf(
                            "local.scan_result",
                            &[
                                &s.files.to_string(),
                                &s.series.to_string(),
                                &s.matched.to_string(),
                                &s.unmatched.to_string(),
                            ],
                        ));
                        if s.not_searched > 0 {
                            toast.error(tf("local.not_searched", &[&s.not_searched.to_string()]));
                        }
                    }
                    Err(e) => toast.error(tf("local.scan_failed", &[&e])),
                }
                if !RESCAN.replace(false) {
                    break;
                }
            }
            LOOPING.set(false);
            // The page can be gone by now.
            scanning.try_set(false);
        });
    };

    fn dirs_of(s: &mut yomimi_core::Settings, k: MediaKind) -> &mut Vec<String> {
        if k == MediaKind::Anime {
            &mut s.local.anime_dirs
        } else {
            &mut s.local.manga_dirs
        }
    }
    // Scans if the folder really was added or removed. When saving fails, it wasn't.
    let change_dir = move |k: MediaKind, dir: String, add: bool| {
        let changed = dir.clone();
        update_settings_then(
            move |s| {
                let list = dirs_of(s, k);
                list.retain(|d| *d != dir);
                if add {
                    list.push(dir);
                }
            },
            move || {
                let has = settings.with_untracked(|s| {
                    s.as_ref()
                        .is_some_and(|s| dirs_of(&mut s.clone(), k).contains(&changed))
                });
                if has == add {
                    run_scan();
                }
            },
        );
    };
    let add_dir = move |_| {
        let k = kind.get_untracked();
        leptos::task::spawn_local(async move {
            if let Ok(Some(dir)) = ipc::choose_folder().await {
                change_dir(k, dir, true);
            }
        });
    };
    let remove_dir = move |dir: String| change_dir(kind.get_untracked(), dir, false);

    let option = move |get: fn(&yomimi_core::LocalLibrary) -> bool,
                       set: fn(&mut yomimi_core::LocalLibrary, bool)| {
        let value =
            Signal::derive(move || settings.with(|s| s.as_ref().is_some_and(|s| get(&s.local))));
        let on_change =
            Callback::new(move |v: bool| update_settings(move |s| set(&mut s.local, v)));
        view! { <Toggle value=value on_change=on_change/> }
    };

    let kinds = vec![
        (MediaKind::Anime, t("nav.anime").to_string()),
        (MediaKind::Manga, t("nav.manga").to_string()),
    ];

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.local")>
                <Tabs options=kinds value=kind/>
                <button class=BTN_PRIMARY disabled=move || scanning.get() on:click=move |_| run_scan()>
                    {move || if scanning.get() {
                        view! { <Spinner class="h-4 w-4"/> }.into_any()
                    } else {
                        view! { <Icon name="refresh" class="h-4 w-4"/> }.into_any()
                    }}
                    {t("local.scan")}
                </button>
            </PageHeader>
            <div class="px-10">
                {move || scan.get().map(|p| view! {
                    <p class="mb-4 text-sm text-muted">
                        {if p.stage == "matching" {
                            tf("local.matching", &[&(p.done + 1).to_string(), &p.total.to_string()])
                        } else {
                            t("local.looking").to_string()
                        }}
                    </p>
                })}

                <section class="mb-8 rounded-2xl bg-surface p-5 ring-1 ring-border">
                    <div class="flex items-center justify-between gap-4">
                        <div>
                            <h2 class="text-[15px] font-semibold">{move || if kind.get() == MediaKind::Anime { t("local.anime_folders") } else { t("local.manga_folders") }}</h2>
                            <p class="mt-1 text-xs text-muted">
                                {move || if kind.get() == MediaKind::Anime {
                                    t("local.anime_folders_hint")
                                } else {
                                    t("local.manga_folders_hint")
                                }}
                            </p>
                        </div>
                        <button class=BTN on:click=add_dir><Icon name="plus" class="h-4 w-4"/>{t("local.add_folder")}</button>
                    </div>
                    <div class="mt-4 flex flex-wrap gap-x-8 gap-y-3 border-t border-border pt-4">
                        <label class="flex items-center gap-3 text-sm">
                            {option(|l| l.scan_on_startup, |l, v| l.scan_on_startup = v)}
                            {t("local.scan_on_startup")}
                        </label>
                        <label class="flex items-center gap-3 text-sm">
                            {option(|l| l.prefer_local, |l, v| l.prefer_local = v)}
                            {t("local.prefer_local")}
                        </label>
                    </div>
                    {move || {
                        let list = dirs(kind.get());
                        (!list.is_empty()).then(|| view! {
                            <div class="mt-4 flex flex-col gap-1">
                                {list.into_iter().map(|d| {
                                    let d2 = d.clone();
                                    view! {
                                        <div class="flex items-center gap-3 rounded-xl bg-raised px-3 py-2">
                                            <Icon name="folder" class="h-4 w-4 shrink-0 text-faint"/>
                                            <span class="min-w-0 flex-1 truncate text-sm">{d}</span>
                                            <button class="grid h-7 w-7 place-items-center rounded-full text-faint hover:bg-hover hover:text-danger" title=t("action.remove") on:click=move |_| remove_dir(d2.clone())>
                                                <Icon name="x" class="h-4 w-4"/>
                                            </button>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        })
                    }}
                </section>

                <Show when=move || kind.get() == MediaKind::Anime && has_matched_anime.get()>
                    <crate::pages::playlists::Playlists/>
                </Show>
                {move || match data.get() {
                    None => view! { <SkeletonGrid/> }.into_any(),
                    Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| data.refetch())/> }.into_any(),
                    Some(Ok(all)) => {
                        let k = kind.get();
                        let (matched, unmatched): (Vec<LocalSeries>, Vec<LocalSeries>) =
                            all.into_iter().filter(|s| s.kind == k).partition(|s| s.media.is_some());
                        if matched.is_empty() && unmatched.is_empty() {
                            return view! { <Empty message=t("local.empty")/> }.into_any();
                        }
                        let missing: Vec<LocalSeries> = matched.iter().filter(|s| !s.missing.is_empty()).cloned().collect();
                        view! {
                            {(k == MediaKind::Anime && !missing.is_empty()).then(|| view! { <MissingEpisodes items=missing/> })}
                            <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-7">
                                {matched.into_iter().map(|s| {
                                    let media = s.media.clone().unwrap();
                                    let n = s.units.len().max(s.files);
                                    let sub = match (s.kind == MediaKind::Anime, n == 1) {
                                        (true, true) => t("local.episode_on_disk").to_string(),
                                        (true, false) => tf("local.episodes_on_disk", &[&n.to_string()]),
                                        (false, true) => t("local.chapter_on_disk").to_string(),
                                        (false, false) => tf("local.chapters_on_disk", &[&n.to_string()]),
                                    };
                                    view! { <MediaCard media=media subtitle=sub/> }
                                }).collect_view()}
                            </div>
                            {(!unmatched.is_empty()).then(|| view! {
                                <h2 class="mt-12 mb-1 text-lg font-semibold tracking-tight">{t("local.not_matched")}</h2>
                                <p class="mb-4 text-sm text-muted">{t("local.not_matched_hint")}</p>
                                <div class="flex flex-col gap-2">
                                    {unmatched.into_iter().map(|s| view! { <Unmatched series=s/> }).collect_view()}
                                </div>
                            })}
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn MissingEpisodes(items: Vec<LocalSeries>) -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <section class="mb-10">
            <h2 class="mb-4 text-lg font-semibold tracking-tight">{t("local.missing_episodes")}</h2>
            <div class="flex flex-col gap-2">
                {items.into_iter().map(|s| {
                    let m = s.media.clone().unwrap();
                    let href = format!("/media/{}", m.id);
                    let navigate = navigate.clone();
                    let list = if s.missing.len() > 6 {
                        tf("local.missing_range", &[&fmt_num(s.missing[0]), &fmt_num(*s.missing.last().unwrap()), &s.missing.len().to_string()])
                    } else {
                        s.missing.iter().map(|n| fmt_num(*n)).collect::<Vec<_>>().join(", ")
                    };
                    view! {
                        <button class="flex items-center gap-4 rounded-xl bg-surface px-3 py-2.5 text-left transition-colors duration-150 hover:bg-raised" on:click=move |_| navigate(&href, Default::default())>
                            <img src=crate::util::cover_of(&m) class="h-14 w-10 shrink-0 rounded-md bg-raised object-cover" loading="lazy"/>
                            <div class="min-w-0 flex-1">
                                <p class="truncate text-sm font-medium">{m.title.display()}</p>
                                <p class="mt-0.5 truncate text-xs text-faint">{tf("local.missing_list", &[&list])}</p>
                            </div>
                            <span class="shrink-0 rounded-pill bg-accent-bg px-2.5 py-0.5 text-xs text-accent-fg">{tf("local.missing_count", &[&s.missing.len().to_string()])}</span>
                        </button>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

#[component]
fn Unmatched(series: LocalSeries) -> impl IntoView {
    let toast = toasts();
    let open = RwSignal::new(false);
    let query = RwSignal::new(series.title.clone());
    let results = RwSignal::new(None::<Result<Vec<MediaSummary>, String>>);
    let search_seq = StoredValue::new(0u32);
    let kind = series.kind;
    let key = series.series_key.clone();
    let reader = expect_context::<ReaderCtx>().0;
    let navigate = use_navigate();
    let opening = RwSignal::new(false);
    let read = {
        let key = key.clone();
        let title = series.title.clone();
        move |_| {
            let key = key.clone();
            let title = title.clone();
            let navigate = navigate.clone();
            opening.set(true);
            leptos::task::spawn_local(async move {
                match ipc::local_series_chapters(&key).await {
                    Ok(chapters) if chapters.is_empty() => toast.error(t("local.no_chapters")),
                    Ok(chapters) => {
                        reader.set(Some(ReaderState {
                            media_id: None,
                            title,
                            source_id: "local".into(),
                            chapters,
                            index: 0,
                            start_page: None,
                            autoscroll: false,
                            novel: false,
                        }));
                        navigate("/read", Default::default());
                    }
                    Err(e) => toast.error(e),
                }
                opening.try_set(false);
            });
        }
    };
    let search = move || {
        let q = query.get_untracked();
        results.set(None);
        search_seq.update_value(|n| *n += 1);
        let n = search_seq.get_value();
        leptos::task::spawn_local(async move {
            let found = ipc::search_media(kind, &q, 1).await;
            if search_seq.try_get_value() == Some(n) {
                results.set(Some(found));
            }
        });
    };
    let choose = Callback::new(move |id: i64| {
        let key = key.clone();
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::match_local_series(kind, &key, Some(id)).await {
                toast.error(e);
            }
        });
    });
    view! {
        <div class="rounded-xl bg-surface px-4 py-3">
            <div class="flex items-center gap-4">
                <Icon name=if kind == MediaKind::Anime { "tv" } else { "book" } class="h-5 w-5 shrink-0 text-faint"/>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm">{series.title.clone()}</p>
                    <p class="text-xs text-faint">{if series.files == 1 { t("local.one_file").to_string() } else { tf("local.files", &[&series.files.to_string()]) }}</p>
                </div>
                {(kind == MediaKind::Manga).then(|| view! {
                    <button class=BTN disabled=move || opening.get() on:click=read>
                        <Icon name="book" class="h-4 w-4"/>{t("action.read")}
                    </button>
                })}
                <button class=BTN_GHOST on:click=move |_| {
                    open.update(|o| *o = !*o);
                    if open.get_untracked() && results.get_untracked().is_none() {
                        search();
                    }
                }>{move || if open.get() { t("action.close") } else { t("local.match") }}</button>
            </div>
            <Show when=move || open.get()>
                <form class="mt-3 flex gap-2" on:submit=move |e| { e.prevent_default(); search(); }>
                    <input class=INPUT prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
                    <button class=BTN type="submit">{t("nav.search")}</button>
                </form>
                {move || match results.get() {
                    None => view! { <div class="mt-4 flex justify-center"><Spinner/></div> }.into_any(),
                    Some(Err(e)) => view! { <p class="mt-3 text-sm text-danger">{tf("local.search_failed", &[&e])}</p> }.into_any(),
                    Some(Ok(r)) if r.is_empty() => view! { <p class="mt-3 text-sm text-faint">{t("local.no_results")}</p> }.into_any(),
                    Some(Ok(r)) => {
                        view! {
                            <div class="mt-4 grid grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-4">
                                {r.into_iter().take(12).map(|m| {
                                    let id = m.id;
                                    view! {
                                        <button class="group flex flex-col gap-2 text-left" on:click=move |_| choose.run(id)>
                                            <div class="aspect-[2/3] overflow-hidden rounded-xl bg-raised transition duration-150 group-hover:scale-[1.03]">
                                                <img src=crate::util::cover_of(&m) class="h-full w-full object-cover" loading="lazy"/>
                                            </div>
                                            <span class="line-clamp-2 text-xs text-muted group-hover:text-text">{m.title.display()}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }}
            </Show>
        </div>
    }
}
