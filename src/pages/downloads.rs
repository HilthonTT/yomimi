use std::time::Duration;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{ClientTorrent, DebridTorrent, Grouping, MangaDownload, TorrentStatus};

use crate::app::{AppSettings, Playback};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_DANGER, BTN_GHOST, Empty, Loading, PageHeader, Spinner, Tabs};
use crate::i18n::t;
use crate::ipc;
use crate::util::{fmt_bytes, fmt_num};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Torrents,
    Manga,
    Client,
    Debrid,
}

#[component]
pub fn Downloads() -> impl IntoView {
    let toast = toasts();
    let tab = RwSignal::new(Tab::Torrents);
    let torrents = RwSignal::new(None::<Vec<TorrentStatus>>);
    let manga = RwSignal::new(None::<Vec<MangaDownload>>);
    let settings = expect_context::<AppSettings>().0;
    let client = RwSignal::new(None::<Result<Vec<ClientTorrent>, String>>);
    let debrid = RwSignal::new(None::<Result<Vec<DebridTorrent>, String>>);
    let debrid_name = move || {
        settings.with(|s| {
            s.as_ref().filter(|s| s.debrid.enabled()).map(|s| match s.debrid.provider.as_str() {
                "realdebrid" => "Real-Debrid",
                "torbox" => "TorBox",
                _ => "AllDebrid",
            })
        })
    };
    let debrid_tick = StoredValue::new(0u32);
    let client_name = move || {
        settings.with(|s| {
            s.as_ref().filter(|s| s.torrent_client.enabled()).map(|s| match s.torrent_client.kind.as_str() {
                "qbittorrent" => "qBittorrent",
                _ => "Transmission",
            })
        })
    };

    let refresh = move || {
        leptos::task::spawn_local(async move {
            match ipc::list_torrents().await {
                Ok(l) if torrents.try_get_untracked().flatten().as_ref() != Some(&l) => torrents.set(Some(l)),
                Ok(_) => {}
                Err(e) => leptos::logging::warn!("torrents: {e}"),
            }
            match ipc::list_downloads().await {
                Ok(l) if manga.try_get_untracked().flatten().as_ref() != Some(&l) => manga.set(Some(l)),
                Ok(_) => {}
                Err(e) => leptos::logging::warn!("downloads: {e}"),
            }
            if tab.try_get_untracked() == Some(Tab::Debrid) {
                let n = debrid_tick.get_value();
                debrid_tick.set_value(n + 1);
                if n.is_multiple_of(5) {
                    let res = ipc::debrid_list().await;
                    if debrid.try_get_untracked().flatten().as_ref() != Some(&res) {
                        debrid.set(Some(res));
                    }
                }
            }
            if tab.try_get_untracked() == Some(Tab::Client) {
                let res = ipc::client_torrents().await;
                if client.try_get_untracked().flatten().as_ref() != Some(&res) {
                    client.set(Some(res));
                }
            }
        });
    };
    refresh();
    ipc::on_event_scoped("downloads-changed", move |_| refresh());
    let timer = set_interval_with_handle(refresh, Duration::from_secs(2)).ok();
    on_cleanup(move || {
        if let Some(h) = timer {
            h.clear();
        }
    });

    let open_folder = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::open_downloads_folder().await {
                toast.error(e);
            }
        });
    };

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.downloads")>
                <button class=BTN on:click=open_folder><Icon name="folder" class="h-4 w-4"/>{t("downloads.open_folder")}</button>
            </PageHeader>
            <div class="max-w-5xl px-10">
            <div class="mb-6">
                {move || {
                    let mut options = vec![(Tab::Torrents, t("downloads.torrents").to_string()), (Tab::Manga, t("downloads.manga").to_string())];
                    if let Some(name) = client_name() {
                        options.push((Tab::Client, name.to_string()));
                    }
                    if let Some(name) = debrid_name() {
                        options.push((Tab::Debrid, name.to_string()));
                    }
                    view! { <Tabs options=options value=tab/> }
                }}
            </div>
            {move || match tab.get() {
                Tab::Torrents => view! { <TorrentList list=torrents refresh=Callback::new(move |_| refresh())/> }.into_any(),
                Tab::Manga => view! { <MangaList list=manga refresh=Callback::new(move |_| refresh())/> }.into_any(),
                Tab::Debrid => {
                    debrid_tick.set_value(0);
                    refresh();
                    view! { <DebridList list=debrid refresh=Callback::new(move |_| { debrid_tick.set_value(0); refresh() })/> }.into_any()
                }
                Tab::Client => {
                    refresh();
                    view! { <ClientList list=client refresh=Callback::new(move |_| refresh())/> }.into_any()
                }
            }}
            </div>
        </div>
    }
}

