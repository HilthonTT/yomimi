use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use yomimi_core::{
    Chapter, DownloadedChapter, LibraryEntry, ListStatus, MediaDetails, MediaKind, SourceEntry,
    SourceLink, StreamCandidate, StreamResults,
};

use crate::app::{
    AppSettings, Auth, DebridProgress, LibraryVersion, LocalVersion, MediaBase, Playback,
    ReaderCtx, ReaderState, ResumeRequest,
};
use crate::components::card::{MediaCard, Shelf};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{
    BTN, BTN_DANGER, BTN_GHOST, BTN_PRIMARY, ErrorBox, Loading, SELECT, Spinner,
};
use crate::i18n::{status_label, t, tf};
use crate::ipc;
use crate::util::{cover_of, cover_src, fmt_bytes, fmt_num, pretty_enum};

#[component]
pub fn Details() -> impl IntoView {
    let params = use_params_map();
    let id = move || {
        params
            .read()
            .get("id")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let data = LocalResource::new(move || {
        let id = id();
        async move { ipc::media_details(id).await }
    });

    view! {
        {move || match data.get() {
            None => view! { <Loading/> }.into_any(),
            Some(Err(e)) => view! { <ErrorBox message=tf("details.load_failed", &[&e]) retry=Callback::new(move |_| data.refetch())/> }.into_any(),
            Some(Ok(d)) if d.summary.id != id() => view! { <Loading/> }.into_any(),
            Some(Ok(d)) => view! { <DetailsView details=d/> }.into_any(),
        }}
    }
}

#[component]
fn DetailsView(details: MediaDetails) -> impl IntoView {
    let s = details.summary.clone();
    let entry = RwSignal::new(details.list_entry.clone());
    let expanded = RwSignal::new(false);
    let version = expect_context::<LibraryVersion>().0;
    let media_id = s.id;
    Effect::new(move |first: Option<()>| {
        version.track();
        if first.is_some() {
            leptos::task::spawn_local(async move {
                if let Ok(e) = ipc::library_entry(media_id).await
                    && entry.try_get_untracked().is_some_and(|cur| cur != e)
                {
                    entry.set(e);
                }
            });
        }
    });
    let kind = s.kind;
    let total = s.total_units();
    let cover = cover_of(&s);
    let banner = {
        let (banner, cover) = (s.banner.clone(), cover.clone());
        move || banner.clone().unwrap_or_else(&cover)
    };
    let meta: Vec<String> = [
        s.format.as_deref().map(crate::util::fmt_format),
        s.year.map(|y| y.to_string()),
        s.status.as_deref().map(pretty_enum),
        total.map(|n| {
            format!(
                "{n} {}",
                if kind == MediaKind::Anime {
                    t("details.episodes")
                } else {
                    t("details.chapters")
                }
            )
            .to_lowercase()
        }),
        s.score.map(|sc| format!("★ {sc}%")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let description = details
        .description
        .as_deref()
        .map(crate::util::plain_text)
        .unwrap_or_default();
    let relations = details.relations.clone();
    let recs = details.recommendations.clone();

    view! {
        <div class="pb-16">
            <div class="relative h-[300px] w-full overflow-hidden">
                <img src=banner class="banner-fade h-full w-full object-cover opacity-50"/>
                <div class="absolute inset-0 bg-gradient-to-t from-bg to-transparent"></div>
            </div>
            <div class="relative -mt-40 flex gap-8 px-10">
                <div class="group/cover relative w-48 shrink-0 self-start">
                    <img src=cover alt="" class="aspect-[2/3] w-full rounded-card bg-raised object-cover shadow-2xl shadow-black/60"/>
                    {ipc::is_tauri().then(|| view! { <CoverButtons media_id=media_id/> })}
                </div>
                <div class="min-w-0 flex-1 pt-16">
                    <h1 class="text-3xl font-bold tracking-tight">{s.title.display()}</h1>
                    {s.title.romaji.clone().filter(|r| Some(r) != s.title.english.as_ref()).map(|r| view! { <p class="mt-1 text-sm text-faint">{r}</p> })}
                    <p class="mt-3 text-sm text-muted">{meta.join("  ·  ")}</p>
                    <div class="mt-3 flex flex-wrap gap-1.5">
                        {details.genres.iter().map(|g| view! { <span class="rounded-pill bg-surface px-2.5 py-1 text-xs text-muted">{g.clone()}</span> }).collect_view()}
                    </div>
                    <LibraryControls media_id=s.id kind=kind total=total entry=entry
                        airing=kind == MediaKind::Anime && matches!(s.status.as_deref(), Some("RELEASING") | Some("NOT_YET_RELEASED"))/>
                </div>
            </div>
            <Show when={let d = description.clone(); move || !d.is_empty()}>
                <div class="mt-8 max-w-4xl px-10">
                    <p class=move || if expanded.get() { "whitespace-pre-line text-sm leading-relaxed text-muted" } else { "line-clamp-4 whitespace-pre-line text-sm leading-relaxed text-muted" }>
                        {description.clone()}
                    </p>
                    <button class="mt-2 text-xs text-accent-fg hover:underline" on:click=move |_| expanded.update(|e| *e = !*e)>
                        {move || if expanded.get() { t("details.less") } else { t("details.more") }}
                    </button>
                </div>
            </Show>
            <NoteBox media_id=media_id/>
            <div class="mt-10 px-10">
                {match kind {
                    MediaKind::Anime => view! { <EpisodeList details=details.clone() entry=entry/> }.into_any(),
                    MediaKind::Manga => view! { <ChapterList details=details.clone() entry=entry/> }.into_any(),
                }}
            </div>
            <div class="mt-12">
                {(!relations.is_empty()).then(|| view! {
                    <Shelf title=t("details.related").to_string()>
                        {relations.into_iter().map(|m| view! { <MediaCard media=m/> }).collect_view()}
                    </Shelf>
                })}
                {(!recs.is_empty()).then(|| view! {
                    <Shelf title=t("details.recommended").to_string()>
                        {recs.into_iter().map(|m| view! { <MediaCard media=m/> }).collect_view()}
                    </Shelf>
                })}
            </div>
        </div>
    }
}

#[component]
fn LibraryControls(
    media_id: i64,
    kind: MediaKind,
    total: Option<i64>,
    entry: RwSignal<Option<LibraryEntry>>,
    airing: bool,
) -> impl IntoView {
    let toast = toasts();
    let busy = RwSignal::new(false);
    let rule_version = RwSignal::new(0u32);
    let rule = LocalResource::new(move || {
        rule_version.track();
        async move {
            if !airing {
                return None;
            }
            ipc::auto_rules()
                .await
                .ok()?
                .into_iter()
                .find(|r| r.rule.media_id == media_id)
                .map(|r| r.rule)
        }
    });
    let rule_busy = RwSignal::new(false);
    let (auto_off, auto_on) = (t("details.auto_dl_off"), t("details.auto_dl_on"));
    let toggle_rule = move |_| {
        if rule_busy.get_untracked() {
            return;
        }
        rule_busy.set(true);
        let current = rule.get_untracked().flatten();
        let progress = entry.get_untracked().map(|e| e.progress).unwrap_or(0.0);
        leptos::task::spawn_local(async move {
            let res = match current {
                Some(r) => ipc::delete_auto_rule(r.id).await.map(|_| auto_off),
                None => {
                    let r = yomimi_core::AutoRule {
                        media_id,
                        from_episode: progress.floor() as i64 + 1,
                        ..Default::default()
                    };
                    ipc::save_auto_rule(&r).await.map(|_| auto_on)
                }
            };
            match res {
                Ok(msg) => {
                    toast.info(msg);
                    rule_version.update(|v| *v += 1);
                }
                Err(e) => toast.error(e),
            }
            rule_busy.set(false);
        });
    };

    let apply = move |fut: std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Option<LibraryEntry>, String>>>,
    >| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match fut.await {
                Ok(e) => entry.set(e),
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };

    let confirm_remove = RwSignal::new(false);
    let auth = expect_context::<Auth>().0;
    let remove = move |_| {
        confirm_remove.set(false);
        apply(Box::pin(async move {
            ipc::remove_entry(media_id).await.map(|_| None)
        }));
    };
    let set_status = move |v: String| {
        if v == "REMOVE" {
            confirm_remove.set(true);
        } else if let Some(s) = ListStatus::parse(&v) {
            apply(Box::pin(async move {
                ipc::set_status(media_id, s, None).await.map(Some)
            }));
        }
    };
    let pending = RwSignal::new(None::<f64>);
    let progress_failed = t("details.progress_failed");
    let step_seq = StoredValue::new(0u32);
    // Not sent yet, because more clicks may follow.
    let unsent = StoredValue::new(None::<f64>);
    on_cleanup(move || {
        if let Some(Some(next)) = unsent.try_get_value() {
            leptos::task::spawn_local(async move {
                if let Err(err) = ipc::set_progress(media_id, next).await {
                    toast.error(progress_failed.replace("{0}", &err));
                }
            });
        }
    });
    let step = move |delta: f64| {
        let current = pending
            .get_untracked()
            .or_else(|| entry.get_untracked().map(|e| e.progress))
            .unwrap_or(0.0);
        let next = (current + delta).max(0.0);
        let next = total.map(|t| next.min(t as f64)).unwrap_or(next);
        pending.set(Some(next));
        unsent.set_value(Some(next));
        step_seq.update_value(|n| *n += 1);
        let n = step_seq.get_value();
        set_timeout(
            move || {
                if step_seq.try_get_value() != Some(n) {
                    return;
                }
                unsent.set_value(None);
                leptos::task::spawn_local(async move {
                    let res = ipc::set_progress(media_id, next).await;
                    if let Err(err) = &res {
                        toast.error(progress_failed.replace("{0}", err));
                    }
                    if step_seq.try_get_value() != Some(n) {
                        return;
                    }
                    if let Ok(e) = res {
                        entry.set(Some(e));
                    }
                    pending.set(None);
                });
            },
            std::time::Duration::from_millis(400),
        );
    };
    let unit = if kind == MediaKind::Anime {
        "details.ep_n"
    } else {
        "details.ch_n"
    };

    view! {
        <div class="mt-6 flex flex-wrap items-center gap-3">
            {move || match entry.get() {
                None => view! {
                    <button class=BTN_PRIMARY disabled=move || busy.get() on:click=move |_| set_status("PLANNING".into())>
                        <Icon name="plus" class="h-4 w-4"/>{t("details.add")}
                    </button>
                }.into_any(),
                Some(_) if confirm_remove.get() => view! {
                    <div class="flex flex-wrap items-center gap-3 rounded-2xl bg-surface px-4 py-3 ring-1 ring-border" role="alertdialog" aria-label=t("details.remove")>
                        <p class="max-w-md text-sm">
                            {move || if auth.with(|a| a.as_ref().is_some_and(|a| a.viewer.is_some())) { t("details.remove_anilist") } else { t("details.remove_local") }}
                        </p>
                        <button class=BTN_GHOST on:click=move |_| confirm_remove.set(false)>{t("action.cancel")}</button>
                        <button class=BTN_DANGER on:click=remove>{t("action.remove")}</button>
                    </div>
                }.into_any(),
                Some(e) => view! {
                    <select class=SELECT disabled=move || busy.get() on:change=move |ev| set_status(event_target_value(&ev))>
                        {ListStatus::ALL.iter().map(|s| view! {
                            <option value=s.as_str() selected=e.status == *s>{status_label(*s, kind)}</option>
                        }).collect_view()}
                        <option value="REMOVE">{t("details.remove")}</option>
                    </select>
                    <div class="flex items-center gap-1 rounded-pill bg-surface p-1">
                        <button class="grid h-8 w-8 place-items-center rounded-full text-muted hover:bg-hover hover:text-text" title=t("details.one_less") aria-label=t("details.one_less") on:click=move |_| step(-1.0)>
                            <Icon name="minus" class="h-4 w-4"/>
                        </button>
                        <span class="min-w-20 px-2 text-center text-sm tabular-nums">
                            {move || tf(unit, &[&fmt_num(pending.get().unwrap_or(e.progress))])}
                            {total.map(|t| format!(" / {t}"))}
                        </span>
                        <button class="grid h-8 w-8 place-items-center rounded-full text-muted hover:bg-hover hover:text-text" title=t("details.one_more") aria-label=t("details.one_more") on:click=move |_| step(1.0)>
                            <Icon name="plus" class="h-4 w-4"/>
                        </button>
                    </div>
                    {(!e.synced).then(|| view! { <span class="text-xs text-faint" title=t("details.will_sync")>{format!("● {}", t("details.not_synced"))}</span> })}
                    {e.synced.then(|| view! { <CustomListsButton media_id=media_id kind=kind/> })}
                }.into_any(),
            }}
            {airing.then(|| view! {
                <button class=BTN_GHOST title=t("details.auto_dl_hint") disabled=move || rule_busy.get() on:click=toggle_rule>
                    {move || if rule.get().flatten().is_some() {
                        view! { <Icon name="check" class="h-4 w-4 text-accent-fg"/>{t("details.auto_downloading")} }.into_any()
                    } else {
                        view! { <Icon name="download" class="h-4 w-4"/>{t("details.auto_download")} }.into_any()
                    }}
                </button>
            })}
        </div>
    }
}

/// Saves whatever is typed until nothing is left to save, one request at a time so an older
/// text never lands last. The signals are reference-counted, so this finishes after the page closes.
fn save_note(
    media_id: i64,
    text: ArcRwSignal<String>,
    saved: ArcRwSignal<String>,
    saving: ArcRwSignal<bool>,
    toast: crate::components::toasts::Toasts,
) {
    if saving.get_untracked() {
        return;
    }
    saving.set(true);
    leptos::task::spawn_local(async move {
        while text.get_untracked() != saved.get_untracked() {
            let now = text.get_untracked();
            if let Err(e) = ipc::set_media_note(media_id, &now).await {
                toast.error(tf("details.note_failed", &[&e]));
                break;
            }
            saved.set(now);
        }
        saving.set(false);
    });
}

/// Over the cover while the pointer or the keyboard is on it.
#[component]
fn CoverButtons(media_id: i64) -> impl IntoView {
    const BUTTON: &str = "rounded-pill bg-black/70 px-3 py-1.5 text-xs font-medium text-white backdrop-blur-sm transition-colors duration-150 hover:bg-black/90";
    let toast = toasts();
    let covers = expect_context::<crate::app::CustomCovers>().0;
    let custom = Memo::new(move |_| covers.with(|c| c.contains_key(&media_id)));
    // The backend announces the change, which updates every place that shows this cover.
    let choose = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::choose_cover(media_id).await {
                toast.error(e);
            }
        });
    };
    let clear = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::clear_cover(media_id).await {
                toast.error(e);
            }
        });
    };
    view! {
        <div class="absolute inset-x-2 bottom-2 flex flex-wrap justify-center gap-1.5 opacity-0 transition-opacity duration-150 group-hover/cover:opacity-100 group-focus-within/cover:opacity-100">
            <button class=BUTTON on:click=choose>{t("details.cover_change")}</button>
            <Show when=move || custom.get()>
                <button class=BUTTON on:click=clear>{t("details.cover_reset")}</button>
            </Show>
        </div>
    }
}

