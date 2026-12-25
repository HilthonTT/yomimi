//! New chapters of the manga being read and of bookmarks, shown as a view of Schedule.

use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use yomimi_core::ChapterUpdate;

use crate::app::{LibraryVersion, MediaBase, ReaderCtx, ReaderState};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, ErrorBox, Loading, SELECT, Spinner, Toggle};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::pages::schedule::{clock, day_label};
use crate::pages::settings::{setting, update_settings};
use crate::util::{ago, cover_of, cover_src, fmt_num};

/// Chapters of one title found together, oldest first.
#[derive(Clone, Debug, PartialEq)]
struct Batch {
    chapters: Vec<ChapterUpdate>,
}

impl Batch {
    fn read(&self) -> bool {
        self.chapters.iter().all(|c| c.read)
    }

    /// Where to start reading: the first unread chapter, or the first of all.
    fn start(&self) -> f64 {
        self.chapters
            .iter()
            .find(|c| !c.read)
            .unwrap_or(&self.chapters[0])
            .number
    }
}

/// The feed comes latest first, with each title's chapters next to each other.
fn batches(updates: Vec<ChapterUpdate>) -> Vec<Batch> {
    let mut out: Vec<Batch> = vec![];
    for u in updates {
        match out.last_mut() {
            Some(b)
                if (
                    &b.chapters[0].source_id,
                    &b.chapters[0].entry.id,
                    b.chapters[0].found_at,
                ) == (&u.source_id, &u.entry.id, u.found_at) =>
            {
                b.chapters.push(u);
            }
            _ => out.push(Batch { chapters: vec![u] }),
        }
    }
    for b in &mut out {
        b.chapters.sort_by(|a, b| a.number.total_cmp(&b.number));
    }
    out
}

#[component]
pub fn NewChapters() -> impl IntoView {
    let toast = toasts();
    let library = expect_context::<LibraryVersion>().0;
    let changed = RwSignal::new(0u32);
    ipc::on_event_scoped("chapters-changed", move |_| changed.update(|v| *v += 1));
    let feed = LocalResource::new(move || {
        library.track();
        changed.track();
        ipc::chapter_feed()
    });
    let checking = RwSignal::new(false);
    let check = move |_| {
        checking.set(true);
        leptos::task::spawn_local(async move {
            match ipc::check_chapters().await {
                Ok(r) => {
                    if r.failed > 0 {
                        toast.error(tf("chapters.failed", &[&r.failed.to_string()]));
                    }
                    if r.updated > 0 {
                        toast.info(tf("chapters.found", &[&r.updated.to_string()]));
                    } else if r.failed == 0 {
                        toast.info(t("chapters.none_new"));
                    }
                }
                Err(e) => toast.error(e),
            }
            checking.try_set(false);
        });
    };
    let every = setting(|s| s.chapter_check_hours);
    let notify = setting(|s| s.notifications.new_chapters);

    view! {
        <section class="mb-8 max-w-4xl rounded-2xl bg-surface p-5 ring-1 ring-border">
            <div class="flex flex-wrap items-start justify-between gap-4">
                <div class="max-w-xl">
                    <h2 class="text-[15px] font-semibold">{t("chapters.title")}</h2>
                    <p class="mt-1 text-xs text-muted">{t("chapters.hint")}</p>
                    <p class="mt-1 text-xs text-faint">{move || feed.get().and_then(|r| r.ok()).and_then(|f| f.checked_at).map(|at| tf("chapters.checked", &[&ago(at)]))}</p>
                </div>
                <button class=BTN disabled=move || checking.get() on:click=check>
                    <Show when=move || checking.get() fallback=|| view! { <Icon name="refresh" class="h-4 w-4"/> }><Spinner class="h-4 w-4"/></Show>
                    {t("schedule.check_now")}
                </button>
            </div>
            <div class="mt-4 flex flex-wrap items-center gap-x-8 gap-y-3 border-t border-border pt-4 text-sm">
                <label class="flex items-center gap-3">
                    {t("chapters.every")}
                    <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(12); update_settings(move |s| s.chapter_check_hours = v) }>
                        {[0u32, 3, 6, 12, 24].into_iter().map(|n| view! {
                            <option value=n.to_string() selected=move || every.get() == n>
                                {if n == 0 { t("chapters.never").to_string() } else { tf("chapters.hours", &[&n.to_string()]) }}
                            </option>
                        }).collect_view()}
                    </select>
                </label>
                <label class="flex items-center gap-3">
                    <Toggle value=notify on_change=Callback::new(move |v| update_settings(move |s| s.notifications.new_chapters = v))/>
                    {t("chapters.notify")}
                </label>
            </div>
        </section>
        <div class="max-w-4xl">
            {move || match feed.get() {
                None => view! { <Loading/> }.into_any(),
                Some(Err(e)) => view! { <ErrorBox message=e retry=Callback::new(move |_| feed.refetch())/> }.into_any(),
                Some(Ok(f)) if f.updates.is_empty() => view! { <p class="rounded-card bg-surface p-6 text-sm text-muted">{t("chapters.empty")}</p> }.into_any(),
                Some(Ok(f)) => {
                    let mut days: Vec<(String, Vec<Batch>)> = vec![];
                    for b in batches(f.updates) {
                        let label = day_label(b.chapters[0].found_at);
                        match days.last_mut() {
                            Some((l, v)) if *l == label => v.push(b),
                            _ => days.push((label, vec![b])),
                        }
                    }
                    days.into_iter().map(|(label, list)| view! {
                        <section class="mb-8">
                            <h3 class="mb-2 text-xs font-semibold uppercase tracking-wider text-faint">{label}</h3>
                            <div class="flex flex-col gap-1">{list.into_iter().map(|b| view! { <BatchRow batch=b/> }).collect_view()}</div>
                        </section>
                    }).collect_view().into_any()
                }
            }}
        </div>
    }
}

