use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{
    ClientTorrent, DebridFile, DebridTorrent, Grouping, MangaDownload, TorrentStatus,
};

use crate::app::{AppSettings, Playback};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{
    BTN, BTN_DANGER, BTN_GHOST, Empty, ErrorBox, Loading, PageHeader, Spinner, Tabs,
};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::{fmt_bytes, fmt_num};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Torrents,
    Manga,
    Client,
    Debrid,
}

const FAST_MS: u32 = 2_000;
const CLIENT_MS: u32 = 3_000;
const IDLE_MS: u32 = 10_000;

#[component]
pub fn Downloads() -> impl IntoView {
    let toast = toasts();
    let settings = expect_context::<AppSettings>();
    let tab = RwSignal::new(Tab::Torrents);
    let torrents = RwSignal::new(None::<Vec<TorrentStatus>>);
    let manga = RwSignal::new(None::<Vec<MangaDownload>>);
    let client = RwSignal::new(None::<Result<Vec<ClientTorrent>, String>>);
    let debrid = RwSignal::new(None::<Result<Vec<DebridTorrent>, String>>);
    let load_error = RwSignal::new(None::<String>);

    let load = move || async move {
        match tab.try_get_untracked() {
            Some(Tab::Torrents) => match ipc::list_torrents().await {
                Ok(l) => {
                    load_error.try_set(None);
                    if torrents.try_get_untracked().flatten().as_ref() != Some(&l) {
                        torrents.try_set(Some(l));
                    }
                }
                Err(e) => {
                    leptos::logging::warn!("torrents: {e}");
                    load_error.try_set(Some(e));
                }
            },
            Some(Tab::Manga) => match ipc::list_downloads().await {
                Ok(l) => {
                    load_error.try_set(None);
                    if manga.try_get_untracked().flatten().as_ref() != Some(&l) {
                        manga.try_set(Some(l));
                    }
                }
                Err(e) => {
                    leptos::logging::warn!("downloads: {e}");
                    load_error.try_set(Some(e));
                }
            },
            Some(Tab::Client) => {
                let res = ipc::client_torrents().await;
                if client.try_get_untracked().flatten().as_ref() != Some(&res) {
                    client.try_set(Some(res));
                }
            }
            Some(Tab::Debrid) => {
                let res = ipc::debrid_list().await;
                if debrid.try_get_untracked().flatten().as_ref() != Some(&res) {
                    debrid.try_set(Some(res));
                }
            }
            None => {}
        }
    };
    let refresh = move || leptos::task::spawn_local(load());
    let busy = move || match tab.get_untracked() {
        Tab::Torrents => torrents.with_untracked(|l| {
            l.as_ref().is_some_and(|l| {
                l.iter()
                    .any(|t| !t.finished && t.error.is_none() && t.state != "paused")
            })
        }),
        Tab::Manga => manga.with_untracked(|l| {
            l.as_ref()
                .is_some_and(|l| l.iter().any(|d| d.state == "queued" || d.state == "active"))
        }),
        Tab::Debrid => debrid.with_untracked(|l| {
            l.as_ref()
                .and_then(|l| l.as_ref().ok())
                .is_some_and(|l| l.iter().any(|d| d.error.is_none() && !d.ready()))
        }),
        Tab::Client => false,
    };
    let delay = move || match tab.get_untracked() {
        Tab::Client => CLIENT_MS,
        _ if busy() => FAST_MS,
        _ => IDLE_MS,
    };

    Effect::new(move |_| {
        tab.track();
        refresh();
    });
    ipc::on_event_scoped("downloads-changed", move |_| refresh());
    let alive = Arc::new(AtomicBool::new(true));
    on_cleanup({
        let alive = alive.clone();
        move || alive.store(false, Ordering::Relaxed)
    });
    leptos::task::spawn_local(async move {
        while let Some(ms) = tab.try_get_untracked().map(|_| delay()) {
            TimeoutFuture::new(ms).await;
            if !alive.load(Ordering::Relaxed) {
                break;
            }
            load().await;
        }
    });

    let open_folder = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::open_downloads_folder().await {
                toast.error(e);
            }
        });
    };
    let reload = Callback::new(move |_| refresh());

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.downloads") width="max-w-5xl">
                <button class=BTN on:click=open_folder><Icon name="folder" class="h-4 w-4"/>{t("downloads.open_folder")}</button>
            </PageHeader>
            <div class="max-w-5xl px-10">
            <div class="mb-6">
                {move || {
                    let mut options = vec![(Tab::Torrents, t("downloads.torrents").to_string()), (Tab::Manga, t("downloads.manga").to_string())];
                    if let Some(name) = settings.client_name() {
                        options.push((Tab::Client, name.to_string()));
                    }
                    if let Some(name) = settings.debrid_name() {
                        options.push((Tab::Debrid, name.to_string()));
                    }
                    view! { <Tabs options=options value=tab/> }
                }}
            </div>
            {move || match tab.get() {
                Tab::Torrents => view! { <TorrentList list=torrents error=load_error refresh=reload/> }.into_any(),
                Tab::Manga => view! { <MangaList list=manga error=load_error refresh=reload/> }.into_any(),
                Tab::Debrid => view! { <DebridList list=debrid service=settings.debrid_name().unwrap_or("debrid") refresh=reload/> }.into_any(),
                Tab::Client => view! { <ClientList list=client refresh=reload/> }.into_any(),
            }}
            </div>
        </div>
    }
}

