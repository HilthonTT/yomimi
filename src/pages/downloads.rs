use std::time::Duration;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{MangaDownload, TorrentStatus};

use crate::app::{AppSettings, Playback};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_GHOST, Empty, PageHeader, Tabs};
use crate::i18n::t;
use crate::ipc;
use crate::util::{fmt_bytes, fmt_num};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Torrents,
    Manga,
}

#[component]
pub fn Downloads() -> impl IntoView {
    let toast = toasts();
    let tab = RwSignal::new(Tab::Torrents);
    let torrents = RwSignal::new(None::<Vec<TorrentStatus>>);
    let manga = RwSignal::new(None::<Vec<MangaDownload>>);

    let refresh = move || {
        leptos::task::spawn_local(async move {
            match ipc::list_torrents().await {
                Ok(l) if torrents.get_untracked().as_ref() != Some(&l) => torrents.set(Some(l)),
                Ok(_) => {}
                Err(e) => leptos::logging::warn!("torrents: {e}"),
            }
            match ipc::list_downloads().await {
                Ok(l) if manga.get_untracked().as_ref() != Some(&l) => manga.set(Some(l)),
                Ok(_) => {}
                Err(e) => leptos::logging::warn!("downloads: {e}"),
            }
        });
    };
    refresh();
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
                <Tabs options=vec![(Tab::Torrents, t("downloads.torrents").to_string()), (Tab::Manga, t("downloads.manga").to_string())] value=tab/>
            </div>
            {move || match tab.get() {
                Tab::Torrents => view! { <TorrentList list=torrents refresh=Callback::new(move |_| refresh())/> }.into_any(),
                Tab::Manga => view! { <MangaList list=manga refresh=Callback::new(move |_| refresh())/> }.into_any(),
            }}
            </div>
        </div>
    }
}

#[component]
fn TorrentList(list: RwSignal<Option<Vec<TorrentStatus>>>, refresh: Callback<()>) -> impl IntoView {
    let settings = expect_context::<AppSettings>().0;
    let seeding = move || settings.get().is_some_and(|s| s.seeding_enabled);
    view! {
        <Show when=move || seeding() && list.get().is_some_and(|l| l.iter().any(|t| t.finished))>
            <div class="mb-4 flex items-start gap-3 rounded-xl bg-accent-bg px-4 py-3 text-sm text-accent-fg">
                <Icon name="upload" class="mt-0.5 h-4 w-4 shrink-0"/>
                <p>{t("downloads.seeding")}</p>
            </div>
        </Show>
        {move || match list.get() {
            None => view! { <p class="text-sm text-muted">"…"</p> }.into_any(),
            Some(l) if l.is_empty() => view! { <Empty message=t("downloads.empty")/> }.into_any(),
            Some(l) => view! {
                <div class="flex flex-col gap-3">
                    <For each=move || l.clone() key=|t| (t.id, t.progress_bytes, t.state.clone(), t.peers, (t.down_mbps * 10.0) as i64) let:t>
                        <TorrentRow t=t refresh=refresh/>
                    </For>
                </div>
            }.into_any(),
        }}
    }
}

