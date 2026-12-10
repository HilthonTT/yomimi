use std::collections::HashMap;
use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{ReaderChapter, ReaderFit, ReaderMode, ReaderPrefs, ReadingDirection};

use crate::app::{Immersive, ReaderCtx, ReaderState};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{ErrorBox, Spinner};
use crate::i18n::t;
use crate::ipc;
use crate::util::fmt_num;

#[component]
pub fn Reader() -> impl IntoView {
    let ctx = expect_context::<ReaderCtx>().0;
    let immersive = expect_context::<Immersive>().0;
    let navigate = use_navigate();
    immersive.set(true);
    on_cleanup(move || {
        immersive.set(false);
        leptos::task::spawn_local(async {
            let _ = ipc::set_fullscreen(false).await;
            let _ = ipc::presence_clear().await;
        });
    });
    view! {
        <div class="fixed inset-0 z-50 bg-[#0b0b0c]">
            {move || match ctx.get() {
                Some(s) => view! { <ReaderView state=s/> }.into_any(),
                None => {
                    let navigate = navigate.clone();
                    view! {
                        <div class="grid h-full place-items-center text-center">
                            <button class="text-sm text-accent-fg hover:underline" on:click=move |_| navigate("/", Default::default())>"Nothing open. Go home"</button>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

/// Groups pages for double-page mode: wide pages (spreads) stand alone.
fn spreads(pages: usize, dims: &HashMap<usize, (u32, u32)>) -> Vec<Vec<usize>> {
    let wide = |i: usize| dims.get(&i).is_some_and(|(w, h)| w > h);
    let mut out = vec![];
    let mut i = 0;
    while i < pages {
        if wide(i) || i == 0 || i + 1 >= pages || wide(i + 1) {
            out.push(vec![i]);
            i += 1;
        } else {
            out.push(vec![i, i + 1]);
            i += 2;
        }
    }
    out
}

#[component]
fn ReaderView(state: ReaderState) -> impl IntoView {
    let toast = toasts();
    let ctx = expect_context::<ReaderCtx>().0;
    let media_id = state.media_id;
    let source_id = state.source_id.clone();
    let chapters = StoredValue::new(state.chapters.clone());
    let index = state.index;
    let chapter = state.chapters[index].clone();
    let number = chapter.number;

    let prefs = RwSignal::new(ReaderPrefs::default());
    leptos::task::spawn_local(async move {
        if let Ok(p) = ipc::reader_prefs(media_id).await {
            prefs.set(p);
        }
    });
    let save_prefs = move |p: ReaderPrefs| {
        prefs.set(p);
        leptos::task::spawn_local(async move {
            let _ = ipc::set_reader_prefs(media_id, p).await;
        });
    };

    let data = LocalResource::new({
        let (src, cid) = (source_id.clone(), chapter.id.clone());
        move || {
            let (src, cid) = (src.clone(), cid.clone());
            async move { ipc::open_chapter(media_id, &src, &cid, number).await }
        }
    });

    let page = RwSignal::new(state.start_page.unwrap_or(0));
    let at_end = RwSignal::new(false);
    let bar = RwSignal::new(true);
    let fullscreen = RwSignal::new(false);
    let dims = RwSignal::new(HashMap::<usize, (u32, u32)>::new());
    let bar_timer = StoredValue::new(0u32);
    let strip = NodeRef::<html::Div>::new();

    let info = move || data.get().and_then(|r| r.ok());
    let pages = move || info().map(|c| c.pages).unwrap_or(0);
    let url = move |c: &ReaderChapter, i: usize| format!("{}/page/{}/{i}", c.base, c.key);

    let open_index = move |i: usize| {
        let list = chapters.get_value();
        if i < list.len() {
            ctx.update(|s| {
                if let Some(s) = s {
                    s.index = i;
                    s.start_page = None;
                }
            });
        }
    };
    let has_next = index + 1 < state.chapters.len();
    let has_prev = index > 0;

    let poke_bar = move || {
        bar.set(true);
        let n = bar_timer.get_value() + 1;
        bar_timer.set_value(n);
        set_timeout(move || if bar_timer.get_value() == n { bar.set(false) }, Duration::from_millis(2200));
    };

    let groups = move || spreads(pages(), &dims.get());
    let group_of = move |p: usize| groups().iter().position(|g| g.contains(&p)).unwrap_or(0);

    let next = move || {
        let n = pages();
        if n == 0 {
            return;
        }
        if at_end.get_untracked() {
            if has_next {
                open_index(index + 1);
            }
            return;
        }
        let p = page.get_untracked();
        let target = match prefs.get_untracked().mode {
            ReaderMode::Double => groups().get(group_of(p) + 1).map(|g| g[0]),
            _ => (p + 1 < n).then_some(p + 1),
        };
        match target {
            Some(t) => page.set(t),
            None => at_end.set(true),
        }
    };
    let prev = move || {
        if at_end.get_untracked() {
            at_end.set(false);
            return;
        }
        let p = page.get_untracked();
        if p == 0 {
            if has_prev {
                open_index(index - 1);
            }
            return;
        }
        let target = match prefs.get_untracked().mode {
            ReaderMode::Double => groups().get(group_of(p).saturating_sub(1)).map(|g| g[0]).unwrap_or(0),
            _ => p - 1,
        };
        page.set(target);
    };
    let rtl = move || prefs.get().direction == ReadingDirection::Rtl && prefs.get().mode != ReaderMode::Strip;
    let go_left = move || if rtl() { next() } else { prev() };
    let go_right = move || if rtl() { prev() } else { next() };

    let toggle_fullscreen = move || {
        let on = !fullscreen.get_untracked();
        fullscreen.set(on);
        leptos::task::spawn_local(async move {
            let _ = ipc::set_fullscreen(on).await;
        });
    };
    let cycle_mode = move || {
        let mut p = prefs.get_untracked();
        p.mode = match p.mode {
            ReaderMode::Paged => ReaderMode::Double,
            ReaderMode::Double => ReaderMode::Strip,
            ReaderMode::Strip => ReaderMode::Paged,
        };
        save_prefs(p);
    };

    // Preload the next pages and save progress shortly after the page settles.
    Effect::new(move |_| {
        let p = page.get();
        let end = at_end.get();
        let Some(c) = info() else { return };
        for i in (p + 1)..(p + 5).min(c.pages) {
            ipc::preload_image(&url(&c, i));
        }
        let Some(m) = media_id else { return };
        let total = c.pages;
        let shown = if end { total.saturating_sub(1) } else { p };
        let last_in_view = match prefs.get_untracked().mode {
            ReaderMode::Double => groups().get(group_of(shown)).and_then(|g| g.last().copied()).unwrap_or(shown),
            _ => shown,
        };
        set_timeout(
            move || {
                if page.get_untracked() != p || at_end.get_untracked() != end {
                    return;
                }
                leptos::task::spawn_local(async move {
                    let _ = ipc::presence_reading(m, number, last_in_view, total).await;
                    if let Err(e) = ipc::reader_progress(m, number, last_in_view, total).await {
                        toast.error(e);
                    }
                });
            },
            Duration::from_millis(700),
        );
    });

    // Strip mode: jump to the saved page once, then follow the scroll position.
    let scrolled_to_start = StoredValue::new(false);
    Effect::new(move |_| {
        if prefs.get().mode != ReaderMode::Strip || info().is_none() || scrolled_to_start.get_value() {
            return;
        }
        scrolled_to_start.set_value(true);
        let p = page.get_untracked();
        request_animation_frame(move || {
            if let Some(el) = strip.get_untracked()
                && let Some(child) = el.children().item(p as u32)
            {
                child.scroll_into_view();
            }
        });
    });
    let on_strip_scroll = move |_| {
        let Some(el) = strip.get_untracked() else { return };
        let mid = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(800.0) / 2.0;
        let kids = el.children();
        for i in 0..kids.length() {
            if let Some(k) = kids.item(i)
                && k.get_bounding_client_rect().bottom() > mid
            {
                let n = pages();
                if (i as usize) < n && page.get_untracked() != i as usize {
                    page.set(i as usize);
                }
                at_end.set(i as usize >= n);
                break;
            }
        }
    };

    let key_handle = window_event_listener(leptos::ev::keydown, move |e| {
        if e.ctrl_key() || e.meta_key() || e.alt_key() {
            return;
        }
        let strip_mode = prefs.get_untracked().mode == ReaderMode::Strip;
        let handled = match e.key().as_str() {
            "ArrowLeft" | "a" | "A" if !strip_mode => { go_left(); true }
            "ArrowRight" | "d" | "D" if !strip_mode => { go_right(); true }
            " " if !strip_mode => { next(); true }
            "f" | "F" => { toggle_fullscreen(); true }
            "m" | "M" => { cycle_mode(); true }
            "Escape" if fullscreen.get_untracked() => { toggle_fullscreen(); true }
            _ => false,
        };
        if handled {
            e.prevent_default();
        }
    });
    on_cleanup(move || key_handle.remove());
    poke_bar();

    let img_class = move || match (prefs.get().mode, prefs.get().fit) {
        (ReaderMode::Strip, ReaderFit::Original) => "mx-auto block max-w-none",
        (ReaderMode::Strip, _) => "mx-auto block w-full max-w-3xl",
        (ReaderMode::Double, ReaderFit::Width) => "h-auto w-1/2 min-w-0 object-contain",
        (_, ReaderFit::Width) => "h-auto w-full max-w-none object-contain",
        (_, ReaderFit::Original) => "max-w-none",
        (_, ReaderFit::Height) => "h-full w-auto max-w-full min-w-0 object-contain",
    };
    let record_dims = move |i: usize, ev: leptos::ev::Event| {
        if !dims.get_untracked().contains_key(&i) {
            let img = event_target::<web_sys::HtmlImageElement>(&ev);
            dims.update(|d| {
                d.insert(i, (img.natural_width(), img.natural_height()));
            });
        }
    };
    let title = state.title.clone();
    let chapter_label = format!(
        "Ch {}{}",
        fmt_num(number),
        chapter.title.clone().filter(|t| !t.is_empty()).map(|t| format!(" · {t}")).unwrap_or_default()
    );

    view! {
        <div class="relative h-full w-full" on:mousemove=move |e| if e.client_y() < 90 { poke_bar() }>
            // Top bar
            <div class=move || if bar.get() { "absolute inset-x-0 top-0 z-20 flex items-center gap-3 bg-gradient-to-b from-black/80 to-transparent px-5 pt-4 pb-8 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 top-0 z-20 flex items-center gap-3 px-5 pt-4 pb-8 opacity-0 transition-opacity duration-150" }>
                <button class="grid h-9 w-9 place-items-center rounded-full bg-white/10 text-white hover:bg-white/20" on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
                    <Icon name="back" class="h-4 w-4"/>
                </button>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium text-white">{title}</p>
                    <p class="truncate text-xs text-white/60">{chapter_label}</p>
                </div>
                <select class="h-9 rounded-lg bg-white/10 px-2 text-sm text-white focus:outline-none" on:change=move |e| {
                    let mut p = prefs.get_untracked();
                    p.mode = match event_target_value(&e).as_str() { "double" => ReaderMode::Double, "strip" => ReaderMode::Strip, _ => ReaderMode::Paged };
                    save_prefs(p);
                }>
                    <option value="paged" selected=move || prefs.get().mode == ReaderMode::Paged>{t("reader.paged")}</option>
                    <option value="double" selected=move || prefs.get().mode == ReaderMode::Double>{t("reader.double")}</option>
                    <option value="strip" selected=move || prefs.get().mode == ReaderMode::Strip>{t("reader.strip")}</option>
                </select>
                <select class="h-9 rounded-lg bg-white/10 px-2 text-sm text-white focus:outline-none" on:change=move |e| {
                    let mut p = prefs.get_untracked();
                    p.fit = match event_target_value(&e).as_str() { "width" => ReaderFit::Width, "original" => ReaderFit::Original, _ => ReaderFit::Height };
                    save_prefs(p);
                }>
                    <option value="height" selected=move || prefs.get().fit == ReaderFit::Height>{t("reader.fit_height")}</option>
                    <option value="width" selected=move || prefs.get().fit == ReaderFit::Width>{t("reader.fit_width")}</option>
                    <option value="original" selected=move || prefs.get().fit == ReaderFit::Original>{t("reader.original")}</option>
                </select>
                <button class="h-9 rounded-lg bg-white/10 px-3 text-sm text-white hover:bg-white/20" on:click=move |_| {
                    let mut p = prefs.get_untracked();
                    p.direction = if p.direction == ReadingDirection::Rtl { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    save_prefs(p);
                }>
                    {move || if prefs.get().direction == ReadingDirection::Rtl { t("reader.rtl") } else { t("reader.ltr") }}
                </button>
                <button class="grid h-9 w-9 place-items-center rounded-lg bg-white/10 text-white hover:bg-white/20" on:click=move |_| toggle_fullscreen()>
                    {move || if fullscreen.get() { view! { <Icon name="minimize" class="h-4 w-4"/> } } else { view! { <Icon name="fullscreen" class="h-4 w-4"/> } }}
                </button>
            </div>

            {move || match data.get() {
                None => view! { <div class="grid h-full place-items-center"><Spinner class="h-8 w-8"/></div> }.into_any(),
                Some(Err(e)) => view! { <div class="grid h-full place-items-center"><ErrorBox message=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
                Some(Ok(c)) => {
                    let c2 = c.clone();
                    match prefs.get().mode {
                        ReaderMode::Strip => view! {
                            <div class="h-full overflow-y-auto" on:scroll=on_strip_scroll on:click=move |_| poke_bar()>
                                <div node_ref=strip class="flex flex-col pb-24">
                                    {(0..c.pages).map(|i| view! {
                                        <img src=url(&c, i) loading="lazy" class=img_class style="min-height:200px" on:load=move |e| record_dims(i, e)/>
                                    }).collect_view()}
                                    <ChapterEnd has_next=has_next on_next=Callback::new(move |_| open_index(index + 1))/>
                                </div>
                            </div>
                        }.into_any(),
                        mode => view! {
                            <div class="flex h-full w-full overflow-auto">
                                <div class="relative m-auto flex h-full min-h-0 w-full items-center justify-center">
                                    {move || if at_end.get() {
                                        view! { <ChapterEnd has_next=has_next on_next=Callback::new(move |_| open_index(index + 1))/> }.into_any()
                                    } else {
                                        let p = page.get();
                                        let group = if mode == ReaderMode::Double { groups().get(group_of(p)).cloned().unwrap_or(vec![p]) } else { vec![p] };
                                        let c = c2.clone();
                                        view! {
                                            <div class=move || if rtl() { "flex h-full max-h-full w-full flex-row-reverse items-center justify-center" } else { "flex h-full max-h-full w-full items-center justify-center" }>
                                                {group.into_iter().map(|i| view! {
                                                    <img src=url(&c, i) class=img_class on:load=move |e| record_dims(i, e) draggable="false"/>
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }}
                                    <button class="absolute inset-y-0 left-0 w-1/3 cursor-w-resize focus:outline-none" aria-label="Left" on:click=move |_| go_left()></button>
                                    <button class="absolute inset-y-0 left-1/3 w-1/3 focus:outline-none" aria-label="Menu" on:click=move |_| poke_bar()></button>
                                    <button class="absolute inset-y-0 right-0 w-1/3 cursor-e-resize focus:outline-none" aria-label="Right" on:click=move |_| go_right()></button>
                                </div>
                            </div>
                        }.into_any(),
                    }
                }
            }}

            // Bottom page indicator
            <div class=move || if bar.get() { "pointer-events-none absolute inset-x-0 bottom-0 z-20 flex justify-center pb-5 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 bottom-0 z-20 flex justify-center pb-5 opacity-0 transition-opacity duration-150" }>
                <div class="pointer-events-auto flex items-center gap-3 rounded-pill bg-black/60 px-4 py-2 text-xs text-white/80 backdrop-blur-md">
                    <button class="disabled:opacity-30" disabled=!has_prev title=t("reader.prev_chapter") on:click=move |_| open_index(index - 1)><Icon name="left" class="h-4 w-4"/></button>
                    <span class="tabular-nums">{move || format!("{} / {}", (page.get() + 1).min(pages().max(1)), pages())}</span>
                    <input type="range" min="0" max=move || pages().saturating_sub(1).to_string() class="w-48 accent-white"
                        prop:value=move || page.get().to_string()
                        on:input=move |e| {
                            if let Ok(p) = event_target_value(&e).parse::<usize>() {
                                at_end.set(false);
                                page.set(p);
                                if prefs.get_untracked().mode == ReaderMode::Strip
                                    && let Some(el) = strip.get_untracked()
                                    && let Some(child) = el.children().item(p as u32)
                                {
                                    child.scroll_into_view();
                                }
                            }
                        }/>
                    <button class="disabled:opacity-30" disabled=!has_next title=t("reader.next_chapter") on:click=move |_| open_index(index + 1)><Icon name="right" class="h-4 w-4"/></button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ChapterEnd(has_next: bool, on_next: Callback<()>) -> impl IntoView {
    view! {
        <div class="flex min-h-[50vh] w-full flex-col items-center justify-center gap-4 text-center">
            <p class="text-sm text-white/60">{t("reader.end")}</p>
            {if has_next {
                view! {
                    <button class="rounded-pill bg-accent px-5 py-2 text-sm font-semibold text-white hover:bg-accent-hi" on:click=move |_| on_next.run(())>
                        {t("reader.next_chapter")}
                    </button>
                }.into_any()
            } else {
                view! { <p class="text-xs text-white/40">"You're all caught up."</p> }.into_any()
            }}
        </div>
    }
}