#[component]
fn TorrentList(list: RwSignal<Option<Vec<TorrentStatus>>>, refresh: Callback<()>) -> impl IntoView {
    let settings = expect_context::<AppSettings>().0;
    let seeding = move || settings.get().is_some_and(|s| s.seeding_enabled);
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
        {move || match phase.get() {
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
    if n == 1 { "1 peer".into() } else { format!("{n} peers") }
}

fn percent(done: u64, total: u64) -> f64 {
    if total > 0 { (done as f64 / total as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 }
}

fn torrent_status(t: &TorrentStatus) -> (String, &'static str) {
    let pct = percent(t.progress_bytes, t.total_bytes);
    if let Some(e) = &t.error {
        return (e.clone(), "text-danger");
    }
    match (t.state.as_str(), t.finished) {
        ("initializing", _) => ("Checking files…".into(), "text-muted"),
        ("live", true) => (
            format!("Seeding · ↑ {} · {} uploaded · {}", speed(t.up_mbps), fmt_bytes(t.uploaded_bytes), peers(t.peers)),
            "text-muted",
        ),
        (_, true) => (format!("Downloaded · {} uploaded", fmt_bytes(t.uploaded_bytes)), "text-success"),
        ("paused", false) => (format!("Paused · {pct:.0}% of {}", fmt_bytes(t.total_bytes)), "text-muted"),
        _ if t.down_mbps < 0.01 && t.peers == 0 => (format!("{pct:.0}% · Looking for peers…"), "text-muted"),
        _ => {
            let left = t.total_bytes.saturating_sub(t.progress_bytes) as f64;
            let bps = t.down_mbps * 1024.0 * 1024.0;
            let eta = if bps > 1.0 { format!(" · {} left", fmt_eta((left / bps) as i64)) } else { String::new() };
            (format!("{pct:.0}% · ↓ {}{eta} · {}", speed(t.down_mbps), peers(t.peers)), "text-muted")
        }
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

    let videos = Memo::new(move |_| status.with(|t| t.files.iter().filter(|f| f.is_video).cloned().collect::<Vec<_>>()));
    let pct = move || status.with(|t| percent(t.progress_bytes, t.total_bytes));
    let shape = Memo::new(move |_| videos.with(|v| (v.len(), v.first().map(|f| f.index))));
    let state = Memo::new(move |_| status.with(|t| (t.state.clone(), t.finished, t.error.is_some())));
    let bar = move || match state.get() {
        (_, _, true) => "h-full rounded-full bg-danger transition-[width] duration-500",
        (_, true, _) => "h-full rounded-full bg-success transition-[width] duration-500",
        (s, _, _) if s == "paused" => "h-full rounded-full bg-active transition-[width] duration-500",
        _ => "h-full rounded-full bg-accent transition-[width] duration-500",
    };
    let subtitle = move || {
        status.with(|t| match t.episode {
            Some(ep) => format!("Episode {} · {}", fmt_num(ep), fmt_bytes(t.total_bytes)),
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
                                {format!("{n} episodes")}
                                <span class=move || if expanded.get() { "rotate-180 transition-transform" } else { "transition-transform" }><Icon name="down" class="h-3.5 w-3.5"/></span>
                            </button>
                        }.into_any()),
                    }}
                    {move || {
                        let (s, finished, error) = state.get();
                        let (icon, label, action) = if error {
                            ("refresh", "Retry", "resume")
                        } else if s == "paused" {
                            ("play", if finished { "Seed" } else { "Resume download" }, "resume")
                        } else if finished {
                            ("pause", "Stop seeding", "pause")
                        } else {
                            ("pause", "Pause download", "pause")
                        };
                        (s != "initializing").then(|| view! {
                            <button class=BTN_GHOST title=label aria-label=label on:click=move |_| act(action)>
                                <Icon name=icon class="h-4 w-4"/>
                            </button>
                        })
                    }}
                    <button class=BTN_GHOST title="Remove" aria-label="Remove" on:click=move |_| confirm.set(true)>
                        <Icon name="trash" class="h-4 w-4"/>
                    </button>
                </div>
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">"Remove this torrent?"</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>"Cancel"</button>
                    <button class=BTN on:click=move |_| act("remove")>"Keep files"</button>
                    <button class=BTN_DANGER on:click=move |_| act("delete")>"Delete files"</button>
                </div>
            </Show>
            <Show when=move || expanded.get() && videos.with(|v| v.len() > 1)>
                <div class="mt-3 flex flex-col gap-0.5 border-t border-border pt-3">
                    <For each=move || videos.get() key=|f| (f.index, f.progress, f.selected) let:f>
                        {
                            let idx = f.index;
                            let p = percent(f.progress, f.size);
                            let (label, class) = if !f.selected {
                                ("Not downloaded".to_string(), "text-faint")
                            } else if f.progress >= f.size {
                                ("Downloaded".to_string(), "text-success")
                            } else {
                                (format!("{p:.0}%"), "text-muted")
                            };
                            let hint = if f.selected { "Play" } else { "Download and play" };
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
fn ClientList(list: RwSignal<Option<Result<Vec<ClientTorrent>, String>>>, refresh: Callback<()>) -> impl IntoView {
    view! {
        {move || match list.get() {
            None => view! { <p class="text-sm text-muted">"Connecting…"</p> }.into_any(),
            Some(Err(e)) => view! { <p class="rounded-card bg-surface p-6 text-sm text-danger">{e}</p> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <Empty message="Nothing sent to your torrent client yet. Use the upload button next to a torrent result."/> }.into_any(),
            Some(Ok(l)) => view! {
                <div class="flex flex-col gap-3">
                    {l.into_iter().map(|t| view! { <ClientRow t=t refresh=refresh/> }).collect_view()}
                </div>
            }.into_any(),
        }}
    }
}

#[component]
fn DebridList(list: RwSignal<Option<Result<Vec<DebridTorrent>, String>>>, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let act = Callback::new(move |(id, delete): (String, bool)| {
        leptos::task::spawn_local(async move {
            let res = if delete { ipc::debrid_delete(&id).await } else { ipc::debrid_fetch(&id).await };
            match res {
                Ok(()) if delete => refresh.run(()),
                Ok(()) => toast.info("Downloading to your computer. You'll get a notification when it's done."),
                Err(e) => toast.error(e),
            }
        });
    });
    view! {
        {move || match list.get() {
            None => view! { <p class="text-sm text-muted">"Loading…"</p> }.into_any(),
            Some(Err(e)) => view! { <p class="rounded-card bg-surface p-6 text-sm text-danger">{e}</p> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <Empty message="Your debrid account has no torrents."/> }.into_any(),
            Some(Ok(l)) => view! {
                <div class="flex flex-col gap-3">
                    {l.into_iter().map(|t| {
                        let pct = t.progress * 100.0;
                        let ready = t.ready();
                        let (id1, id2) = (t.id.clone(), t.id.clone());
                        let status = match &t.error {
                            Some(e) => e.clone(),
                            None if ready => "Ready".to_string(),
                            None => format!("{pct:.0}% · {} · ↓ {}/s", crate::util::pretty_enum(&t.status), fmt_bytes(t.speed)),
                        };
                        view! {
                            <div class="flex items-center gap-4 rounded-2xl bg-surface p-4 ring-1 ring-border">
                                <div class="min-w-0 flex-1">
                                    <p class="truncate text-sm font-medium" title=t.name.clone()>{t.name.clone()}</p>
                                    <p class="mt-0.5 text-xs text-faint">{fmt_bytes(t.size)}</p>
                                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                                        <div class=if ready { "h-full rounded-full bg-success" } else { "h-full rounded-full bg-accent" } style=format!("width:{pct:.1}%")></div>
                                    </div>
                                    <p class=if t.error.is_some() { "mt-1.5 text-xs text-danger" } else { "mt-1.5 text-xs text-muted" }>{status}</p>
                                </div>
                                <div class="flex shrink-0 items-center gap-1">
                                    {ready.then(|| view! {
                                        <button class=BTN_GHOST title="Download to this computer" on:click=move |_| act.run((id1.clone(), false))>
                                            <Icon name="download" class="h-4 w-4"/>
                                        </button>
                                    })}
                                    <button class=BTN_GHOST title="Delete from the service" on:click=move |_| act.run((id2.clone(), true))>
                                        <Icon name="trash" class="h-4 w-4"/>
                                    </button>
                                </div>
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

#[component]
fn ClientRow(t: ClientTorrent, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let confirm = RwSignal::new(false);
    let hash = t.hash.clone();
    let act = Callback::new(move |action: &'static str| {
        let hash = hash.clone();
        leptos::task::spawn_local(async move {
            match ipc::client_action(&hash, action).await {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    });
    let paused = matches!(t.state.as_str(), "paused" | "completed");
    let pct = t.progress * 100.0;
    let status = match &t.error {
        Some(e) => e.clone(),
        None if t.finished() => format!("{} · ↑ {}/s", pretty_state(&t.state), fmt_bytes(t.up_speed)),
        None => {
            let eta = t.eta.map(|e| format!(" · {} left", fmt_eta(e))).unwrap_or_default();
            format!("{pct:.0}% · {} · ↓ {}/s · ↑ {}/s{eta}", pretty_state(&t.state), fmt_bytes(t.down_speed), fmt_bytes(t.up_speed))
        }
    };
    view! {
        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
            <div class="flex items-center gap-4">
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium" title=t.name.clone()>{t.name.clone()}</p>
                    <p class="mt-0.5 truncate text-xs text-faint" title=t.save_path.clone()>{format!("{} · {}", fmt_bytes(t.size), t.save_path)}</p>
                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                        <div class=if t.finished() { "h-full rounded-full bg-success" } else { "h-full rounded-full bg-accent" } style=format!("width:{pct:.1}%")></div>
                    </div>
                    <p class=if t.error.is_some() { "mt-1.5 text-xs text-danger" } else { "mt-1.5 text-xs text-muted" }>{status}</p>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    <button class=BTN_GHOST title=if paused { "Resume" } else { "Pause" } on:click=move |_| act.run(if paused { "resume" } else { "pause" })>
                        <Icon name=if paused { "play" } else { "pause" } class="h-4 w-4"/>
                    </button>
                    <button class=BTN_GHOST title="Remove" on:click=move |_| confirm.set(true)>
                        <Icon name="trash" class="h-4 w-4"/>
                    </button>
                </div>
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">"Remove this torrent from the client?"</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>"Cancel"</button>
                    <button class=BTN on:click=move |_| act.run("remove")>"Keep files"</button>
                    <button class=BTN_DANGER on:click=move |_| act.run("delete")>"Delete files"</button>
                </div>
            </Show>
        </div>
    }
}

fn pretty_state(s: &str) -> String {
    match s {
        "live" => "Seeding".into(),
        "paused" => "Paused".into(),
        other => crate::util::pretty_enum(other),
    }
}

#[component]
fn MangaList(list: RwSignal<Option<Vec<MangaDownload>>>, refresh: Callback<()>) -> impl IntoView {
    view! {
        {move || match list.get() {
            None => view! { <p class="text-sm text-muted">"…"</p> }.into_any(),
            Some(l) if l.is_empty() => view! { <Empty message=t("downloads.empty")/> }.into_any(),
            Some(l) => {
                let active = l.iter().filter(|d| d.state == "queued" || d.state == "active").count();
                view! {
                    <Show when=move || { active > 0 }>
                        <p class="mb-3 text-xs text-muted">{format!("{active} in queue")}</p>
                    </Show>
                    <div class="flex flex-col divide-y divide-border overflow-hidden rounded-2xl bg-surface ring-1 ring-border">
                        <For each=move || l.clone() key=|d| (d.id.clone(), d.state.clone(), d.pages_done, d.items_done, d.error.clone()) let:d>
                            <MangaRow d=d refresh=refresh/>
                        </For>
                    </div>
                }.into_any()
            }
        }}
    }
}

#[component]
fn MangaRow(d: MangaDownload, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let id = StoredValue::new(d.id.clone());
    let total = d.pages_total.unwrap_or(0);
    let items = d.items.max(1);
    let page_part = if total > 0 { d.pages_done as f64 / total as f64 } else { 0.0 };
    let pct = ((d.items_done as f64 + page_part) / items as f64 * 100.0).clamp(0.0, 100.0);
    let (status, class) = match d.state.as_str() {
        "done" => ("Downloaded".to_string(), "text-success"),
        "failed" => (d.error.clone().unwrap_or_else(|| "Failed".into()), "text-danger"),
        "active" if items > 1 => {
            let current = d.current.map(|c| format!("Ch {} · ", fmt_num(c))).unwrap_or_default();
            (format!("{current}{} of {items} chapters · {} / {total} pages", (d.items_done + 1).min(items), d.pages_done), "text-accent-fg")
        }
        "active" => (format!("{} / {} pages", d.pages_done, total), "text-accent-fg"),
        "paused" => ("Paused".to_string(), "text-muted"),
        _ => ("Queued".to_string(), "text-muted"),
    };
    let kind = match d.kind {
        Grouping::Chapter => "Chapter".to_string(),
        Grouping::Bundle => format!("Bundle · {items} chapters"),
        Grouping::Volume => format!("Volume · {items} chapters"),
    };
    let heading = d.series.clone().unwrap_or_else(|| d.title.clone());
    let failed = d.state == "failed";
    let active = d.state == "active";
    let done = d.state == "done";
    let paused = d.state == "paused";
    let can_pause = active || d.state == "queued";

    let act = move |action: &'static str| {
        leptos::task::spawn_local(async move {
            let id = id.get_value();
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

    view! {
        <div class="flex items-center gap-4 px-4 py-3">
            <div class="min-w-0 flex-1">
                <p class="flex items-center gap-2 truncate text-sm">
                    <span class="truncate font-medium" title=heading.clone()>{heading.clone()}</span>
                    <span class="shrink-0 text-muted">{format!("· {}", d.label)}</span>
                    <span class="shrink-0 rounded-md bg-raised px-1.5 py-0.5 text-[11px] font-medium text-muted">{d.format.label()}</span>
                </p>
                <p class=format!("mt-0.5 truncate text-xs {class}") title=status.clone()>{format!("{kind} · {status}")}</p>
                {(active || (paused && pct > 0.0)).then(|| view! {
                    <div class="mt-2 h-1 overflow-hidden rounded-full bg-raised">
                        <div class=if paused { "h-full rounded-full bg-active" } else { "h-full rounded-full bg-accent" } style=format!("width:{pct:.1}%")></div>
                    </div>
                })}
            </div>
            {can_pause.then(|| view! { <button class=BTN_GHOST title=t("action.pause") on:click=move |_| act("pause")><Icon name="pause" class="h-4 w-4"/></button> })}
            {paused.then(|| view! { <button class=BTN_GHOST title=t("action.resume") on:click=move |_| act("retry")><Icon name="play" class="h-4 w-4"/></button> })}
            {failed.then(|| view! { <button class=BTN_GHOST title="Retry" on:click=move |_| act("retry")><Icon name="refresh" class="h-4 w-4"/></button> })}
            {(!active).then(|| view! { <button class=BTN_GHOST title=if done { "Delete file" } else { "Remove" } on:click=move |_| act("delete")><Icon name="trash" class="h-4 w-4"/></button> })}
        </div>
    }
}