#[component]
fn TorrentRow(t: TorrentStatus, refresh: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let id = t.id;
    let pct = if t.total_bytes > 0 { t.progress_bytes as f64 / t.total_bytes as f64 * 100.0 } else { 0.0 };
    let paused = t.state == "paused";
    let expanded = RwSignal::new(false);
    let confirm = RwSignal::new(false);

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
        leptos::task::spawn_local(async move {
            match ipc::play_torrent_file(id, file).await {
                Ok(s) => {
                    playback.set(Some(s));
                    navigate("/watch", Default::default());
                }
                Err(e) => toast.error(e),
            }
        });
    });

    let status = if let Some(e) = &t.error {
        e.clone()
    } else if t.finished {
        format!("{} · ↑ {:.1} MB/s · {} uploaded · {} peers", pretty_state(&t.state), t.up_mbps, fmt_bytes(t.uploaded_bytes), t.peers)
    } else {
        format!("{:.0}% · ↓ {:.1} MB/s · ↑ {:.1} MB/s · {} peers", pct, t.down_mbps, t.up_mbps, t.peers)
    };
    let subtitle = match t.episode {
        Some(ep) => format!("Episode {} · {}", fmt_num(ep), fmt_bytes(t.total_bytes)),
        None => fmt_bytes(t.total_bytes),
    };
    let videos: Vec<_> = t.files.iter().filter(|f| f.is_video).cloned().collect();
    let first_video = videos.first().map(|f| f.index);
    let multi = videos.len() > 1;
    let has_error = t.error.is_some();

    view! {
        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
            <div class="flex items-center gap-4">
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium" title=t.name.clone()>{t.name.clone()}</p>
                    <p class="mt-0.5 text-xs text-faint">{subtitle}</p>
                    <div class="mt-2.5 h-1.5 overflow-hidden rounded-full bg-raised">
                        <div class=if t.finished { "h-full rounded-full bg-success" } else { "h-full rounded-full bg-accent" } style=format!("width:{pct:.1}%")></div>
                    </div>
                    <p class=if has_error { "mt-1.5 text-xs text-danger" } else { "mt-1.5 text-xs text-muted" }>{status}</p>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    {first_video.map(|f| view! {
                        <button class=BTN_GHOST title="Play" on:click=move |_| if multi { expanded.update(|e| *e = !*e) } else { play.run(f) }>
                            <Icon name="play" class="h-4 w-4"/>
                        </button>
                    })}
                    <button class=BTN_GHOST title=if paused { "Resume" } else { "Pause" } on:click=move |_| act(if paused { "resume" } else { "pause" })>
                        <Icon name=if paused { "play" } else { "pause" } class="h-4 w-4"/>
                    </button>
                    <button class=BTN_GHOST title="Remove" on:click=move |_| confirm.set(true)>
                        <Icon name="trash" class="h-4 w-4"/>
                    </button>
                </div>
            </div>
            <Show when=move || confirm.get()>
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3 text-sm">
                    <span class="mr-auto text-muted">"Remove this torrent?"</span>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>"Cancel"</button>
                    <button class=BTN on:click=move |_| act("remove")>"Keep files"</button>
                    <button class="inline-flex items-center rounded-pill bg-red-500/15 px-4 py-2 text-sm font-medium text-red-300 hover:bg-red-500/25" on:click=move |_| act("delete")>"Delete files"</button>
                </div>
            </Show>
            <Show when=move || expanded.get()>
                <div class="mt-3 flex flex-col gap-1 border-t border-border pt-3">
                    {videos.iter().map(|f| {
                        let idx = f.index;
                        let p = if f.size > 0 { f.progress as f64 / f.size as f64 * 100.0 } else { 0.0 };
                        view! {
                            <button class="flex items-center gap-3 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-hover" on:click=move |_| play.run(idx)>
                                <Icon name="play" class="h-3.5 w-3.5 shrink-0 text-muted"/>
                                <span class="min-w-0 flex-1 truncate">{f.name.clone()}</span>
                                <span class="text-xs tabular-nums text-faint">{format!("{p:.0}%")}</span>
                            </button>
                        }
                    }).collect_view()}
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
                        <For each=move || l.clone() key=|d| (d.id.clone(), d.state.clone(), d.pages_done) let:d>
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
    let pct = if total > 0 { d.pages_done as f64 / total as f64 * 100.0 } else { 0.0 };
    let (status, class) = match d.state.as_str() {
        "done" => ("Downloaded".to_string(), "text-success"),
        "failed" => (d.error.clone().unwrap_or_else(|| "Failed".into()), "text-danger"),
        "active" => (format!("{} / {} pages", d.pages_done, total), "text-accent-fg"),
        _ => ("Queued".to_string(), "text-muted"),
    };
    let failed = d.state == "failed";
    let active = d.state == "active";
    let done = d.state == "done";

    let retry = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::retry_download(&id.get_value()).await {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    };
    let delete = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::delete_download(&id.get_value(), done).await {
                Ok(()) => refresh.run(()),
                Err(e) => toast.error(e),
            }
        });
    };

    view! {
        <div class="flex items-center gap-4 px-4 py-3">
            <div class="min-w-0 flex-1">
                <p class="truncate text-sm">
                    <span class="font-medium">{d.title.clone()}</span>
                    <span class="text-muted">{format!(" · Ch {}", fmt_num(d.chapter))}</span>
                </p>
                <p class=format!("mt-0.5 truncate text-xs {class}") title=status.clone()>{status.clone()}</p>
                {active.then(|| view! {
                    <div class="mt-2 h-1 overflow-hidden rounded-full bg-raised">
                        <div class="h-full rounded-full bg-accent" style=format!("width:{pct:.1}%")></div>
                    </div>
                })}
            </div>
            {failed.then(|| view! { <button class=BTN_GHOST title="Retry" on:click=retry><Icon name="refresh" class="h-4 w-4"/></button> })}
            {(!active).then(|| view! { <button class=BTN_GHOST title=if done { "Delete file" } else { "Remove" } on:click=delete><Icon name="trash" class="h-4 w-4"/></button> })}
        </div>
    }
}