#[component]
fn TorrentList(
    list: RwSignal<Option<Vec<TorrentStatus>>>,
    error: RwSignal<Option<String>>,
    refresh: Callback<()>,
) -> impl IntoView {
    let settings = expect_context::<AppSettings>().0;
    let offline = move || settings.get().is_some_and(|s| s.offline_mode);
    let seeding = move || !offline() && settings.get().is_some_and(|s| s.seeding_enabled);
    let phase = Memo::new(move |_| list.with(|l| l.as_ref().map(|l| l.is_empty())));
    let ordered = move || {
        let mut l = list.get().unwrap_or_default();
        l.sort_by_key(|t| (t.error.is_none(), t.finished, t.id));
        l
    };
    view! {
        <Show when=move || seeding() && list.with(|l| l.as_ref().is_some_and(|l| l.iter().any(|t| t.finished)))>
            <div class="mb-4 flex items-start gap-3 rounded-xl bg-accent-bg px-4 py-3 text-sm text-accent-fg">
                <Icon name="upload" class="mt-0.5 h-4 w-4 shrink-0"/>
                <p>{t("downloads.seeding")}</p>
            </div>
        </Show>
        <Show when=move || offline() && list.with(|l| l.as_ref().is_some_and(|l| !l.is_empty()))>
            <div class="mb-4 flex items-start gap-3 rounded-xl bg-accent-bg px-4 py-3 text-sm text-accent-fg" data-torrents-held>
                <Icon name="pause" class="mt-0.5 h-4 w-4 shrink-0"/>
                <p>{t("downloads.offline")}</p>
            </div>
        </Show>
        {move || match phase.get() {
            None if error.get().is_some() => view! {
                <ErrorBox message=tf("downloads.load_failed", &[&error.get().unwrap_or_default()]) retry=refresh/>
            }.into_any(),
            None => view! { <Loading/> }.into_any(),
            Some(true) => view! { <Empty message=t("downloads.empty")/> }.into_any(),
            Some(false) => view! {
                <div class="flex flex-col gap-3">
                    <For
                        each=ordered
                        key=|t| t.id
                        children=move |first: TorrentStatus| {
                            let id = first.id;
                            let live = Signal::derive(move || {
                                list.with(|l| l.as_ref().and_then(|l| l.iter().find(|t| t.id == id).cloned())).unwrap_or_else(|| first.clone())
                            });
                            view! { <TorrentRow status=live refresh=refresh/> }
                        }
                    />
                </div>
            }.into_any(),
        }}
    }
}

fn speed(mbps: f64) -> String {
    format!("{}/s", fmt_bytes((mbps * 1024.0 * 1024.0) as u64))
}

fn peers(n: usize) -> String {
    if n == 1 {
        t("dl.peer").to_string()
    } else {
        tf("dl.peers", &[&n.to_string()])
    }
}