#[component]
fn NoteBox(media_id: i64) -> impl IntoView {
    let toast = toasts();
    let (text, saved, saving) = (
        ArcRwSignal::new(String::new()),
        ArcRwSignal::new(String::new()),
        ArcRwSignal::new(false),
    );
    // Nothing shows until the note is loaded, so a failure can't end in overwriting it.
    let loaded = RwSignal::new(false);
    let editing = RwSignal::new(false);
    {
        let (text, saved) = (text.clone(), saved.clone());
        leptos::task::spawn_local(async move {
            match ipc::media_note(media_id).await {
                Ok(note) => {
                    let note = note.unwrap_or_default();
                    saved.set(note.clone());
                    text.set(note);
                    loaded.try_set(true);
                }
                Err(e) => toast.error(e),
            }
        });
    }
    let save = {
        let (text, saved, saving) = (text.clone(), saved.clone(), saving.clone());
        StoredValue::new(move || {
            save_note(media_id, text.clone(), saved.clone(), saving.clone(), toast)
        })
    };
    on_cleanup({
        let save = save.get_value();
        move || save()
    });
    let area = NodeRef::<leptos::html::Textarea>::new();
    Effect::new(move |_| {
        if let Some(el) = area.get() {
            let _ = el.focus();
        }
    });
    let seq = StoredValue::new(0u32);
    let typed = move || {
        seq.update_value(|n| *n += 1);
        let n = seq.get_value();
        set_timeout(
            move || {
                if seq.try_get_value() == Some(n) {
                    save.with_value(|s| s());
                }
            },
            std::time::Duration::from_millis(600),
        );
    };
    let done = move |_| {
        save.with_value(|s| s());
        editing.set(false);
    };
    let (text, saved) = (RwSignal::from(text), RwSignal::from(saved));
    let blank = Memo::new(move |_| text.with(|n| n.trim().is_empty()));
    view! {
        <Show when=move || loaded.get()>
            <div class="mt-6 max-w-4xl px-10">
                {move || if editing.get() {
                    view! {
                        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
                            <textarea
                                class="block min-h-28 w-full resize-y rounded-xl border border-border bg-bg px-3.5 py-2.5 text-sm leading-relaxed text-text placeholder:text-faint focus:border-accent focus:outline-none"
                                aria-label=t("details.note")
                                placeholder=t("details.note_placeholder")
                                node_ref=area
                                prop:value=text.get_untracked()
                                on:input=move |e| { text.set(event_target_value(&e)); typed() }
                            ></textarea>
                            <div class="mt-3 flex items-center justify-between gap-3">
                                <p class="text-xs text-faint">{move || if text.get() == saved.get() { t("details.note_saved") } else { t("details.note_saving") }}</p>
                                <button class=BTN on:click=done>{t("details.note_done")}</button>
                            </div>
                        </div>
                    }.into_any()
                } else if blank.get() {
                    view! { <button class=format!("{BTN_GHOST} -ml-3") on:click=move |_| editing.set(true)><Icon name="file" class="h-4 w-4"/>{t("details.note_add")}</button> }.into_any()
                } else {
                    view! {
                        <div class="rounded-2xl bg-surface p-4 ring-1 ring-border">
                            <div class="flex items-center justify-between gap-3">
                                <h2 class="text-sm font-semibold">{t("details.note")}</h2>
                                <button class=BTN_GHOST on:click=move |_| editing.set(true)>{t("details.note_edit")}</button>
                            </div>
                            <p class="mt-1 whitespace-pre-wrap break-words text-sm leading-relaxed text-muted">{move || text.get()}</p>
                        </div>
                    }.into_any()
                }}
            </div>
        </Show>
    }
}

