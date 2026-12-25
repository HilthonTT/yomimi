use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{LocalSeries, MediaKind, Playlist, PlaylistItem};

use crate::app::{LocalVersion, Playback};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_GHOST, BTN_PRIMARY, INPUT, SELECT};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::fmt_num;

#[component]
pub fn Playlists() -> impl IntoView {
    let toast = toasts();
    let navigate = use_navigate();
    let playback = expect_context::<Playback>().0;
    let local_version = expect_context::<LocalVersion>().0;
    let version = RwSignal::new(0u32);
    let lists = LocalResource::new(move || {
        version.track();
        local_version.track();
        ipc::playlists()
    });
    let editing = RwSignal::new(None::<Playlist>);
    let starting = RwSignal::new(None::<i64>);
    let confirm_delete = RwSignal::new(None::<i64>);

    let play = move |id: i64| {
        if starting.get_untracked().is_some() {
            return;
        }
        starting.set(Some(id));
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match ipc::play_playlist(id, None).await {
                Ok(s) => {
                    playback.set(Some(s));
                    navigate("/watch", Default::default());
                }
                Err(e) => toast.error(tf("playlists.start_failed", &[&e])),
            }
            starting.set(None);
        });
    };
    let remove = move |id: i64| {
        if confirm_delete.get_untracked() != Some(id) {
            confirm_delete.set(Some(id));
            return;
        }
        confirm_delete.set(None);
        leptos::task::spawn_local(async move {
            match ipc::delete_playlist(id).await {
                Ok(()) => version.update(|v| *v += 1),
                Err(e) => toast.error(tf("playlists.delete_failed", &[&e])),
            }
        });
    };

    view! {
        <section class="mb-10">
            <div class="mb-4 flex items-center justify-between gap-4">
                <div>
                    <h2 class="text-lg font-semibold tracking-tight">{t("playlists.title")}</h2>
                    <p class="mt-0.5 text-sm text-muted">{t("playlists.hint")}</p>
                </div>
                <Show when=move || editing.get().is_none()>
                    <button class=BTN on:click=move |_| editing.set(Some(Playlist { id: 0, name: String::new(), items: vec![] }))>
                        <Icon name="plus" class="h-4 w-4"/>{t("playlists.new")}
                    </button>
                </Show>
            </div>
            {move || editing.get().map(|p| view! {
                <Editor playlist=p on_done=Callback::new(move |saved: bool| {
                    editing.set(None);
                    if saved {
                        version.update(|v| *v += 1);
                    }
                })/>
            })}
            {move || {
                let play = play.clone();
                match lists.get() {
                    None => return Some(view! { <p class="text-sm text-faint">{t("playlists.loading")}</p> }.into_any()),
                    Some(Err(e)) => return Some(view! {
                        <p class="text-sm text-danger">{tf("playlists.load_failed", &[&e])}</p>
                        <button class=format!("{BTN_GHOST} mt-2 -ml-3") on:click=move |_| lists.refetch()>{t("playlists.try_again")}</button>
                    }.into_any()),
                    Some(Ok(_)) => {}
                }
                lists.get().and_then(|r| r.ok()).filter(|l| !l.is_empty()).map(|list| view! {
                    <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
                        {list.into_iter().map(|p| {
                            let play = play.clone();
                            let id = p.id;
                            let ready = p.items.iter().filter(|i| i.available).count();
                            let covers: Vec<String> = {
                                let mut seen = vec![];
                                for i in &p.items {
                                    if let Some(c) = i.media.as_ref().map(|m| crate::util::cover_of(m)()).filter(|c| !c.is_empty() && !seen.contains(c)) {
                                        seen.push(c);
                                    }
                                }
                                seen.into_iter().take(3).collect()
                            };
                            let p2 = p.clone();
                            view! {
                                <div class="flex flex-col gap-3 rounded-2xl bg-surface p-4 ring-1 ring-border">
                                    <div class="flex items-center gap-4">
                                        <div class="flex shrink-0 -space-x-6">
                                            {covers.into_iter().map(|c| view! { <img src=c class="h-16 w-11 rounded-md bg-raised object-cover shadow-lg shadow-black/40 ring-2 ring-surface" loading="lazy"/> }).collect_view()}
                                        </div>
                                        <div class="min-w-0 flex-1">
                                            <p class="truncate text-sm font-semibold" title=p.name.clone()>{p.name.clone()}</p>
                                            <p class="mt-0.5 text-xs text-faint">
                                                {if p.items.len() == 1 { t("playlists.one_episode").to_string() } else { tf("dl.episodes", &[&p.items.len().to_string()]) }}
                                                {(ready < p.items.len()).then(|| tf("playlists.not_on_disk", &[&(p.items.len() - ready).to_string()]))}
                                            </p>
                                        </div>
                                    </div>
                                    <div class="flex items-center gap-1 border-t border-border pt-3">
                                        <button class="inline-flex items-center gap-2 rounded-pill bg-accent px-4 py-1.5 text-sm font-semibold text-white transition-colors duration-150 hover:bg-accent-hi disabled:opacity-40" disabled=move || ready == 0 || starting.get().is_some() on:click=move |_| play(id)>
                                            <Icon name="play" class="h-3.5 w-3.5"/>{move || if starting.get() == Some(id) { t("playlists.starting") } else { t("details.play") }}
                                        </button>
                                        <span class="flex-1"></span>
                                        <button class="grid h-8 w-8 place-items-center rounded-full text-faint hover:bg-hover hover:text-text" title=t("schedule.edit") aria-label=t("schedule.edit") on:click=move |_| editing.set(Some(p2.clone()))>
                                            <Icon name="settings" class="h-4 w-4"/>
                                        </button>
                                        <Show when=move || confirm_delete.get() == Some(id) fallback=move || view! {
                                            <button class="grid h-8 w-8 place-items-center rounded-full text-faint hover:bg-hover hover:text-danger" title=t("action.delete") aria-label=t("action.delete") on:click=move |_| remove(id)>
                                                <Icon name="trash" class="h-4 w-4"/>
                                            </button>
                                        }>
                                            <button class=BTN_GHOST on:click=move |_| confirm_delete.set(None)>{t("playlists.keep")}</button>
                                            <button class="rounded-pill bg-danger/15 px-3 py-1.5 text-sm font-medium text-danger hover:bg-danger/25" on:click=move |_| remove(id)>{t("playlists.delete")}</button>
                                        </Show>
                                    </div>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any())
            }}
        </section>
    }
}

#[component]
fn Editor(playlist: Playlist, on_done: Callback<bool>) -> impl IntoView {
    let toast = toasts();
    let name = RwSignal::new(playlist.name.clone());
    let items = RwSignal::new(playlist.items.clone());
    let id = playlist.id;
    let series = LocalResource::new(ipc::local_library);
    let picked = RwSignal::new(None::<String>);
    let saving = RwSignal::new(false);

    let anime = move || -> Vec<LocalSeries> {
        series
            .get()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.kind == MediaKind::Anime && s.media.is_some())
            .collect()
    };
    let current = move || {
        picked
            .get()
            .and_then(|k| anime().into_iter().find(|s| s.series_key == k))
    };
    let add = move |s: &LocalSeries, eps: Vec<f64>| {
        let Some(m) = s.media.clone() else { return };
        items.update(|list| {
            for e in eps {
                if !list.iter().any(|i| i.media_id == m.id && i.episode == e) {
                    list.push(PlaylistItem {
                        media_id: m.id,
                        episode: e,
                        media: Some(m.clone()),
                        available: true,
                    });
                }
            }
        });
    };
    let shift = move |i: usize, up: bool| {
        items.update(|list| {
            let j = if up {
                i.checked_sub(1)
            } else {
                Some(i + 1).filter(|j| *j < list.len())
            };
            if let Some(j) = j {
                list.swap(i, j);
            }
        });
    };
    let save = move |_| {
        if saving.get_untracked() {
            return;
        }
        saving.set(true);
        let p = Playlist {
            id,
            name: name.get_untracked().trim().to_string(),
            items: items.get_untracked(),
        };
        leptos::task::spawn_local(async move {
            match ipc::save_playlist(&p).await {
                Ok(_) => on_done.run(true),
                Err(e) => {
                    toast.error(tf("playlists.save_failed", &[&e]));
                    saving.set(false);
                }
            }
        });
    };

    view! {
        <div class="mb-6 rounded-2xl bg-surface p-5 ring-1 ring-border">
            <input class=INPUT placeholder=t("playlists.name") prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e))/>
            <div class="mt-5 grid gap-6 lg:grid-cols-2">
                <div>
                    <p class="mb-2 text-xs text-muted">{t("playlists.add_from_local")}</p>
                    <select class=SELECT style="width: 100%" on:change=move |e| {
                        let v = event_target_value(&e);
                        picked.set((!v.is_empty()).then_some(v));
                    }>
                        <option value="">{t("playlists.choose_series")}</option>
                        {move || anime().into_iter().map(|s| {
                            let title = s.media.as_ref().map(|m| m.title.display()).unwrap_or(s.title.clone());
                            view! { <option value=s.series_key.clone()>{title}</option> }
                        }).collect_view()}
                    </select>
                    {move || current().map(|s| {
                        let s_all = s.clone();
                        let watched = s.progress.unwrap_or(0.0);
                        let unwatched: Vec<f64> = s.units.iter().copied().filter(|u| *u > watched).collect();
                        let s_unwatched = s.clone();
                        view! {
                            <div class="mt-3 flex flex-wrap gap-1.5">
                                {s.units.iter().copied().map(|u| {
                                    let s2 = s.clone();
                                    let mid = s.media.as_ref().map(|m| m.id);
                                    let added = move || items.get().iter().any(|i| Some(i.media_id) == mid && i.episode == u);
                                    view! {
                                        <button
                                            class=move || if added() { "min-w-10 rounded-lg bg-accent-bg px-2 py-1 text-xs tabular-nums text-accent-fg" } else { "min-w-10 rounded-lg bg-raised px-2 py-1 text-xs tabular-nums text-muted hover:bg-hover hover:text-text" }
                                            on:click=move |_| add(&s2, vec![u])
                                        >{fmt_num(u)}</button>
                                    }
                                }).collect_view()}
                            </div>
                            <div class="mt-3 flex gap-2">
                                <button class=BTN_GHOST on:click=move |_| add(&s_all, s_all.units.clone())>{t("playlists.add_all")}</button>
                                {(!unwatched.is_empty()).then(|| view! {
                                    <button class=BTN_GHOST on:click=move |_| add(&s_unwatched, unwatched.clone())>{t("playlists.add_unwatched")}</button>
                                })}
                            </div>
                        }
                    })}
                </div>
                <div>
                    <p class="mb-2 text-xs text-muted">{move || tf("playlists.count", &[&items.get().len().to_string()])}</p>
                    <div class="flex max-h-80 flex-col gap-1 overflow-y-auto">
                        {move || items.get().into_iter().enumerate().map(|(i, item)| {
                            let title = item.media.as_ref().map(|m| m.title.display()).unwrap_or_else(|| format!("#{}", item.media_id));
                            view! {
                                <div class=if item.available { "flex items-center gap-2 rounded-lg bg-raised px-3 py-1.5" } else { "flex items-center gap-2 rounded-lg bg-raised px-3 py-1.5 opacity-50" }>
                                    <span class="w-6 shrink-0 text-xs tabular-nums text-faint">{i + 1}</span>
                                    <span class="min-w-0 flex-1 truncate text-sm">{format!("{title} · {}", fmt_num(item.episode))}</span>
                                    <button class="grid h-6 w-6 place-items-center rounded text-faint hover:text-text" title=t("playlists.move_up") aria-label=t("playlists.move_up") on:click=move |_| shift(i, true)>
                                        <Icon name="left" class="h-3.5 w-3.5 rotate-90"/>
                                    </button>
                                    <button class="grid h-6 w-6 place-items-center rounded text-faint hover:text-text" title=t("playlists.move_down") aria-label=t("playlists.move_down") on:click=move |_| shift(i, false)>
                                        <Icon name="down" class="h-3.5 w-3.5"/>
                                    </button>
                                    <button class="grid h-6 w-6 place-items-center rounded text-faint hover:text-danger" title=t("action.remove") aria-label=t("action.remove") on:click=move |_| items.update(|l| { l.remove(i); })>
                                        <Icon name="x" class="h-3.5 w-3.5"/>
                                    </button>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </div>
            </div>
            <div class="mt-5 flex justify-end gap-2">
                <button class=BTN_GHOST on:click=move |_| on_done.run(false)>{t("action.cancel")}</button>
                <button class=BTN_PRIMARY disabled=move || saving.get() || name.get().trim().is_empty() || items.get().is_empty() on:click=save>{t("playlists.save")}</button>
            </div>
        </div>
    }
}
