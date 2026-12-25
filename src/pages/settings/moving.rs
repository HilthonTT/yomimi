use std::cell::RefCell;
use std::rc::Rc;

use yomimi_core::{SourceEntry, SourceMove, SourceTitle};

use super::*;
use crate::util::fmt_num;

/// How many titles are looked up at once. Low, because they all ask the same site.
const AT_ONCE: usize = 2;

/// One title and what was found for it. Reference-counted signals, since rows are made while loading.
#[derive(Clone)]
struct Line {
    title: SourceTitle,
    /// None while searching.
    found: ArcRwSignal<Option<Result<Vec<SourceEntry>, String>>>,
    pick: ArcRwSignal<usize>,
    on: ArcRwSignal<bool>,
    /// Newest chapter of the picked entry. None while loading, Some(None) when it isn't known.
    latest: ArcRwSignal<Option<Option<f64>>>,
}

impl Line {
    fn new(title: SourceTitle) -> Self {
        Self {
            title,
            found: ArcRwSignal::new(None),
            pick: ArcRwSignal::new(0),
            on: ArcRwSignal::new(false),
            latest: ArcRwSignal::new(None),
        }
    }

    fn entry(&self) -> Option<SourceEntry> {
        self.found.with_untracked(|f| {
            f.as_ref()?
                .as_ref()
                .ok()?
                .get(self.pick.get_untracked())
                .cloned()
        })
    }

    async fn load_latest(&self, source: &str) {
        let Some(entry) = self.entry() else { return };
        self.latest.set(None);
        let newest = ipc::source_chapters(None, source, &entry.id)
            .await
            .ok()
            .and_then(|l| {
                l.chapters
                    .iter()
                    .map(|c| c.number)
                    .filter(|n| n.is_finite())
                    .reduce(f64::max)
            });
        // Another entry may have been picked in the meantime.
        if self.entry().is_some_and(|e| e.id == entry.id) {
            self.latest.set(Some(newest));
        }
    }
}

#[component]
pub(super) fn MoveCard(
    installed: LocalResource<Result<Vec<ExtensionInfo>, String>>,
) -> impl IntoView {
    let toast = toasts();
    let usage = LocalResource::new(ipc::source_usage);
    let from = RwSignal::new(String::new());
    let to = RwSignal::new(String::new());
    let lines = RwSignal::new(Vec::<Line>::new());
    let left = RwSignal::new(0usize);
    let moving = RwSignal::new(false);
    // Changing either source makes running searches stop.
    let run = StoredValue::new(0u32);
    let reset = move || {
        run.update_value(|n| *n += 1);
        lines.set(vec![]);
        left.set(0);
    };

    let find = move |_| {
        reset();
        let id = run.get_value();
        let current = move || run.try_get_value() == Some(id);
        let (source, target) = (from.get_untracked(), to.get_untracked());
        left.set(1);
        leptos::task::spawn_local(async move {
            let titles = ipc::titles_on_source(&source).await;
            if !current() {
                return;
            }
            let titles = match titles {
                Ok(t) => t,
                Err(e) => {
                    left.set(0);
                    toast.error(e);
                    return;
                }
            };
            let all: Vec<Line> = titles.into_iter().map(Line::new).collect();
            left.set(all.len());
            lines.set(all.clone());
            let queue = Rc::new(RefCell::new(all.into_iter()));
            for _ in 0..AT_ONCE {
                let (queue, target) = (queue.clone(), target.clone());
                leptos::task::spawn_local(async move {
                    while current() {
                        let Some(line) = queue.borrow_mut().next() else {
                            break;
                        };
                        let found = ipc::match_title(&target, &line.title).await;
                        if !current() {
                            break;
                        }
                        line.on.set(found.as_ref().is_ok_and(|m| m.sure));
                        line.found.set(Some(found.map(|m| m.entries)));
                        line.load_latest(&target).await;
                        if current() {
                            left.update(|n| *n -= 1);
                        }
                    }
                });
            }
        });
    };

    let chosen = move || lines.with(|l| l.iter().filter(|l| l.on.get()).count());
    let apply = move |_| {
        let moves: Vec<SourceMove> = lines.with_untracked(|l| {
            l.iter()
                .filter(|l| l.on.get_untracked())
                .filter_map(|l| {
                    Some(SourceMove {
                        media_id: l.title.media_id,
                        entry_id: l.title.entry.id.clone(),
                        to: l.entry()?,
                        latest: l.latest.get_untracked().flatten(),
                    })
                })
                .collect()
        });
        moving.set(true);
        leptos::task::spawn_local(async move {
            match ipc::move_titles(&from.get_untracked(), &to.get_untracked(), &moves).await {
                Ok(n) => {
                    toast.info(tf("move.moved", &[&n.to_string()]));
                    reset();
                    usage.refetch();
                }
                Err(e) => toast.error(e),
            }
            moving.set(false);
        });
    };

    let targets = move || {
        let from = from.get();
        installed
            .get()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|e| {
                e.kind == MediaKind::Manga && e.enabled && e.error.is_none() && e.id != from
            })
            .collect::<Vec<_>>()
    };
    let used = Memo::new(move |_| usage.get().and_then(|r| r.ok()).unwrap_or_default());

    view! {
        <Show when=move || used.with(|u| !u.is_empty())>
            <Card title=t("move.title") hint=t("move.hint")>
                <div class="flex flex-wrap items-center gap-2">
                    <select class=SELECT aria-label=t("move.from") disabled=move || moving.get() on:change=move |e| {
                        from.set(event_target_value(&e));
                        if from.get_untracked() == to.get_untracked() {
                            to.set(String::new());
                        }
                        reset();
                    }>
                        <option value="" selected=move || from.with(|f| f.is_empty())>{t("move.from")}</option>
                        {move || used.get().into_iter().map(|u| {
                            let id = u.source_id.clone();
                            view! { <option value=u.source_id selected=move || from.with(|f| *f == id)>{format!("{} ({})", u.source_name, u.titles)}</option> }
                        }).collect_view()}
                    </select>
                    <span class="text-faint" aria-hidden="true">"→"</span>
                    <select class=SELECT aria-label=t("move.to") disabled=move || moving.get() on:change=move |e| { to.set(event_target_value(&e)); reset() }>
                        <option value="" selected=move || to.with(|f| f.is_empty())>{t("move.to")}</option>
                        {move || targets().into_iter().map(|s| {
                            let id = s.id.clone();
                            view! { <option value=s.id selected=move || to.with(|f| *f == id)>{s.name}</option> }
                        }).collect_view()}
                    </select>
                    <button class=BTN disabled=move || moving.get() || { left.get() > 0 } || from.with(|f| f.is_empty()) || to.with(|f| f.is_empty()) on:click=find>
                        {move || if left.get() > 0 {
                            view! { <Spinner class="h-4 w-4"/>{tf("move.left", &[&left.get().to_string()])} }.into_any()
                        } else {
                            view! { <Icon name="search" class="h-4 w-4"/>{t("move.find")} }.into_any()
                        }}
                    </button>
                </div>
                <Show when=move || lines.with(|l| !l.is_empty())>
                    <p class="text-xs text-faint">{t("move.review")}</p>
                    <div class="-my-2 flex flex-col divide-y divide-border">
                        {move || lines.get().into_iter().map(|line| view! { <MoveRow line=line source=to/> }).collect_view()}
                    </div>
                    <div class="flex justify-end">
                        <button class=BTN_PRIMARY disabled=move || moving.get() || chosen() == 0 on:click=apply>{move || tf("move.apply", &[&chosen().to_string()])}</button>
                    </div>
                </Show>
            </Card>
        </Show>
    }
}