#[component]
fn CustomListsButton(media_id: i64, kind: MediaKind) -> impl IntoView {
    let toast = toasts();
    let open = RwSignal::new(false);
    let lists = RwSignal::new(None::<Vec<(String, bool)>>);
    let saving = RwSignal::new(false);
    leptos::task::spawn_local(async move {
        if let Ok(all) = ipc::custom_lists(Some(kind)).await {
            lists.try_set(Some(
                all.into_iter()
                    .map(|l| {
                        let on = l.media_ids.contains(&media_id);
                        (l.name, on)
                    })
                    .collect(),
            ));
        }
    });
    let toggle = move |name: String| {
        if saving.get_untracked() {
            return;
        }
        let before = lists.get_untracked().unwrap_or_default();
        let after: Vec<(String, bool)> = before
            .iter()
            .map(|(n, on)| (n.clone(), if *n == name { !on } else { *on }))
            .collect();
        let chosen: Vec<String> = after
            .iter()
            .filter(|(_, on)| *on)
            .map(|(n, _)| n.clone())
            .collect();
        lists.set(Some(after));
        saving.set(true);
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::set_custom_lists(media_id, &chosen).await {
                lists.try_set(Some(before));
                toast.error(e);
            }
            saving.try_set(false);
        });
    };
    view! {
        <Show when=move || lists.with(|l| l.as_ref().is_some_and(|l| !l.is_empty()))>
            <div class="relative">
                <button class=BTN_GHOST aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                    <Icon name="library" class="h-4 w-4"/>
                    {move || {
                        let n = lists.with(|l| l.as_ref().map_or(0, |l| l.iter().filter(|(_, on)| *on).count()));
                        if n == 0 { t("details.lists").to_string() } else { format!("{} · {n}", t("details.lists")) }
                    }}
                </button>
                <Show when=move || open.get()>
                    <div class="animate-fade-in absolute left-0 top-12 z-30 w-60 rounded-2xl bg-raised p-2 shadow-2xl ring-1 ring-white/10">
                        <p class="px-2 pb-1.5 pt-1 text-xs text-faint">{t("details.lists_hint")}</p>
                        {move || lists.get().unwrap_or_default().into_iter().map(|(name, on)| {
                            let pick = name.clone();
                            view! {
                                <label class="flex cursor-pointer items-center gap-3 rounded-xl px-2 py-2 text-sm hover:bg-hover">
                                    <input type="checkbox" class="h-4 w-4 accent-[var(--accent-9)]" prop:checked=on disabled=move || saving.get() on:change=move |_| toggle(pick.clone())/>
                                    <span class="truncate">{name}</span>
                                </label>
                            }
                        }).collect_view()}
                    </div>
                </Show>
            </div>
        </Show>
    }
}

// ---- anime ---------------------------------------------------------------------

fn episode_count(d: &MediaDetails, entry: Option<&LibraryEntry>) -> i64 {
    let aired = d.next_airing_episode.map(|n| n - 1);
    let progress = entry.map(|e| e.progress as i64 + 1).unwrap_or(1);
    match d.summary.episodes {
        Some(n) => n.max(1),
        None => aired.unwrap_or(12).max(progress).max(1),
    }
}