#[component]
fn BatchRow(batch: Batch) -> impl IntoView {
    let toast = toasts();
    let reader = expect_context::<ReaderCtx>().0;
    let media_base = expect_context::<MediaBase>().0;
    let navigate = use_navigate();
    let opening = RwSignal::new(false);
    let start = batch.start();
    let read = batch.read();
    let ChapterUpdate {
        source_id,
        source_name,
        entry,
        media,
        found_at,
        ..
    } = batch.chapters[0].clone();
    let title = media
        .as_ref()
        .map_or_else(|| entry.title.clone(), |m| m.title.display());
    let media_id = media.as_ref().map(|m| m.id);
    let numbers = match batch.chapters.as_slice() {
        [c] => {
            let n = tf("details.ch_n", &[&fmt_num(c.number)]);
            c.chapter_title
                .as_ref()
                .filter(|t| !t.is_empty())
                .map_or(n.clone(), |t| format!("{n} · {t}"))
        }
        [first, .., last] => format!(
            "{} · {}",
            tf(
                "details.ch_n",
                &[&format!(
                    "{}–{}",
                    fmt_num(first.number),
                    fmt_num(last.number)
                )]
            ),
            tf("chapters.count", &[&batch.chapters.len().to_string()])
        ),
        [] => String::new(),
    };
    let cover = match &media {
        Some(m) => {
            let cover = cover_of(m);
            Signal::derive(cover)
        }
        None => {
            let cover = entry.cover.clone().unwrap_or_default();
            Signal::derive(move || cover_src(&media_base.get(), &cover))
        }
    };
    let image = move || {
        Some(cover.get()).filter(|c| !c.is_empty()).map(|c| view! { <img src=c alt="" class="h-full w-full object-cover" loading="lazy" referrerpolicy="no-referrer"/> })
    };
    let open = {
        let title = title.clone();
        move |_| {
            opening.set(true);
            let (navigate, title, source_id, entry_id) = (
                navigate.clone(),
                title.clone(),
                source_id.clone(),
                entry.id.clone(),
            );
            leptos::task::spawn_local(async move {
                // Opening a bookmark this way also marks its chapters as seen.
                let chapters = match media_id {
                    Some(m) => ipc::source_chapters(Some(m), &source_id, &entry_id)
                        .await
                        .map(|l| (l.chapters, l.problem)),
                    None => ipc::download_preview(&source_id, &entry_id)
                        .await
                        .map(|p| (p.chapters, None)),
                };
                let novel = ipc::list_extensions()
                    .await
                    .is_ok_and(|v| v.iter().any(|e| e.id == source_id && e.novel));
                // The person may have gone elsewhere while it loaded.
                if opening.try_set(false).is_some() {
                    return;
                }
                match chapters {
                    Ok((chapters, problem)) => {
                        match chapters.iter().position(|c| c.number == start) {
                            Some(index) => {
                                reader.set(Some(ReaderState {
                                    media_id,
                                    title,
                                    source_id,
                                    chapters,
                                    index,
                                    start_page: None,
                                    autoscroll: false,
                                    novel,
                                }));
                                navigate("/read", Default::default());
                            }
                            None => {
                                toast.error(problem.unwrap_or_else(|| t("chapters.gone").into()))
                            }
                        }
                    }
                    Err(e) => toast.error(e),
                }
            });
        }
    };
    let body = view! {
        <p class="truncate text-sm font-medium">{title}</p>
        <p class="truncate text-xs text-muted">{numbers}</p>
        <p class="truncate text-xs text-faint">{format!("{source_name} · {}", clock(found_at))}</p>
    };
    view! {
        <div class=if read { "flex items-center gap-4 rounded-xl px-3 py-2.5 opacity-50 transition-colors duration-150 hover:bg-surface" } else { "flex items-center gap-4 rounded-xl px-3 py-2.5 transition-colors duration-150 hover:bg-surface" }>
            <div class="h-16 w-11 shrink-0 overflow-hidden rounded-lg bg-raised">{image}</div>
            {match media_id {
                Some(id) => view! { <A href=format!("/media/{id}") attr:class="min-w-0 flex-1">{body}</A> }.into_any(),
                None => view! { <div class="min-w-0 flex-1">{body}</div> }.into_any(),
            }}
            <button class=BTN disabled=move || opening.get() on:click=open>
                <Show when=move || opening.get() fallback=|| view! { <Icon name="book" class="h-4 w-4"/> }><Spinner class="h-4 w-4"/></Show>
                {t("action.read")}
            </button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::SourceEntry;

    fn update(id: &str, number: f64, found_at: i64, read: bool) -> ChapterUpdate {
        ChapterUpdate {
            source_id: "ext".into(),
            source_name: String::new(),
            entry: SourceEntry {
                id: id.into(),
                title: String::new(),
                cover: None,
            },
            media: None,
            number,
            chapter_title: None,
            found_at,
            read,
        }
    }

    #[test]
    fn groups_chapters_found_together() {
        let b = batches(vec![
            update("a", 12.0, 9, false),
            update("a", 11.0, 9, false),
            update("a", 10.0, 9, true),
            update("b", 1.0, 9, true),
            update("a", 9.0, 5, true),
        ]);
        assert_eq!(
            b.iter().map(|b| b.chapters.len()).collect::<Vec<_>>(),
            [3, 1, 1]
        );
        assert_eq!((b[0].start(), b[0].read()), (11.0, false));
        assert_eq!((b[1].start(), b[1].read()), (1.0, true));
    }
}