#[component]
fn MoveRow(line: Line, source: RwSignal<String>) -> impl IntoView {
    let name = line.title.entry.title.clone();
    let kind = if line.title.media_id.is_some() {
        t("nav.library")
    } else {
        t("move.bookmark")
    };
    let chapter = line.title.chapter;
    let detail = match chapter {
        Some(n) => format!("{kind} · {}", tf("details.ch_n", &[&fmt_num(n)])),
        None => kind.to_string(),
    };
    let (on, found, latest) = (line.on.clone(), line.found.clone(), line.latest.clone());
    let usable = {
        let found = found.clone();
        move || found.with(|f| matches!(f, Some(Ok(l)) if !l.is_empty()))
    };
    let pick = {
        let line = line.clone();
        move |i: usize| {
            let line = line.clone();
            line.pick.set(i);
            line.on.set(true);
            leptos::task::spawn_local(
                async move { line.load_latest(&source.get_untracked()).await },
            );
        }
    };
    view! {
        <div class="flex items-center gap-3 py-2.5">
            <input type="checkbox" class="h-4 w-4 shrink-0 accent-[var(--accent-9)]" aria-label=name.clone() disabled=move || !usable()
                prop:checked={ let on = on.clone(); move || on.get() } on:change=move |e| on.set(event_target_checked(&e))/>
            <div class="min-w-0 flex-1">
                <p class="truncate text-sm" title=name.clone()>{name.clone()}</p>
                <p class="text-xs text-faint">{detail}</p>
            </div>
            <div class="min-w-0 flex-1">
                {move || {
                    let pick = pick.clone();
                    let latest = latest.clone();
                    match found.get() {
                        None => view! { <Spinner class="h-4 w-4"/> }.into_any(),
                        Some(Err(e)) => view! { <p class="text-xs text-danger">{e}</p> }.into_any(),
                        Some(Ok(list)) if list.is_empty() => view! { <p class="text-xs text-faint">{t("move.none")}</p> }.into_any(),
                        Some(Ok(list)) => view! {
                            <select class=format!("{SELECT} w-full") aria-label=t("move.match") on:change=move |e| pick(event_target_value(&e).parse().unwrap_or(0))>
                                {list.into_iter().enumerate().map(|(i, e)| view! { <option value=i.to_string()>{e.title}</option> }).collect_view()}
                            </select>
                            <p class="mt-1 text-xs">
                                {move || match latest.get() {
                                    None => view! { <span class="text-faint">"…"</span> }.into_any(),
                                    Some(None) => view! { <span class="text-danger">{t("move.no_chapters")}</span> }.into_any(),
                                    // The new source hasn't got as far as the person has.
                                    Some(Some(n)) if chapter.is_some_and(|c| n < c.floor()) => view! { <span class="text-danger">{tf("move.behind", &[&fmt_num(n)])}</span> }.into_any(),
                                    Some(Some(n)) => view! { <span class="text-faint">{tf("move.up_to", &[&fmt_num(n)])}</span> }.into_any(),
                                }}
                            </p>
                        }.into_any(),
                    }
                }}
            </div>
        </div>
    }
}