#[component]
fn EpisodeList(details: MediaDetails, entry: RwSignal<Option<LibraryEntry>>) -> impl IntoView {
    let media_id = details.summary.id;
    let open_ep = RwSignal::new(None::<i64>);
    let toast = toasts();
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let count = {
        let d = details.clone();
        Memo::new(move |_| episode_count(&d, entry.get().as_ref()))
    };
    let next_ep = move || {
        entry
            .get()
            .map(|e| e.progress as i64 + 1)
            .unwrap_or(1)
            .min(count.get())
    };
    let mal = details.id_mal;
    let fillers = LocalResource::new(move || async move {
        match mal {
            Some(m) => ipc::filler_episodes(m).await.ok(),
            None => None,
        }
    });
    let filler_tag = move |n: i64| {
        fillers.get().flatten().and_then(|f| {
            if f.filler.contains(&(n as f64)) {
                Some(t("details.filler"))
            } else if f.recap.contains(&(n as f64)) {
                Some(t("details.recap"))
            } else {
                None
            }
        })
    };
    let local_version = expect_context::<LocalVersion>().0;
    let settings = expect_context::<AppSettings>().0;
    let local = LocalResource::new(move || {
        local_version.track();
        ipc::local_files_for(media_id)
    });
    let on_disk = move |n: i64| {
        local
            .get()
            .and_then(|r| r.ok())
            .is_some_and(|v| v.iter().any(|f| f.unit == Some(n as f64)))
    };
    let prefer_local = move || settings.with(|s| s.as_ref().is_none_or(|s| s.local.prefer_local));
    let play_disk = {
        let navigate = navigate.clone();
        move |n: i64| {
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match ipc::play_local_episode(media_id, n as f64).await {
                    Ok(s) => {
                        playback.set(Some(s));
                        navigate("/watch", Default::default());
                    }
                    Err(e) => toast.error(e),
                }
            });
        }
    };
    let play_local = {
        let navigate = navigate.clone();
        move |_| {
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match ipc::play_local_file().await {
                    Ok(Some(s)) => {
                        playback.set(Some(s));
                        navigate("/watch", Default::default());
                    }
                    Ok(None) => {}
                    Err(e) => toast.error(e),
                }
            });
        }
    };

    view! {
        <div class="max-w-4xl">
            <div class="mb-4 flex items-center justify-between">
                <h2 class="text-lg font-semibold tracking-tight">{t("details.episodes")}</h2>
                <div class="flex gap-2">
                    <button class=BTN_PRIMARY on:click={
                        let play_disk = play_disk.clone();
                        move |_| {
                            let n = next_ep();
                            if prefer_local() && on_disk(n) { play_disk(n) } else { open_ep.set(Some(n)) }
                        }
                    }>
                        <Icon name="play" class="h-4 w-4"/>
                        {move || format!("{} · {}", if next_ep() > 1 { t("details.continue") } else { t("details.start") }, tf("details.ep_n", &[&next_ep().to_string()]))}
                    </button>
                    <button class=BTN_GHOST on:click=play_local title=t("details.local_file_hint")>
                        <Icon name="file" class="h-4 w-4"/>{t("details.local_file")}
                    </button>
                </div>
            </div>
            <div class="flex flex-col gap-1">
                {move || (1..=count.get()).map(|n| {
                    let play_disk = play_disk.clone();
                    let watched = move || entry.get().is_some_and(|e| e.progress >= n as f64);
                    let resume = move || entry.get().filter(|e| e.progress as i64 + 1 == n).and_then(|e| e.position);
                    view! {
                        <div class="rounded-xl bg-surface/0 transition-colors duration-150 hover:bg-surface">
                            <div class="flex items-center gap-4 px-4 py-3">
                                <button class="flex min-w-0 flex-1 items-center gap-4 text-left" on:click=move |_| open_ep.update(|o| *o = if *o == Some(n) { None } else { Some(n) })>
                                    <span class=move || if watched() { "w-8 text-sm tabular-nums text-faint" } else { "w-8 text-sm tabular-nums text-accent-fg" }>{n}</span>
                                    <span class=move || if watched() { "flex-1 text-sm text-faint" } else { "flex-1 text-sm" }>
                                        {tf("details.episode_n", &[&n.to_string()])}
                                        {move || filler_tag(n).map(|tag| view! { <span class="ml-2 rounded-pill bg-raised px-2 py-0.5 text-[11px] font-medium text-muted">{tag}</span> })}
                                    </span>
                                    {move || resume().map(|p| view! { <span class="rounded-pill bg-accent-bg px-2 py-0.5 text-xs text-accent-fg">{tf("details.resume_at", &[&crate::util::fmt_time(p)])}</span> })}
                                </button>
                                <Show when=move || on_disk(n)>
                                    <button
                                        class="inline-flex items-center gap-1.5 rounded-pill bg-raised px-2.5 py-1 text-xs text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                                        title=t("details.play_local_hint")
                                        on:click={
                                            let play_disk = play_disk.clone();
                                            move |_| play_disk(n)
                                        }
                                    >
                                        <Icon name="folder" class="h-3.5 w-3.5"/>{t("details.local")}
                                    </button>
                                </Show>
                                <button
                                    class=move || if watched() { "grid h-8 w-8 place-items-center rounded-full text-accent-fg" } else { "grid h-8 w-8 place-items-center rounded-full text-faint hover:bg-hover hover:text-text" }
                                    title=t("details.mark_watched")
                                    on:click=move |_| {
                                        let target = if watched() { n as f64 - 1.0 } else { n as f64 };
                                        leptos::task::spawn_local(async move {
                                            match ipc::set_progress(media_id, target).await {
                                                Ok(e) => entry.set(Some(e)),
                                                Err(e) => toast.error(e),
                                            }
                                        });
                                    }
                                >
                                    <Icon name="check" class="h-4 w-4"/>
                                </button>
                            </div>
                            <Show when=move || open_ep.get() == Some(n)>
                                <StreamPicker media_id=media_id episode=n as f64/>
                            </Show>
                        </div>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}

#[component]
fn StreamPicker(media_id: i64, episode: f64) -> impl IntoView {
    let results = LocalResource::new(move || ipc::find_streams(media_id, episode));
    let cached = RwSignal::new(std::collections::HashSet::<String>::new());
    Effect::new(move |_| {
        let Some(Ok(groups)) = results.get() else {
            return;
        };
        if expect_context::<AppSettings>().debrid_name().is_none() {
            return;
        }
        let urls: Vec<String> = groups
            .iter()
            .flat_map(|g| g.candidates.iter().take(12))
            .filter(|c| c.kind == yomimi_core::StreamKind::Magnet)
            .map(|c| c.url.clone())
            .collect();
        if urls.is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(hits) = ipc::debrid_cached(&urls).await {
                cached.try_set(hits.into_iter().collect());
            }
        });
    });
    let starting = RwSignal::new(None::<String>);
    let slow = RwSignal::new(false);
    let choosing = RwSignal::new(None::<String>);
    let failed = RwSignal::new(None::<(String, String)>);
    let toast = toasts();
    let playback = expect_context::<Playback>().0;
    let navigate = use_navigate();
    let settings = expect_context::<AppSettings>();
    let debrid_progress = expect_context::<DebridProgress>().0;

    let play = Callback::new(move |(c, slot): (StreamCandidate, String)| {
        let navigate = navigate.clone();
        debrid_progress.set(None);
        failed.set(None);
        choosing.set(None);
        starting.set(Some(slot.clone()));
        slow.set(false);
        let torrent = c.kind != yomimi_core::StreamKind::Direct;
        if torrent {
            let slot = slot.clone();
            leptos::task::spawn_local(async move {
                gloo_timers::future::TimeoutFuture::new(4_000).await;
                if starting.try_get_untracked().flatten().as_deref() == Some(slot.as_str()) {
                    slow.try_set(true);
                }
            });
        }
        leptos::task::spawn_local(async move {
            match ipc::play_episode(media_id, episode, &c).await {
                Ok(s) => {
                    playback.set(Some(s));
                    navigate("/watch", Default::default());
                }
                Err(e) if torrent => {
                    failed.try_set(Some((slot, e)));
                }
                Err(e) => toast.error(e),
            }
            starting.try_set(None);
            slow.try_set(false);
        });
    });
    let (added, debrid_started, sent_to) = (
        t("details.added_downloads"),
        t("details.debrid_started"),
        t("details.sent_to"),
    );
    let download = move |c: StreamCandidate| {
        leptos::task::spawn_local(async move {
            match ipc::add_torrent(&c, media_id, episode).await {
                Ok(_) => toast.info(added),
                Err(e) => toast.error(e),
            }
        });
    };
    let debrid_sending = RwSignal::new(std::collections::HashSet::<String>::new());
    let debrid_dl = move |c: StreamCandidate| {
        if !debrid_sending
            .try_update(|s| s.insert(c.url.clone()))
            .unwrap_or(false)
        {
            return;
        }
        leptos::task::spawn_local(async move {
            match ipc::debrid_download(media_id, episode, &c).await {
                Ok(name) => toast.info(debrid_started.replace("{0}", &name)),
                Err(e) => toast.error(e),
            }
            debrid_sending.try_update(|s| s.remove(&c.url));
        });
    };
    let send = move |c: StreamCandidate| {
        leptos::task::spawn_local(async move {
            match ipc::send_to_client(Some(media_id), Some(episode), &c).await {
                Ok(name) => toast.info(sent_to.replace("{0}", &name)),
                Err(e) => toast.error(e),
            }
        });
    };
    let extras = move |c: StreamCandidate, slot: String| {
        let note_slot = slot.clone();
        let chooser_slot = slot.clone();
        let c2 = c.clone();
        view! {
            {move || failed.get().filter(|(s, _)| *s == note_slot).map(|(_, e)| {
                let slot = note_slot.clone();
                view! {
                    <div class="mt-1.5 flex flex-wrap items-center gap-3 rounded-lg bg-danger/10 px-3 py-2 text-xs text-danger">
                        <span class="min-w-0 flex-1">{e}</span>
                        <button class=BTN on:click=move |_| { failed.set(None); choosing.set(Some(slot.clone())); }>
                            <Icon name="list" class="h-3.5 w-3.5"/>{t("dl.choose_yourself")}
                        </button>
                    </div>
                }
            })}
            <Show when=move || choosing.get().as_deref() == Some(chooser_slot.as_str())>
                <FileChooser candidate=c2.clone() target=slot.clone() play=play/>
            </Show>
        }
    };

    view! {
        <div class="animate-fade-in px-4 pb-4">
            {move || match results.get() {
                None => view! { <div class="flex items-center gap-3 py-4 text-sm text-muted"><Spinner class="h-4 w-4"/>{t("details.find_streams")}</div> }.into_any(),
                Some(Err(e)) => view! { <p class="py-3 text-sm text-muted">{e}</p> }.into_any(),
                Some(Ok(groups)) => {
                    let any = groups.iter().any(|g| !g.candidates.is_empty());
                    let prefs = settings
                        .0
                        .get_untracked()
                        .map(|s| yomimi_core::ReleasePrefs::new(&s.preferred_resolution, &s.torrent_search))
                        .unwrap_or_default();
                    let best = yomimi_core::best_candidate(&groups, &prefs);
                    view! {
                        <Show when=move || !any><p class="py-3 text-sm text-muted">{t("details.no_streams")}</p></Show>
                        {best.map(|b| {
                            let slot = "best".to_string();
                            view! {
                                <div class="mt-2 rounded-lg bg-raised px-3 py-2">
                                    <div class="flex items-center gap-3">
                                        <button class=BTN_PRIMARY disabled=move || starting.get().is_some() on:click={let b = b.clone(); move |_| play.run((b.clone(), "best".into()))}>
                                            {move || if starting.get().as_deref() == Some("best") {
                                                view! { <Spinner class="h-4 w-4"/> }.into_any()
                                            } else {
                                                view! { <Icon name="play" class="h-3.5 w-3.5"/> }.into_any()
                                            }}
                                            {t("details.play_best")}
                                        </button>
                                        <p class="min-w-0 flex-1 truncate text-xs text-muted" title=b.title.clone()>{b.title.clone()}</p>
                                    </div>
                                    {extras(b.clone(), slot)}
                                </div>
                            }
                        })}
                        {move || starting.get().and(debrid_progress.get()).map(|p| {
                            let pct = format!("{:.0}", p.progress * 100.0);
                            let text = match p.status.as_str() {
                                "ready" => tf("details.debrid_ready", &[&p.service]),
                                "queued" => tf("details.debrid_queued", &[&p.service]),
                                _ => tf("details.debrid_downloading", &[&p.service, &pct]),
                            };
                            let fetching = p.status != "ready" && p.status != "queued";
                            let title = text.clone();
                            view! {
                                <div class="mt-2 rounded-lg bg-raised px-3 py-2 text-xs text-muted">
                                    <div class="flex items-center gap-3">
                                        <Spinner class="h-3.5 w-3.5"/>
                                        <span class="min-w-0 flex-1 truncate" title=title>{text}</span>
                                    </div>
                                    {fetching.then(|| view! {
                                        <div class="mt-2 h-1 overflow-hidden rounded-full bg-surface">
                                            <div class="h-full rounded-full bg-accent transition-[width] duration-500" style=format!("width:{:.1}%", p.progress * 100.0)></div>
                                        </div>
                                    })}
                                </div>
                            }
                        })}
                        {move || (slow.get() && starting.get().is_some() && debrid_progress.get().is_none()).then(|| view! {
                            <div class="mt-2 flex items-center gap-3 rounded-lg bg-raised px-3 py-2 text-xs text-muted">
                                <Spinner class="h-3.5 w-3.5"/>
                                <span class="min-w-0 flex-1">{t("dl.slow_start")}</span>
                            </div>
                        })}
                        {groups.into_iter().map(|g: StreamResults| {
                            view! {
                                <div class="mt-2">
                                    <p class="mb-1 text-[11px] font-semibold uppercase tracking-wider text-faint">{g.source_name.clone()}</p>
                                    {g.error.map(|e| view! { <p class="text-xs text-danger">{e}</p> })}
                                    {g.candidates.into_iter().take(12).map(|c| {
                                        let slot = c.url.clone();
                                        let torrent = c.kind != yomimi_core::StreamKind::Direct;
                                        let magnet = c.kind == yomimi_core::StreamKind::Magnet;
                                        let (c_play, c_debrid, c_send, c_dl, c_extra) = (c.clone(), c.clone(), c.clone(), c.clone(), c.clone());
                                        let (slot_play, slot_spin, slot_choose) = (slot.clone(), slot.clone(), slot.clone());
                                        view! {
                                            <div class="rounded-lg px-2 py-1.5 hover:bg-raised">
                                                <div class="flex items-center gap-3">
                                                    <div class="min-w-0 flex-1">
                                                        <div class="flex min-w-0 items-center gap-2">
                                                            <p class="truncate text-sm" title=c.title.clone()>{c.title.clone()}</p>
                                                            {
                                                                let url = c.url.clone();
                                                                move || cached.with(|s| s.contains(&url)).then(|| {
                                                                    let name = settings.debrid_name().unwrap_or("debrid");
                                                                    view! { <span class="shrink-0 rounded-pill bg-success/15 px-2 py-0.5 text-[11px] font-medium text-success" title=tf("details.cached_hint", &[name])>{t("details.cached")}</span> }
                                                                })
                                                            }
                                                        </div>
                                                        <p class="text-xs text-faint">
                                                            {[c.resolution.clone().map(|r| format!("{r}p").replace("pp", "p")),
                                                              c.size.map(fmt_bytes),
                                                              c.seeders.map(|s| tf("details.seeders", &[&s.to_string()]))]
                                                              .into_iter().flatten().collect::<Vec<_>>().join(" · ")}
                                                        </p>
                                                    </div>
                                                    {torrent.then(|| view! {
                                                        {move || settings.debrid_name().filter(|_| magnet).map(|name| {
                                                            let c = c_debrid.clone();
                                                            let (url_busy, url_spin) = (c.url.clone(), c.url.clone());
                                                            let label = tf("dl.download_with", &[name]);
                                                            view! {
                                                                <button class=BTN_GHOST title=label.clone() aria-label=label disabled=move || debrid_sending.with(|s| s.contains(&url_busy)) on:click=move |_| debrid_dl(c.clone())>
                                                                    {move || if debrid_sending.with(|s| s.contains(&url_spin)) {
                                                                        view! { <Spinner class="h-4 w-4"/> }.into_any()
                                                                    } else {
                                                                        view! { <Icon name="layers" class="h-4 w-4"/> }.into_any()
                                                                    }}
                                                                </button>
                                                            }
                                                        })}
                                                        {move || settings.client_name().map(|name| {
                                                            let c = c_send.clone();
                                                            let label = tf("dl.send_to", &[name]);
                                                            view! {
                                                                <button class=BTN_GHOST title=label.clone() aria-label=label on:click=move |_| send(c.clone())>
                                                                    <Icon name="upload" class="h-4 w-4"/>
                                                                </button>
                                                            }
                                                        })}
                                                        <button class=BTN_GHOST title=t("details.download") aria-label=t("details.download") on:click={let c = c_dl.clone(); move |_| download(c.clone())}>
                                                            <Icon name="download" class="h-4 w-4"/>
                                                        </button>
                                                        <button
                                                            class=BTN_GHOST
                                                            title=t("dl.choose_file_title")
                                                            aria-label=t("dl.choose_file_title")
                                                            aria-expanded={let s = slot_choose.clone(); move || (choosing.get().as_deref() == Some(s.as_str())).to_string()}
                                                            on:click={let s = slot_choose.clone(); move |_| {
                                                                failed.set(None);
                                                                choosing.update(|o| *o = if o.as_deref() == Some(s.as_str()) { None } else { Some(s.clone()) });
                                                            }}
                                                        >
                                                            <Icon name="list" class="h-4 w-4"/>
                                                        </button>
                                                    })}
                                                    <button class=BTN disabled=move || starting.get().is_some() on:click=move |_| play.run((c_play.clone(), slot_play.clone()))>
                                                        {move || if starting.get().as_deref() == Some(slot_spin.as_str()) {
                                                            view! { <Spinner class="h-4 w-4"/> }.into_any()
                                                        } else {
                                                            view! { <Icon name="play" class="h-3.5 w-3.5"/> }.into_any()
                                                        }}
                                                        {t("details.play")}
                                                    </button>
                                                </div>
                                                {extras(c_extra, slot)}
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }
                        }).collect_view()}
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn FileChooser(
    candidate: StreamCandidate,
    target: String,
    play: Callback<(StreamCandidate, String)>,
) -> impl IntoView {
    let query = candidate.clone();
    let files = LocalResource::new(move || {
        let c = query.clone();
        async move { ipc::candidate_files(&c).await }
    });
    view! {
        <div class="mt-1.5 rounded-lg border border-border bg-surface p-2">
            <p class="px-2 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-faint">{t("dl.choose_file")}</p>
            {move || match files.get() {
                None => view! { <div class="flex items-center gap-3 px-2 py-2 text-xs text-muted"><Spinner class="h-3.5 w-3.5"/>{t("dl.loading_files")}</div> }.into_any(),
                Some(Err(e)) => view! { <p class="px-2 py-2 text-xs text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) => view! {
                    <div class="flex max-h-72 flex-col gap-0.5 overflow-y-auto">
                        {list.into_iter().map(|f| {
                            let mut chosen = candidate.clone();
                            chosen.file_hint = Some(f.name.clone());
                            let (folder, base) = match f.name.rsplit_once(['/', '\\']) {
                                Some((d, b)) => (Some(d.to_string()), b.to_string()),
                                None => (None, f.name.clone()),
                            };
                            let slot = target.clone();
                            view! {
                                <button
                                    class="flex items-center gap-3 rounded-md px-2 py-1.5 text-left text-sm hover:bg-hover"
                                    on:click=move |_| play.run((chosen.clone(), slot.clone()))
                                >
                                    <Icon name="play" class="h-3.5 w-3.5 shrink-0 text-muted"/>
                                    <span class="min-w-0 flex-1 truncate" title=f.name.clone()>
                                        {base}
                                        {folder.map(|d| view! { <span class="ml-2 text-xs text-faint">{d}</span> })}
                                    </span>
                                    <span class="shrink-0 text-xs tabular-nums text-faint">{fmt_bytes(f.size)}</span>
                                </button>
                            }
                        }).collect_view()}
                    </div>
                }.into_any(),
            }}
        </div>
    }
}

// ---- manga ---------------------------------------------------------------------

#[component]
fn ChapterList(details: MediaDetails, entry: RwSignal<Option<LibraryEntry>>) -> impl IntoView {
    let media_id = details.summary.id;
    let title = details.summary.title.display();
    let search_title = details
        .summary
        .title
        .romaji
        .clone()
        .unwrap_or_else(|| title.clone());
    let toast = toasts();
    let media_base = expect_context::<MediaBase>();
    let reader = expect_context::<ReaderCtx>().0;
    let navigate = use_navigate();

    // Sources of the right sort come first, so a novel doesn't start on a manga site.
    let is_novel = details.summary.format.as_deref() == Some("NOVEL");
    let sources = LocalResource::new(move || async move {
        ipc::list_extensions().await.map(|v| {
            let mut v: Vec<_> = v
                .into_iter()
                .filter(|e| e.kind == MediaKind::Manga && e.enabled && e.error.is_none())
                .collect();
            v.sort_by_key(|e| e.novel != is_novel);
            v
        })
    });
    let links = LocalResource::new(move || ipc::source_links(media_id));
    let source = RwSignal::new(None::<String>);
    let link = RwSignal::new(None::<SourceLink>);
    let picked_links = StoredValue::new(std::collections::HashMap::<String, SourceLink>::new());
    let rematch = RwSignal::new(false);
    let newest_first = RwSignal::new(true);
    let downloaded = LocalResource::new(move || ipc::downloaded_chapters(media_id));
    let local_version = expect_context::<LocalVersion>().0;
    let settings = expect_context::<AppSettings>().0;
    let local = LocalResource::new(move || {
        local_version.track();
        ipc::local_chapters(media_id)
    });
    let has_local = move || {
        local
            .get()
            .and_then(|r| r.ok())
            .is_some_and(|v| !v.is_empty())
    };
    let is_local = move || link.get().is_some_and(|l| l.source_id == "local");
    let is_text = move |id: &str| {
        sources.with(|s| matches!(s, Some(Ok(v)) if v.iter().any(|e| e.id == id && e.novel)))
    };
    // Why the source couldn't be asked, when the list is only what's downloaded.
    let problem = RwSignal::new(None::<String>);
    let can_download =
        move || link.get().is_some_and(|l| l.source_id != "local") && problem.with(|p| p.is_none());

    Effect::new(move |_| {
        if source.get().is_some() || local.get().is_none() {
            return;
        }
        let prefer_local = settings.with(|s| s.as_ref().is_none_or(|s| s.local.prefer_local));
        if has_local() && prefer_local {
            source.set(Some("local".into()));
            return;
        }
        let (Some(Ok(srcs)), Some(Ok(ls))) = (sources.get(), links.get()) else {
            if has_local() {
                source.set(Some("local".into()));
            }
            return;
        };
        let pick = ls
            .iter()
            .find(|l| srcs.iter().any(|s| s.id == l.source_id))
            .map(|l| l.source_id.clone())
            .or(srcs.first().map(|s| s.id.clone()))
            .or(has_local().then(|| "local".to_string()));
        if pick.is_some() {
            source.set(pick);
        }
    });
    Effect::new(move |_| {
        let Some(src) = source.get() else { return };
        if src == "local" {
            let l = Some(SourceLink {
                media_id,
                source_id: "local".into(),
                entry_id: "local".into(),
                entry_title: "Local files".into(),
            });
            if link.get_untracked() != l {
                link.set(l);
            }
            if rematch.get_untracked() {
                rematch.set(false);
            }
            return;
        }
        let saved = links
            .get()
            .and_then(|r| r.ok())
            .and_then(|ls| ls.into_iter().find(|l| l.source_id == src));
        let l = picked_links.with_value(|m| m.get(&src).cloned()).or(saved);
        if link.get_untracked() != l {
            link.set(l);
        }
        if rematch.get_untracked() {
            rematch.set(false);
        }
    });

    let matches = LocalResource::new(move || {
        let src = source.get();
        let need = link.get().is_none() || rematch.get();
        let q = search_title.clone();
        async move {
            match (src, need) {
                (Some(s), true) => {
                    let found = ipc::source_search(&s, &q).await.map(Some);
                    (Some(s), found)
                }
                (s, _) => (s, Ok(None)),
            }
        }
    });
    // Until a new source answers, the resources still have the last one's results.
    let found_matches = move || {
        matches
            .get()
            .filter(|(s, _)| *s == source.get())
            .map(|(_, found)| found)
    };
    let chapters = LocalResource::new(move || {
        let l = link.get();
        problem.set(None);
        local_version.track();
        async move {
            let from = l.clone();
            let list = match l {
                Some(l) if l.source_id == "local" => ipc::local_chapters(media_id).await.map(Some),
                Some(l) => ipc::source_chapters(Some(media_id), &l.source_id, &l.entry_id)
                    .await
                    .map(|list| {
                        // Another source may have been picked in the meantime.
                        if link.try_get_untracked().flatten().as_ref() == Some(&l) {
                            problem.set(list.problem);
                        }
                        Some(list.chapters)
                    }),
                None => Ok(None),
            };
            (from, list)
        }
    });
    let chapter_list = move || {
        chapters
            .get()
            .filter(|(from, _)| *from == link.get())
            .map(|(_, list)| list)
    };

    let match_failed = t("details.match_failed");
    let pick_match = move |e: SourceEntry| {
        let Some(src) = source.get_untracked() else {
            return;
        };
        let l = SourceLink {
            media_id,
            source_id: src,
            entry_id: e.id,
            entry_title: e.title,
        };
        leptos::task::spawn_local(async move {
            match ipc::link_source(&l).await {
                Ok(()) => {
                    picked_links.update_value(|m| {
                        m.insert(l.source_id.clone(), l.clone());
                    });
                    link.set(Some(l));
                    rematch.set(false);
                }
                Err(e) => toast.error(match_failed.replace("{0}", &e)),
            }
        });
    };

    let open_chapter = {
        let title = title.clone();
        move |index: usize, all: Vec<Chapter>| {
            let Some(l) = link.get_untracked() else {
                return;
            };
            let start_page = entry
                .get_untracked()
                .filter(|e| {
                    e.position_unit.is_some() && e.position_unit == all.get(index).map(|c| c.number)
                })
                .and_then(|e| e.position);
            reader.set(Some(ReaderState {
                media_id: Some(media_id),
                title: title.clone(),
                novel: untrack(|| is_text(&l.source_id)),
                source_id: l.source_id,
                chapters: all,
                index,
                start_page,
                autoscroll: false,
            }));
            navigate("/read", Default::default());
        }
    };

    let selecting = RwSignal::new(false);
    let selected = RwSignal::new(std::collections::BTreeSet::<usize>::new());
    Effect::new(move |_| {
        link.track();
        selected.set(Default::default());
        selecting.set(false);
    });
    let is_downloaded = move |done: &[DownloadedChapter], c: &Chapter| {
        link.with_untracked(|l| {
            l.as_ref()
                .is_some_and(|l| done.iter().any(|d| d.is(c.number, &l.source_id, &c.id)))
        })
    };
    let all_chapters = move || {
        chapter_list()
            .and_then(|r| r.ok())
            .flatten()
            .unwrap_or_default()
    };
    let resume_index = move |all: &[Chapter]| {
        let progress = entry.get().map(|e| e.progress).unwrap_or(0.0);
        all.iter()
            .enumerate()
            .filter(|(_, c)| c.number > progress)
            .min_by(|a, b| a.1.number.total_cmp(&b.1.number))
            .map(|(i, _)| (i, progress > 0.0))
            .or_else(|| {
                all.iter()
                    .enumerate()
                    .min_by(|a, b| a.1.number.total_cmp(&b.1.number))
                    .map(|(i, _)| (i, false))
            })
    };
    let resume_request = expect_context::<ResumeRequest>().0;
    {
        let open_chapter = open_chapter.clone();
        Effect::new(move |_| {
            if resume_request.get() != Some(media_id) {
                return;
            }
            let all = all_chapters();
            if all.is_empty() {
                return;
            }
            resume_request.set(None);
            if let Some((i, _)) = resume_index(&all) {
                open_chapter(i, all);
            }
        });
    }
    let apply_progress = move |value: f64| {
        leptos::task::spawn_local(async move {
            match ipc::set_progress(media_id, value).await {
                Ok(e) => {
                    entry.set(Some(e));
                    selected.set(Default::default());
                    selecting.set(false);
                }
                Err(e) => toast.error(e),
            }
        });
    };
    let mark_read = move |_| {
        let all = all_chapters();
        let top = selected.with_untracked(|s| {
            s.iter()
                .filter_map(|&i| all.get(i))
                .map(|c| c.number)
                .fold(f64::NEG_INFINITY, f64::max)
        });
        if top.is_finite() {
            apply_progress(top.max(entry.get_untracked().map(|e| e.progress).unwrap_or(0.0)));
        }
    };
    let mark_unread = move |_| {
        let all = all_chapters();
        let low = selected.with_untracked(|s| {
            s.iter()
                .filter_map(|&i| all.get(i))
                .map(|c| c.number)
                .fold(f64::INFINITY, f64::min)
        });
        if !low.is_finite() {
            return;
        }
        let current = entry.get_untracked().map(|e| e.progress).unwrap_or(0.0);
        if current < low {
            toast.info(t("details.already_unread"));
            return;
        }
        // With only the downloaded chapters listed, the ones before can be missing.
        let least = if problem.with_untracked(|p| p.is_some()) {
            (low.ceil() - 1.0).max(0.0)
        } else {
            0.0
        };
        let before = all
            .iter()
            .map(|c| c.number)
            .filter(|n| *n < low)
            .fold(least, f64::max);
        apply_progress(before);
    };
    let select_where = move |unread_only: bool| {
        let all = all_chapters();
        let progress = entry.get_untracked().map(|e| e.progress).unwrap_or(0.0);
        selected.set(
            (0..all.len())
                .filter(|&i| !unread_only || all[i].number > progress)
                .collect(),
        );
    };
    let esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && selecting.get_untracked() {
            selecting.set(false);
            selected.set(Default::default());
        }
    });
    on_cleanup(move || esc.remove());

    let queued = t("details.queued");
    let download = move |list: Vec<Chapter>| {
        let Some(l) = link.get_untracked() else {
            return;
        };
        if list.is_empty() {
            toast.info(t("details.nothing_to_download"));
            return;
        }
        leptos::task::spawn_local(async move {
            match ipc::download_chapters(media_id, &l.source_id, &list).await {
                Ok(n) => toast.info(queued.replace("{0}", &n.to_string())),
                Err(e) => toast.error(e),
            }
        });
    };

    let open_resume = open_chapter.clone();
    let download_selected = move |_| {
        let all = all_chapters();
        let done = downloaded
            .get_untracked()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let list: Vec<Chapter> = selected.with_untracked(|s| {
            s.iter()
                .filter_map(|&i| all.get(i).cloned())
                .filter(|c| !is_downloaded(&done, c))
                .collect()
        });
        download(list);
        selecting.set(false);
        selected.set(Default::default());
    };

    view! {
        <div class="max-w-4xl">
            {move || {
                let all = all_chapters();
                let open_resume = open_resume.clone();
                resume_index(&all).map(|(i, started)| {
                    let c = all[i].clone();
                    let ch = tf("details.ch_n", &[&fmt_num(c.number)]);
                    let label = format!("{} · {ch}", if started { t("details.continue") } else { t("details.start_reading") });
                    view! {
                        <button class=format!("{BTN_PRIMARY} mb-5") on:click=move |_| open_resume(i, all.clone())>
                            <Icon name="book" class="h-4 w-4"/>{label}
                        </button>
                    }
                })
            }}
            <Show when=move || selecting.get()>
                <div class="sticky top-0 z-10 mb-3 flex flex-wrap items-center gap-2 rounded-card bg-raised/95 px-3 py-2 shadow-lg backdrop-blur">
                    <span class="mr-2 text-sm font-medium tabular-nums">{move || tf("details.selected", &[&selected.with(|s| s.len()).to_string()])}</span>
                    <button class=BTN_GHOST on:click=move |_| select_where(false)>{t("library.all")}</button>
                    <button class=BTN_GHOST on:click=move |_| select_where(true)>{t("details.unread")}</button>
                    <span class="flex-1"></span>
                    <button class=BTN_GHOST disabled=move || selected.with(|s| s.is_empty()) on:click=mark_read><Icon name="check" class="h-4 w-4"/>{t("details.mark_read")}</button>
                    <button class=BTN_GHOST disabled=move || selected.with(|s| s.is_empty()) on:click=mark_unread><Icon name="refresh" class="h-4 w-4"/>{t("details.mark_unread")}</button>
                    <Show when=can_download>
                        <button class=BTN_GHOST disabled=move || selected.with(|s| s.is_empty()) on:click=download_selected><Icon name="download" class="h-4 w-4"/>{t("details.download")}</button>
                    </Show>
                    <button class=BTN on:click=move |_| { selecting.set(false); selected.set(Default::default()); }>{t("details.done")}</button>
                </div>
            </Show>
            <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
                <h2 class="text-lg font-semibold tracking-tight">{t("details.chapters")}</h2>
                <div class="flex flex-wrap items-center gap-2">
                    <Show when=move || !all_chapters().is_empty() && !selecting.get()>
                        <button class=BTN_GHOST title=t("details.select_hint") on:click=move |_| selecting.set(true)>
                            <Icon name="check" class="h-4 w-4"/>{t("details.select")}
                        </button>
                    </Show>
                    {move || {
                        let mut srcs: Vec<(String, String)> = sources.get().and_then(|r| r.ok()).unwrap_or_default().into_iter().map(|s| (s.id, s.name)).collect();
                        if has_local() {
                            srcs.insert(0, ("local".into(), t("nav.local").into()));
                        }
                        (!srcs.is_empty()).then_some(srcs)
                    }.map(|srcs| view! {
                        <select class=SELECT on:change=move |e| source.set(Some(event_target_value(&e)))>
                            {srcs.into_iter().map(|(sid, name)| {
                                let id = sid.clone();
                                view! { <option value=sid selected=move || source.get().as_deref() == Some(id.as_str())>{name}</option> }
                            }).collect_view()}
                        </select>
                    })}
                    <Show when=move || link.get().is_some()>
                        <Show when=move || !is_local()>
                            <button class=BTN_GHOST on:click=move |_| rematch.set(true)>{t("details.change_match")}</button>
                        </Show>
                        <button class=BTN_GHOST on:click=move |_| newest_first.update(|v| *v = !*v)>
                            <Icon name="refresh" class="h-4 w-4"/>{move || if newest_first.get() { t("details.newest_first") } else { t("details.oldest_first") }}
                        </button>
                    </Show>
                    <Show when=can_download>
                        <button class=BTN_GHOST on:click=move |_| {
                            let progress = entry.get_untracked().map(|e| e.progress).unwrap_or(0.0);
                            let done = downloaded.get_untracked().and_then(|r| r.ok()).unwrap_or_default();
                            let list: Vec<Chapter> = all_chapters()
                                .into_iter().filter(|c| c.number > progress && !is_downloaded(&done, c)).collect();
                            download(list);
                        }>
                            <Icon name="download" class="h-4 w-4"/>{t("details.download_unread")}
                        </button>
                    </Show>
                </div>
            </div>

            {move || match sources.get() {
                None => view! { <Loading/> }.into_any(),
                Some(Ok(s)) if s.is_empty() && !has_local() => view! { <p class="rounded-card bg-surface p-6 text-sm text-muted">{t("details.no_sources")}</p> }.into_any(),
                Some(Err(e)) => view! { <ErrorBox message=tf("details.sources_failed", &[&e]) retry=Callback::new(move |_| sources.refetch())/> }.into_any(),
                Some(Ok(_)) => ().into_any(),
            }}

            {move || match found_matches() {
                Some(Ok(Some(found))) => view! {
                    <div class="mb-6 rounded-card bg-surface p-4">
                        <p class="mb-3 text-sm text-muted">{t("details.pick_match")}</p>
                        {found.is_empty().then(|| view! { <p class="text-sm text-faint">{t("details.no_results")}</p> })}
                        <div class="grid grid-cols-[repeat(auto-fill,minmax(120px,1fr))] gap-4">
                            {found.into_iter().take(18).map(|e| {
                                let e2 = e.clone();
                                view! {
                                    <button class="group flex flex-col gap-2 text-left" on:click=move |_| pick_match(e2.clone())>
                                        <div class="aspect-[2/3] overflow-hidden rounded-xl bg-raised transition duration-150 group-hover:scale-[1.03]">
                                            {e.cover.clone().map(|c| view! { <img src=move || cover_src(&media_base.0.get(), &c) class="h-full w-full object-cover" loading="lazy" referrerpolicy="no-referrer"/> })}
                                        </div>
                                        <span class="line-clamp-2 text-xs text-muted group-hover:text-text">{e.title.clone()}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                }.into_any(),
                Some(Err(e)) => view! { <p class="mb-4 text-sm text-danger">{e}</p> }.into_any(),
                None if link.get().is_none() && source.get().is_some() => view! { <Loading/> }.into_any(),
                _ => ().into_any(),
            }}

            {move || link.get().filter(|l| l.source_id != "local").map(|l| {
                let credit = if l.source_id == "builtin:mangadex" { format!(" · {}", t("details.mangadex_credit")) } else { String::new() };
                view! { <p class="mb-3 text-xs text-faint">{format!("{}{credit}", tf("details.matched", &[&l.entry_title]))}</p> }
            })}

            {move || problem.get().map(|p| view! {
                <div class="mb-4 flex flex-wrap items-center gap-3 rounded-card bg-surface p-4 text-sm" data-downloaded-only>
                    <div class="min-w-0 flex-1">
                        <p class="font-medium">{t("details.downloaded_only")}</p>
                        <p class="mt-0.5 text-xs text-muted">{p}</p>
                    </div>
                    <button class=BTN on:click=move |_| chapters.refetch()><Icon name="refresh" class="h-4 w-4"/>{t("action.retry")}</button>
                </div>
            })}
            {move || match chapter_list() {
                Some(Ok(Some(all))) => {
                    let done = downloaded.get().and_then(|r| r.ok()).unwrap_or_default();
                    let mut order: Vec<usize> = (0..all.len()).collect();
                    if newest_first.get() {
                        order.reverse();
                    }
                    let open_chapter = open_chapter.clone();
                    view! {
                        <div class="flex flex-col gap-0.5">
                            {order.into_iter().map(|i| {
                                let c = all[i].clone();
                                let all2 = all.clone();
                                let open_chapter = open_chapter.clone();
                                let read = move || entry.get().is_some_and(|e| e.progress >= c.number);
                                let is_dl = is_downloaded(&done, &c);
                                let c_dl = c.clone();
                                let is_selected = move || selected.with(|s| s.contains(&i));
                                view! {
                                    <div class=move || if selecting.get() && is_selected() { "flex items-center gap-3 rounded-xl bg-accent-bg px-4 py-2.5 transition-colors duration-150" } else { "flex items-center gap-3 rounded-xl px-4 py-2.5 transition-colors duration-150 hover:bg-surface" }>
                                        <Show when=move || selecting.get()>
                                            <input type="checkbox" class="h-4 w-4 shrink-0 accent-[var(--accent-9)]" prop:checked=is_selected
                                                on:change=move |_| selected.update(|s| if !s.remove(&i) { s.insert(i); })/>
                                        </Show>
                                        <button class="flex min-w-0 flex-1 items-center gap-4 text-left"
                                            on:click=move |e| {
                                                if selecting.get_untracked() {
                                                    selected.update(|s| if !s.remove(&i) { s.insert(i); });
                                                } else if e.shift_key() {
                                                    selecting.set(true);
                                                    selected.update(|s| { s.insert(i); });
                                                } else {
                                                    open_chapter(i, all2.clone());
                                                }
                                            }
                                            on:contextmenu=move |e| {
                                                e.prevent_default();
                                                selecting.set(true);
                                                selected.update(|s| { s.insert(i); });
                                            }>
                                            <span class=move || if read() { "w-14 shrink-0 text-sm tabular-nums text-faint" } else { "w-14 shrink-0 text-sm tabular-nums text-accent-fg" }>{fmt_num(c.number)}</span>
                                            <span class=move || if read() { "min-w-0 flex-1 truncate text-sm text-faint" } else { "min-w-0 flex-1 truncate text-sm" }>
                                                {c.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| tf("details.chapter_n", &[&fmt_num(c.number)]))}
                                            </span>
                                            <span class="hidden truncate text-xs text-faint md:block md:max-w-48">{c.group.clone().unwrap_or_default()}</span>
                                            <span class="w-24 shrink-0 text-right text-xs text-faint">{c.date.clone().unwrap_or_default()}</span>
                                        </button>
                                        {if is_local() {
                                            view! { <span class="grid h-8 w-8 place-items-center text-faint" title=t("details.on_disk")><Icon name="folder" class="h-4 w-4"/></span> }.into_any()
                                        } else if is_dl {
                                            view! { <span class="grid h-8 w-8 place-items-center text-success" title=t("dl.downloaded")><Icon name="check" class="h-4 w-4"/></span> }.into_any()
                                        } else if !can_download() {
                                            ().into_any()
                                        } else {
                                            view! {
                                                <button class="grid h-8 w-8 place-items-center rounded-full text-faint hover:bg-hover hover:text-text" title=t("details.download") on:click=move |_| download(vec![c_dl.clone()])>
                                                    <Icon name="download" class="h-4 w-4"/>
                                                </button>
                                            }.into_any()
                                        }}
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
                Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| chapters.refetch())/> }.into_any(),
                None if link.get().is_some() => view! { <Loading/> }.into_any(),
                _ => ().into_any(),
            }}
        </div>
    }
}