fn percent(done: u64, total: u64) -> f64 {
    if total > 0 {
        (done as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn torrent_status(t: &TorrentStatus) -> (String, &'static str) {
    let pct = format!("{:.0}", percent(t.progress_bytes, t.total_bytes));
    if let Some(e) = &t.error {
        return (e.clone(), "text-danger");
    }
    match (t.state.as_str(), t.finished) {
        ("initializing", _) => (crate::i18n::t("dl.checking").to_string(), "text-muted"),
        ("live", true) => (
            tf(
                "dl.seeding_status",
                &[
                    &speed(t.up_mbps),
                    &fmt_bytes(t.uploaded_bytes),
                    &peers(t.peers),
                ],
            ),
            "text-muted",
        ),
        (_, true) => (
            tf("dl.done_status", &[&fmt_bytes(t.uploaded_bytes)]),
            "text-success",
        ),
        ("paused", false) => (
            tf("dl.paused_status", &[&pct, &fmt_bytes(t.total_bytes)]),
            "text-muted",
        ),
        _ if t.down_mbps < 0.01 && t.peers == 0 => (tf("dl.looking", &[&pct]), "text-muted"),
        _ => {
            let left = t.total_bytes.saturating_sub(t.progress_bytes) as f64;
            let bps = t.down_mbps * 1024.0 * 1024.0;
            let eta = if bps > 1.0 {
                tf("dl.left", &[&fmt_eta((left / bps) as i64)])
            } else {
                String::new()
            };
            (
                format!(
                    "{pct}% · ↓ {}{eta} · {}",
                    speed(t.down_mbps),
                    peers(t.peers)
                ),
                "text-muted",
            )
        }
    }
}

fn file_status(f: &yomimi_core::TorrentFile) -> (String, &'static str) {
    if !f.selected {
        (t("dl.not_downloaded").to_string(), "text-faint")
    } else if f.progress >= f.size {
        (t("dl.downloaded").to_string(), "text-success")
    } else {
        (format!("{:.0}%", percent(f.progress, f.size)), "text-muted")
    }
}

#[component]
fn TorrentRow(status: Signal<TorrentStatus>, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let id = status.with_untracked(|t| t.id);
    let expanded = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let opening = RwSignal::new(None::<usize>);

    let act = move |action: &'static str| {
        leptos::task::spawn_local(async move {
            match ipc::torrent_action(id, action).await {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    };
    let play = Callback::new(move |file: usize| {
        let navigate = navigate.clone();
        opening.set(Some(file));
        leptos::task::spawn_local(async move {
            match ipc::play_torrent_file(id, file).await {
                Ok(s) => {
                    playback.set(Some(s));
                    navigate("/watch", Default::default());
                }
                Err(e) => toast.error(e),
            }
            opening.try_set(None);
        });
    });

    let videos = Memo::new(move |_| {
        status.with(|t| {
            t.files
                .iter()
                .filter(|f| f.is_video)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let pct = move || status.with(|t| percent(t.progress_bytes, t.total_bytes));
    let shape = Memo::new(move |_| videos.with(|v| (v.len(), v.first().map(|f| f.index))));
    let state =
        Memo::new(move |_| status.with(|t| (t.state.clone(), t.finished, t.error.is_some())));
    let bar = move || match state.get() {
        (_, _, true) => "h-full rounded-full bg-danger transition-[width] duration-500",
        (_, true, _) => "h-full rounded-full bg-success transition-[width] duration-500",
        (s, _, _) if s == "paused" => {
            "h-full rounded-full bg-active transition-[width] duration-500"
        }
        _ => "h-full rounded-full bg-accent transition-[width] duration-500",
    };
    let subtitle = move || {
        status.with(|t| match t.episode {
            Some(ep) => tf(
                "dl.episode_size",
                &[&fmt_num(ep), &fmt_bytes(t.total_bytes)],
            ),
            None => fmt_bytes(t.total_bytes),
        })
    };
    let name = move || status.with(|t| t.name.clone());

    view! {
        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
            <div class="flex items-center gap-4">
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium" title=name>{name}</p>
                    <p class="mt-0.5 text-xs text-faint">{subtitle}</p>
                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                        <div class=bar style=move || format!("width:{:.1}%", pct())></div>
                    </div>
                    {move || {
                        let (text, class) = status.with(torrent_status);
                        let title = text.clone();
                        view! { <p class=format!("mt-1.5 truncate text-xs {class}") title=title>{text}</p> }
                    }}
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    {move || match shape.get() {
                        (0, _) | (_, None) => None,
                        (1, Some(f)) => Some(view! {
                            <button class=BTN disabled=move || opening.get().is_some() on:click=move |_| play.run(f)>
                                {move || if opening.get().is_some() {
                                    view! { <Spinner class="h-3.5 w-3.5"/> }.into_any()
                                } else {
                                    view! { <Icon name="play" class="h-3.5 w-3.5"/> }.into_any()
                                }}
                                {t("details.play")}
                            </button>
                        }.into_any()),
                        (n, Some(_)) => Some(view! {
                            <button class=BTN aria-expanded=move || expanded.get().to_string() on:click=move |_| expanded.update(|e| *e = !*e)>
                                <Icon name="list" class="h-3.5 w-3.5"/>
                                {tf("dl.episodes", &[&n.to_string()])}
                                <span class=move || if expanded.get() { "rotate-180 transition-transform" } else { "transition-transform" }><Icon name="down" class="h-3.5 w-3.5"/></span>
                            </button>
                        }.into_any()),
                    }}
                    {move || {
                        let (s, finished, error) = state.get();
                        let (icon, label, action) = if error {
                            ("refresh", t("action.retry"), "resume")
                        } else if s == "paused" {
                            ("play", if finished { t("dl.seed") } else { t("dl.resume_download") }, "resume")
                        } else if finished {
                            ("pause", t("dl.stop_seeding"), "pause")
                        } else {
                            ("pause", t("dl.pause_download"), "pause")
                        };
                        (s != "initializing").then(|| view! {
                            <button class=BTN_GHOST title=label aria-label=label on:click=move |_| act(action)>
                                <Icon name=icon class="h-4 w-4"/>
                            </button>
                        })
                    }}
                    <button class=BTN_GHOST title=t("action.remove") aria-label=t("action.remove") on:click=move |_| confirm.set(true)>
                        <Icon name="trash" class="h-4 w-4"/>
                    </button>
                </div>
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">{t("dl.remove_torrent")}</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>{t("action.cancel")}</button>
                    <button class=BTN on:click=move |_| act("remove")>{t("dl.keep_files")}</button>
                    <button class=BTN_DANGER on:click=move |_| act("delete")>{t("dl.delete_files")}</button>
                </div>
            </Show>
            <Show when=move || expanded.get() && videos.with(|v| v.len() > 1)>
                <div class="mt-3 flex flex-col gap-0.5 border-t border-border pt-3">
                    <For each=move || videos.get() key=|f| (f.index, f.progress, f.selected) let:f>
                        {
                            let idx = f.index;
                            let (label, class) = file_status(&f);
                            let hint = if f.selected { t("details.play") } else { t("dl.download_and_play") };
                            view! {
                                <button
                                    class="flex items-center gap-3 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-hover disabled:opacity-50"
                                    title=hint
                                    disabled=move || opening.get().is_some()
                                    on:click=move |_| play.run(idx)
                                >
                                    {move || if opening.get() == Some(idx) {
                                        view! { <Spinner class="h-3.5 w-3.5 shrink-0"/> }.into_any()
                                    } else {
                                        view! { <Icon name="play" class="h-3.5 w-3.5 shrink-0 text-muted"/> }.into_any()
                                    }}
                                    <span class="min-w-0 flex-1 truncate" title=f.name.clone()>{f.name.clone()}</span>
                                    <span class="shrink-0 text-xs tabular-nums text-faint">{fmt_bytes(f.size)}</span>
                                    <span class=format!("w-28 shrink-0 text-right text-xs tabular-nums {class}")>{label}</span>
                                </button>
                            }
                        }
                    </For>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn ClientList(
    list: RwSignal<Option<Result<Vec<ClientTorrent>, String>>>,
    refresh: Callback<()>,
) -> impl IntoView {
    let phase = Memo::new(move |_| {
        list.with(|l| match l {
            None => None,
            Some(Err(e)) => Some(Err(e.clone())),
            Some(Ok(l)) => Some(Ok(l.is_empty())),
        })
    });
    view! {
        {move || match phase.get() {
            None => view! { <p class="text-sm text-muted">{t("dl.connecting")}</p> }.into_any(),
            Some(Err(e)) => view! { <p class="rounded-card bg-surface p-6 text-sm text-danger">{e}</p> }.into_any(),
            Some(Ok(true)) => view! { <Empty message=t("dl.client_empty")/> }.into_any(),
            Some(Ok(false)) => view! {
                <div class="flex flex-col gap-3">
                    <For
                        each=move || list.with(|l| l.as_ref().and_then(|l| l.as_ref().ok()).cloned().unwrap_or_default())
                        key=|t| t.hash.clone()
                        children=move |first: ClientTorrent| {
                            let hash = first.hash.clone();
                            let live = Signal::derive(move || {
                                list.with(|l| l.as_ref().and_then(|l| l.as_ref().ok()).and_then(|l| l.iter().find(|t| t.hash == hash).cloned()))
                                    .unwrap_or_else(|| first.clone())
                            });
                            view! { <ClientRow item=live refresh=refresh/> }
                        }
                    />
                </div>
            }.into_any(),
        }}
    }
}

fn debrid_status(d: &DebridTorrent) -> (String, &'static str) {
    if let Some(e) = &d.error {
        let mut c = e.chars();
        let text = c
            .next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default();
        return (text, "text-danger");
    }
    if d.ready() {
        return (t("dl.ready").to_string(), "text-success");
    }
    if d.status == "queued" && d.speed == 0 {
        return (t("dl.queued").to_string(), "text-muted");
    }
    let mut text = format!("{:.0}%", d.progress * 100.0);
    if d.speed > 0 {
        text.push_str(&format!(" · ↓ {}/s", fmt_bytes(d.speed)));
        let left = (d.size as f64 * (1.0 - d.progress)) / d.speed as f64;
        if left.is_finite() && left >= 1.0 {
            text.push_str(&tf("dl.left", &[&fmt_eta(left as i64)]));
        }
    }
    (text, "text-muted")
}

#[component]
fn DebridList(
    list: RwSignal<Option<Result<Vec<DebridTorrent>, String>>>,
    service: &'static str,
    refresh: Callback<()>,
) -> impl IntoView {
    let toast = toasts();
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let expanded = RwSignal::new(None::<(String, Vec<DebridFile>)>);
    let opening = RwSignal::new(None::<String>);
    let play_file = Callback::new(move |(id, file): (String, String)| {
        let navigate = navigate.clone();
        opening.set(Some(file.clone()));
        leptos::task::spawn_local(async move {
            match ipc::debrid_play_file(&id, &file).await {
                Ok(s) => {
                    playback.set(Some(s));
                    navigate("/watch", Default::default());
                }
                Err(e) => toast.error(e),
            }
            opening.try_set(None);
        });
    });
    let play_row = Callback::new(move |id: String| {
        if opening.get_untracked().is_some() {
            return;
        }
        if expanded.with_untracked(|e| e.as_ref().is_some_and(|(open, _)| *open == id)) {
            expanded.set(None);
            return;
        }
        opening.set(Some(id.clone()));
        leptos::task::spawn_local(async move {
            let res = ipc::debrid_files(&id).await;
            opening.try_set(None);
            match res {
                Ok(files) if files.len() == 1 => play_file.run((id, files[0].id.clone())),
                Ok(files) if files.is_empty() => toast.error(t("dl.no_video")),
                Ok(files) => {
                    expanded.try_set(Some((id, files)));
                }
                Err(e) => toast.error(e),
            }
        });
    });
    let busy = RwSignal::new(std::collections::HashSet::<String>::new());
    let confirm = RwSignal::new(None::<String>);
    let act = Callback::new(move |(id, delete): (String, bool)| {
        if busy.with_untracked(|b| b.contains(&id)) {
            return;
        }
        if delete && confirm.get_untracked().as_deref() != Some(id.as_str()) {
            confirm.set(Some(id));
            return;
        }
        confirm.set(None);
        busy.update(|b| {
            b.insert(id.clone());
        });
        leptos::task::spawn_local(async move {
            let res = if delete {
                ipc::debrid_delete(&id).await
            } else {
                ipc::debrid_fetch(&id).await
            };
            match res {
                Ok(()) if delete => refresh.run(()),
                Ok(()) => toast.info(t("dl.debrid_fetching")),
                Err(e) => toast.error(e),
            }
            busy.try_update(|b| {
                b.remove(&id);
            });
        });
    });
    view! {
        {move || match list.get() {
            None => view! { <Loading/> }.into_any(),
            Some(Err(e)) => view! { <ErrorBox message=e retry=refresh/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <Empty message=tf("dl.debrid_empty", &[service])/> }.into_any(),
            Some(Ok(l)) => view! {
                <div class="flex flex-col gap-3">
                    {l.into_iter().map(|d| {
                        let ready = d.ready();
                        let failed = d.error.is_some();
                        let pct = if ready { 100.0 } else { d.progress * 100.0 };
                        let (status, status_class) = debrid_status(&d);
                        let status_title = status.clone();
                        let bar = if failed {
                            "h-full rounded-full bg-danger"
                        } else if ready {
                            "h-full rounded-full bg-success"
                        } else {
                            "h-full rounded-full bg-accent"
                        };
                        let id = d.id.clone();
                        let (id_dl, id_busy, id_confirm, id_trash, id_delete) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                        let (id_play, id_spin, id_open, id_files) = (id.clone(), id.clone(), id.clone(), id);
                        view! {
                            <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
                            <div class="flex items-center gap-4">
                                <div class="min-w-0 flex-1">
                                    <p class="truncate text-sm font-medium" title=d.name.clone()>{d.name.clone()}</p>
                                    <p class="mt-0.5 text-xs text-faint">{fmt_bytes(d.size)}</p>
                                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                                        <div class=bar style=format!("width:{pct:.1}%")></div>
                                    </div>
                                    <p class=format!("mt-1.5 truncate text-xs {status_class}") title=status_title>{status}</p>
                                </div>
                                <div class="flex min-w-[11rem] shrink-0 items-center justify-end gap-1">
                                    <Show when=move || confirm.get().as_deref() == Some(id_confirm.as_str()) fallback=move || {
                                        let (id_dl, id_busy, id_trash) = (id_dl.clone(), id_busy.clone(), id_trash.clone());
                                        let (id_play, id_spin, id_open) = (id_play.clone(), id_spin.clone(), id_open.clone());
                                        view! {
                                            {ready.then(|| view! {
                                                <button class=BTN disabled=move || opening.get().is_some() aria-expanded=move || expanded.with(|e| e.as_ref().is_some_and(|(o, _)| *o == id_open)).to_string() on:click=move |_| play_row.run(id_play.clone())>
                                                    {move || if opening.get().as_deref() == Some(id_spin.as_str()) {
                                                        view! { <Spinner class="h-3.5 w-3.5"/> }.into_any()
                                                    } else {
                                                        view! { <Icon name="play" class="h-3.5 w-3.5"/> }.into_any()
                                                    }}
                                                    {t("details.play")}
                                                </button>
                                            })}
                                            {ready.then(|| {
                                                let id_spin = id_busy.clone();
                                                view! {
                                                    <button class=BTN_GHOST title=t("dl.to_computer") aria-label=t("dl.to_computer") disabled=move || busy.with(|b| b.contains(&id_busy)) on:click=move |_| act.run((id_dl.clone(), false))>
                                                        {move || if busy.with(|b| b.contains(&id_spin)) {
                                                            view! { <Spinner class="h-4 w-4"/> }.into_any()
                                                        } else {
                                                            view! { <Icon name="download" class="h-4 w-4"/> }.into_any()
                                                        }}
                                                    </button>
                                                }
                                            })}
                                            <button class=BTN_GHOST title=t("dl.delete_service") aria-label=t("dl.delete_service") on:click=move |_| act.run((id_trash.clone(), true))>
                                                <Icon name="trash" class="h-4 w-4"/>
                                            </button>
                                        }
                                    }>
                                        <button class=BTN_GHOST on:click=move |_| confirm.set(None)>{t("downloads.keep")}</button>
                                        {
                                            let id_delete = id_delete.clone();
                                            view! { <button class=BTN_DANGER on:click=move |_| act.run((id_delete.clone(), true))>{t("dl.delete_service")}</button> }
                                        }
                                    </Show>
                                </div>
                            </div>
                            {move || expanded.get().filter(|(o, _)| *o == id_files).map(|(id, files)| view! {
                                <div class="mt-3 flex flex-col gap-0.5 border-t border-border pt-3">
                                    {files.into_iter().map(|f| {
                                        let (id, fid, fid_spin) = (id.clone(), f.id.clone(), f.id.clone());
                                        let short = f.name.rsplit('/').next().unwrap_or(&f.name).to_string();
                                        view! {
                                            <button
                                                class="flex items-center gap-3 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-hover disabled:opacity-50"
                                                title=f.name.clone()
                                                disabled=move || opening.get().is_some()
                                                on:click=move |_| play_file.run((id.clone(), fid.clone()))
                                            >
                                                {move || if opening.get().as_deref() == Some(fid_spin.as_str()) {
                                                    view! { <Spinner class="h-3.5 w-3.5 shrink-0"/> }.into_any()
                                                } else {
                                                    view! { <Icon name="play" class="h-3.5 w-3.5 shrink-0 text-muted"/> }.into_any()
                                                }}
                                                <span class="min-w-0 flex-1 truncate">{short}</span>
                                                <span class="shrink-0 text-xs tabular-nums text-faint">{fmt_bytes(f.size)}</span>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            })}
                            </div>
                        }
                    }).collect_view()}
                </div>
            }.into_any(),
        }}
    }
}

fn fmt_eta(secs: i64) -> String {
    match secs {
        ..60 => format!("{secs}s"),
        60..3600 => format!("{}m", secs / 60),
        _ => format!("{}h {}m", secs / 3600, (secs / 60) % 60),
    }
}

fn client_status(c: &ClientTorrent) -> String {
    let pct = c.progress * 100.0;
    match &c.error {
        Some(e) => e.clone(),
        None if c.finished() => {
            format!("{} · ↑ {}/s", pretty_state(&c.state), fmt_bytes(c.up_speed))
        }
        None => {
            let eta = c
                .eta
                .map(|e| tf("dl.left", &[&fmt_eta(e)]))
                .unwrap_or_default();
            format!(
                "{pct:.0}% · {} · ↓ {}/s · ↑ {}/s{eta}",
                pretty_state(&c.state),
                fmt_bytes(c.down_speed),
                fmt_bytes(c.up_speed)
            )
        }
    }
}

#[component]
fn ClientRow(item: Signal<ClientTorrent>, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let confirm = RwSignal::new(false);
    let hash = item.with_untracked(|c| c.hash.clone());
    let act = Callback::new(move |action: &'static str| {
        let hash = hash.clone();
        leptos::task::spawn_local(async move {
            match ipc::client_action(&hash, action).await {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    });
    let paused = move || item.with(|c| matches!(c.state.as_str(), "paused" | "completed"));
    let pct = move || item.with(|c| c.progress * 100.0);
    let finished = move || item.with(|c| c.finished());
    let name = move || item.with(|c| c.name.clone());
    let place = move || item.with(|c| format!("{} · {}", fmt_bytes(c.size), c.save_path));
    let path = move || item.with(|c| c.save_path.clone());
    view! {
        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
            <div class="flex items-center gap-4">
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium" title=name>{name}</p>
                    <p class="mt-0.5 truncate text-xs text-faint" title=path>{place}</p>
                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                        <div
                            class=move || if finished() { "h-full rounded-full bg-success transition-[width] duration-500" } else { "h-full rounded-full bg-accent transition-[width] duration-500" }
                            style=move || format!("width:{:.1}%", pct())
                        ></div>
                    </div>
                    {move || {
                        let (text, error) = item.with(|c| (client_status(c), c.error.is_some()));
                        view! { <p class=if error { "mt-1.5 text-xs text-danger" } else { "mt-1.5 text-xs text-muted" }>{text}</p> }
                    }}
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    {move || {
                        let (label, icon, action) = if paused() { (t("action.resume"), "play", "resume") } else { (t("action.pause"), "pause", "pause") };
                        view! {
                            <button class=BTN_GHOST title=label aria-label=label on:click=move |_| act.run(action)>
                                <Icon name=icon class="h-4 w-4"/>
                            </button>
                        }
                    }}
                    <button class=BTN_GHOST title=t("action.remove") aria-label=t("action.remove") on:click=move |_| confirm.set(true)>
                        <Icon name="trash" class="h-4 w-4"/>
                    </button>
                </div>
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">{t("dl.remove_client")}</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>{t("action.cancel")}</button>
                    <button class=BTN on:click=move |_| act.run("remove")>{t("dl.keep_files")}</button>
                    <button class=BTN_DANGER on:click=move |_| act.run("delete")>{t("dl.delete_files")}</button>
                </div>
            </Show>
        </div>
    }
}

fn pretty_state(s: &str) -> String {
    match s {
        "live" => t("dl.state_seeding").into(),
        "paused" => t("dl.state_paused").into(),
        other => crate::util::pretty_enum(other),
    }
}

#[component]
fn MangaList(
    list: RwSignal<Option<Vec<MangaDownload>>>,
    error: RwSignal<Option<String>>,
    refresh: Callback<()>,
) -> impl IntoView {
    let phase = Memo::new(move |_| list.with(|l| l.as_ref().map(|l| l.is_empty())));
    let active = Memo::new(move |_| {
        list.with(|l| {
            l.as_ref().map_or(0, |l| {
                l.iter()
                    .filter(|d| d.state == "queued" || d.state == "active")
                    .count()
            })
        })
    });
    view! {
        {move || match phase.get() {
            None if error.get().is_some() => view! {
                <ErrorBox message=tf("downloads.load_failed", &[&error.get().unwrap_or_default()]) retry=refresh/>
            }.into_any(),
            None => view! { <Loading/> }.into_any(),
            Some(true) => view! { <Empty message=t("downloads.empty")/> }.into_any(),
            Some(false) => view! {
                <Show when=move || { active.get() > 0 }>
                    <p class="mb-3 text-xs text-muted">{move || tf("dl.in_queue", &[&active.get().to_string()])}</p>
                </Show>
                <div class="flex flex-col divide-y divide-border overflow-hidden rounded-2xl bg-surface ring-1 ring-border">
                    <For
                        each=move || list.get().unwrap_or_default()
                        key=|d| d.id.clone()
                        children=move |first: MangaDownload| {
                            let id = first.id.clone();
                            let live = Signal::derive(move || {
                                list.with(|l| l.as_ref().and_then(|l| l.iter().find(|d| d.id == id).cloned())).unwrap_or_else(|| first.clone())
                            });
                            view! { <MangaRow item=live refresh=refresh/> }
                        }
                    />
                </div>
            }.into_any(),
        }}
    }
}

fn manga_progress(d: &MangaDownload) -> f64 {
    let total = d.pages_total.unwrap_or(0);
    let items = d.items.max(1);
    let page_part = if total > 0 {
        d.pages_done as f64 / total as f64
    } else {
        0.0
    };
    ((d.items_done as f64 + page_part) / items as f64 * 100.0).clamp(0.0, 100.0)
}

fn manga_status(d: &MangaDownload) -> (String, &'static str) {
    let total = d.pages_total.unwrap_or(0).to_string();
    let items = d.items.max(1);
    match d.state.as_str() {
        "done" => (t("dl.downloaded").to_string(), "text-success"),
        "failed" => (
            d.error.clone().unwrap_or_else(|| t("dl.failed").into()),
            "text-danger",
        ),
        "active" if items > 1 => {
            let current = d
                .current
                .map(|c| tf("dl.chapter_prefix", &[&fmt_num(c)]))
                .unwrap_or_default();
            let progress = tf(
                "dl.chapters_progress",
                &[
                    &(d.items_done + 1).min(items).to_string(),
                    &items.to_string(),
                    &d.pages_done.to_string(),
                    &total,
                ],
            );
            (format!("{current}{progress}"), "text-accent-fg")
        }
        "active" => (
            tf("dl.pages", &[&d.pages_done.to_string(), &total]),
            "text-accent-fg",
        ),
        "paused" => (t("dl.state_paused").to_string(), "text-muted"),
        _ => (t("dl.queued").to_string(), "text-muted"),
    }
}

fn manga_kind(d: &MangaDownload) -> String {
    let items = d.items.max(1).to_string();
    match d.kind {
        Grouping::Chapter => t("dl.kind_chapter").to_string(),
        Grouping::Bundle => tf("dl.kind_bundle", &[&items]),
        Grouping::Volume => tf("dl.kind_volume", &[&items]),
    }
}

#[component]
fn MangaRow(item: Signal<MangaDownload>, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let id = StoredValue::new(item.with_untracked(|d| d.id.clone()));
    let confirm = RwSignal::new(false);
    let state = Memo::new(move |_| item.with(|d| d.state.clone()));

    let act = move |action: &'static str| {
        leptos::task::spawn_local(async move {
            let id = id.get_value();
            let done = state.get_untracked() == "done";
            let res = match action {
                "pause" => ipc::pause_download(&id).await,
                "retry" => ipc::retry_download(&id).await,
                _ => ipc::delete_download(&id, done).await,
            };
            match res {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    };
    let delete = move |_| {
        if state.get_untracked() == "done" {
            confirm.set(true)
        } else {
            act("delete")
        }
    };

    view! {
        <div class="px-4 py-3">
            <div class="flex items-center gap-4">
                {move || item.with(|d| {
                    let heading = d.series.clone().unwrap_or_else(|| d.title.clone());
                    let heading_title = heading.clone();
                    let (status, class) = manga_status(d);
                    let pct = manga_progress(d);
                    let paused = d.state == "paused";
                    let label = d.label.clone();
                    let format = d.format.label();
                    let line = format!("{} · {status}", manga_kind(d));
                    let status_title = status;
                    view! {
                        <div class="min-w-0 flex-1">
                            <p class="flex items-center gap-2 truncate text-sm">
                                <span class="truncate font-medium" title=heading_title>{heading}</span>
                                <span class="shrink-0 text-muted">{format!("· {label}")}</span>
                                <span class="shrink-0 rounded-md bg-raised px-1.5 py-0.5 text-[11px] font-medium text-muted">{format}</span>
                            </p>
                            <p class=format!("mt-0.5 truncate text-xs {class}") title=status_title>{line}</p>
                            {(d.state == "active" || (paused && pct > 0.0)).then(|| view! {
                                <div class="mt-2 h-1 overflow-hidden rounded-full bg-raised">
                                    <div class=if paused { "h-full rounded-full bg-active" } else { "h-full rounded-full bg-accent" } style=format!("width:{pct:.1}%")></div>
                                </div>
                            })}
                        </div>
                    }
                })}
                {move || {
                    let s = state.get();
                    let can_pause = s == "active" || s == "queued";
                    view! {
                        {can_pause.then(|| view! { <button class=BTN_GHOST title=t("action.pause") aria-label=t("action.pause") on:click=move |_| act("pause")><Icon name="pause" class="h-4 w-4"/></button> })}
                        {(s == "paused").then(|| view! { <button class=BTN_GHOST title=t("action.resume") aria-label=t("action.resume") on:click=move |_| act("retry")><Icon name="play" class="h-4 w-4"/></button> })}
                        {(s == "failed").then(|| view! { <button class=BTN_GHOST title=t("action.retry") aria-label=t("action.retry") on:click=move |_| act("retry")><Icon name="refresh" class="h-4 w-4"/></button> })}
                        {(s != "active").then(|| {
                            let label = if s == "done" { t("dl.delete_file") } else { t("action.remove") };
                            view! { <button class=BTN_GHOST title=label aria-label=label on:click=delete><Icon name="trash" class="h-4 w-4"/></button> }
                        })}
                    }
                }}
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">{t("dl.delete_file_confirm")}</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>{t("action.cancel")}</button>
                    <button class=BTN_DANGER on:click=move |_| act("delete")>{t("action.delete")}</button>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::TorrentFile;

    fn torrent() -> TorrentStatus {
        TorrentStatus {
            id: 1,
            info_hash: String::new(),
            name: "Show".into(),
            state: "live".into(),
            progress_bytes: 512 * 1024 * 1024,
            total_bytes: 1024 * 1024 * 1024,
            uploaded_bytes: 0,
            down_mbps: 2.0,
            up_mbps: 0.0,
            peers: 1,
            finished: false,
            error: None,
            files: Vec::new(),
            media_id: None,
            episode: None,
        }
    }

    #[test]
    fn describes_torrents() {
        assert_eq!(
            torrent_status(&torrent()).0,
            "50% · ↓ 2.0 MB/s · 4m left · 1 peer"
        );
        let looking = TorrentStatus {
            down_mbps: 0.0,
            peers: 0,
            ..torrent()
        };
        assert_eq!(torrent_status(&looking).0, "50% · Looking for peers…");
        let paused = TorrentStatus {
            state: "paused".into(),
            ..torrent()
        };
        assert_eq!(torrent_status(&paused).0, "Paused · 50% of 1.0 GB");
        let seeding = TorrentStatus {
            finished: true,
            up_mbps: 1.0,
            peers: 3,
            uploaded_bytes: 2048,
            ..torrent()
        };
        assert_eq!(
            torrent_status(&seeding).0,
            "Seeding · ↑ 1.0 MB/s · 2.0 KB uploaded · 3 peers"
        );
        let stopped = TorrentStatus {
            state: "paused".into(),
            ..seeding
        };
        assert_eq!(
            torrent_status(&stopped),
            ("Downloaded · 2.0 KB uploaded".to_string(), "text-success")
        );
        let checking = TorrentStatus {
            state: "initializing".into(),
            ..torrent()
        };
        assert_eq!(torrent_status(&checking).0, "Checking files…");
        let broken = TorrentStatus {
            error: Some("disk full".into()),
            ..torrent()
        };
        assert_eq!(
            torrent_status(&broken),
            ("disk full".to_string(), "text-danger")
        );
    }

    #[test]
    fn describes_files() {
        let file = |progress, selected| TorrentFile {
            index: 0,
            name: "a.mkv".into(),
            size: 200,
            progress,
            is_video: true,
            selected,
        };
        assert_eq!(file_status(&file(0, false)).0, "Not downloaded");
        assert_eq!(file_status(&file(200, true)).0, "Downloaded");
        assert_eq!(file_status(&file(50, true)).0, "25%");
    }

    #[test]
    fn formats_eta() {
        assert_eq!(fmt_eta(42), "42s");
        assert_eq!(fmt_eta(600), "10m");
        assert_eq!(fmt_eta(3_900), "1h 5m");
    }
}
