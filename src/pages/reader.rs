use std::cell::Cell;
use std::collections::HashMap;
use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use yomimi_core::{
    ReaderChapter, ReaderFit, ReaderMode, ReaderPrefs, ReaderTone, ReadingDirection, ShortcutGroup,
};

use crate::app::{AppSettings, Immersive, ReaderCtx, ReaderState};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{ErrorBox, Spinner};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::util::fmt_num;

/// Whether the reader fills the screen. It outlives the chapter's view.
#[derive(Clone, Copy)]
pub struct ReaderFullscreen(pub RwSignal<bool>);

#[component]
pub fn Reader() -> impl IntoView {
    let ctx = expect_context::<ReaderCtx>().0;
    let immersive = expect_context::<Immersive>().0;
    let navigate = use_navigate();
    let fullscreen = RwSignal::new(false);
    crate::util::track_fullscreen(fullscreen);
    provide_context(ReaderFullscreen(fullscreen));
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
                Some(s) if crate::pages::novel::is_book(&s) => view! {
                    <crate::pages::novel::BookGate state=s fallback=Callback::new(|s: ReaderState| view! { <ReaderView state=s/> }.into_any())/>
                }.into_any(),
                Some(s) if s.novel => view! { <crate::pages::novel::NovelView state=s book=None/> }.into_any(),
                Some(s) => view! { <ReaderView state=s/> }.into_any(),
                None => {
                    let navigate = navigate.clone();
                    view! {
                        <div class="grid h-full place-items-center text-center">
                            <button class="text-sm text-accent-fg hover:underline" on:click=move |_| navigate("/", Default::default())>{t("reader.nothing_open")}</button>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

/// The pages shown together in double-page mode. The first page is a cover and stays alone, unless
/// `shift` pairs it, for chapters whose spreads would otherwise be split.
fn spreads(pages: usize, dims: &HashMap<usize, (u32, u32)>, shift: bool) -> Vec<Vec<usize>> {
    let wide = |i: usize| dims.get(&i).is_some_and(|(w, h)| w > h);
    let mut out = vec![];
    let mut i = 0;
    while i < pages {
        if wide(i) || (i == 0 && !shift) || i + 1 >= pages || wide(i + 1) {
            out.push(vec![i]);
            i += 1;
        } else {
            out.push(vec![i, i + 1]);
            i += 2;
        }
    }
    out
}

fn scroll_speed(level: u8) -> f64 {
    15.0 * 1.45f64.powi(i32::from(level.clamp(1, 10)))
}

const ZOOM_MAX: f64 = 4.0;
const CHROME_BTN: &str =
    "grid h-9 w-9 place-items-center rounded-lg bg-white/10 text-white hover:bg-white/20";
const CHROME_BTN_ON: &str =
    "grid h-9 w-9 place-items-center rounded-lg bg-accent text-white hover:bg-accent-hi";

#[component]
fn ReaderView(state: ReaderState) -> impl IntoView {
    let toast = toasts();
    let app_settings = expect_context::<AppSettings>();
    let ctx = expect_context::<ReaderCtx>().0;
    let media_id = state.media_id;
    let source_id = state.source_id.clone();
    let chapters = StoredValue::new(state.chapters.clone());
    let index = state.index;
    let chapter = state.chapters[index].clone();
    let number = chapter.number;
    let resume_scroll = state.autoscroll;

    let prefs = RwSignal::new(ReaderPrefs::default());
    let prefs_loaded = RwSignal::new(false);
    leptos::task::spawn_local(async move {
        if let Ok(p) = ipc::reader_prefs(media_id).await {
            prefs.set(p);
        }
        prefs_loaded.set(true);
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
    let progress = LocalResource::new(move || async move {
        match media_id {
            Some(m) => ipc::library_entry(m)
                .await
                .ok()
                .flatten()
                .map(|e| e.progress),
            None => None,
        }
    });

    let start = state.start_page.unwrap_or(0.0).max(0.0);
    let page = RwSignal::new(start.floor() as usize);
    let checkpoint = RwSignal::new(start);
    let pending_restore = StoredValue::new(None::<f64>);
    let at_end = RwSignal::new(false);
    let bar = RwSignal::new(true);
    let fullscreen = expect_context::<ReaderFullscreen>().0;
    let progress_warned = StoredValue::new(false);
    let panel = RwSignal::new(false);
    let menu = RwSignal::new(false);
    let dims = RwSignal::new(HashMap::<usize, (u32, u32)>::new());
    let bar_timer = StoredValue::new(0u32);
    let strip = NodeRef::<html::Div>::new();
    let scroller = NodeRef::<html::Div>::new();
    let paged_box = NodeRef::<html::Div>::new();
    let panel_list = NodeRef::<html::Div>::new();
    let scroll_anchor = StoredValue::new(0.0f64);
    let zoom = RwSignal::new(1.0f64);
    let pan = RwSignal::new((0.0f64, 0.0f64));
    let dragging = RwSignal::new(false);
    let drag = StoredValue::new(None::<(f64, f64, f64, f64)>);
    let autoscroll = RwSignal::new(false);
    let scroll_timer = StoredValue::new(None::<IntervalHandle>);

    let info = move || data.get().and_then(|r| r.ok());
    // The chapter can be shorter on another source. Starting on its last page would mark it read.
    Effect::new(move |_| {
        if start > 0.0
            && info().is_some_and(|c| start.floor() as usize + 1 >= c.pages)
            && page.get_untracked() == start.floor() as usize
        {
            page.set(0);
            checkpoint.set(0.0);
        }
    });
    let pages = move || info().map(|c| c.pages).unwrap_or(0);
    let url = move |c: &ReaderChapter, i: usize| format!("{}/page/{}/{i}", c.base, c.key);
    let strip_mode = move || prefs.with_untracked(|p| p.mode == ReaderMode::Strip);
    let mode = Memo::new(move |_| prefs.with(|p| p.mode));

    let open_index = move |i: usize| {
        let list = chapters.get_value();
        if i < list.len() {
            let keep_scrolling = autoscroll.try_get_untracked().unwrap_or(false);
            ctx.update(|s| {
                if let Some(s) = s {
                    s.index = i;
                    s.start_page = None;
                    s.autoscroll = keep_scrolling;
                }
            });
        }
    };
    let has_next = index + 1 < state.chapters.len();
    let has_prev = index > 0;
    let next_label = state
        .chapters
        .get(index + 1)
        .map(|c| tf("reader.ch_n", &[&fmt_num(c.number)]));

    let poke_bar = move || {
        bar.set(true);
        let n = bar_timer.get_value() + 1;
        bar_timer.set_value(n);
        set_timeout(
            move || {
                if bar_timer.try_get_value() == Some(n) && !menu.get_untracked() {
                    bar.set(false);
                }
            },
            Duration::from_millis(2200),
        );
    };
    let pin_bar = move |on: bool| {
        bar_timer.update_value(|n| *n += 1);
        bar.set(on);
    };

    let stop_scroll = move || {
        if let Some(Some(h)) = scroll_timer.try_get_value() {
            h.clear();
        }
        scroll_timer.try_set_value(None);
        if autoscroll.try_get_untracked() == Some(true) {
            autoscroll.set(false);
        }
    };
    let start_scroll = move || {
        if !strip_mode() {
            return;
        }
        stop_scroll();
        autoscroll.set(true);
        pin_bar(false);
        let last = Cell::new(js_sys::Date::now());
        let carry = Cell::new(0.0f64);
        let tick = move || {
            let Some(el) = scroller.get_untracked() else {
                return;
            };
            let now = js_sys::Date::now();
            let dt = ((now - last.get()) / 1000.0).clamp(0.0, 0.1);
            last.set(now);
            let total = carry.get() + scroll_speed(prefs.get_untracked().scroll_speed) * dt;
            let whole = total.floor();
            carry.set(total - whole);
            if whole >= 1.0 {
                el.scroll_by_with_x_and_y(0.0, whole);
            }
            let bottom = el.scroll_top() + el.client_height() >= el.scroll_height() - 2;
            if bottom && !(has_next && prefs.get_untracked().auto_next) {
                stop_scroll();
            }
        };
        if let Ok(h) = set_interval_with_handle(tick, Duration::from_millis(16)) {
            scroll_timer.set_value(Some(h));
        }
    };
    let toggle_scroll = move || {
        if autoscroll.get_untracked() {
            stop_scroll()
        } else {
            start_scroll()
        }
    };
    on_cleanup(stop_scroll);

    let groups = move || spreads(pages(), &dims.get(), prefs.with(|p| p.shift_pairs));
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
            ReaderMode::Double => groups()
                .get(group_of(p).saturating_sub(1))
                .map(|g| g[0])
                .unwrap_or(0),
            _ => p - 1,
        };
        page.set(target);
    };
    let rtl = move || {
        prefs.get().direction == ReadingDirection::Rtl && prefs.get().mode != ReaderMode::Strip
    };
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
        stop_scroll();
        save_prefs(p);
    };
    let toggle_pairs = move || {
        let mut p = prefs.get_untracked();
        p.shift_pairs = !p.shift_pairs;
        save_prefs(p);
    };
    let change_speed = move |delta: i8| {
        let mut p = prefs.get_untracked();
        p.scroll_speed = (p.scroll_speed as i8 + delta).clamp(1, 10) as u8;
        save_prefs(p);
    };

    let reset_zoom = move || {
        zoom.set(1.0);
        pan.set((0.0, 0.0));
    };
    let clamp_pan = move |(x, y): (f64, f64), z: f64| {
        let (w, h) = paged_box
            .get_untracked()
            .map(|b| (f64::from(b.client_width()), f64::from(b.client_height())))
            .unwrap_or_default();
        let (mx, my) = ((z - 1.0) * w / 2.0, (z - 1.0) * h / 2.0);
        (x.clamp(-mx, mx), y.clamp(-my, my))
    };
    let zoom_at = move |target: f64, cx: Option<(f64, f64)>| {
        let Some(b) = paged_box.get_untracked() else {
            return;
        };
        let z1 = target.clamp(1.0, ZOOM_MAX);
        if z1 <= 1.001 {
            reset_zoom();
            return;
        }
        let r = b.get_bounding_client_rect();
        let (dx, dy) = cx
            .map(|(x, y)| {
                (
                    x - (r.left() + r.width() / 2.0),
                    y - (r.top() + r.height() / 2.0),
                )
            })
            .unwrap_or_default();
        let z0 = zoom.get_untracked();
        let (px, py) = pan.get_untracked();
        let nx = dx - (dx - px) / z0 * z1;
        let ny = dy - (dy - py) / z0 * z1;
        zoom.set(z1);
        pan.set(clamp_pan((nx, ny), z1));
    };
    Effect::new(move |_| {
        page.track();
        at_end.track();
        prefs.with(|p| (p.mode, p.fit));
        if zoom.get_untracked() != 1.0 {
            reset_zoom();
        }
    });

    let progress_failed = t("reader.progress_failed");
    Effect::new(move |_| {
        let p = page.get();
        let end = at_end.get();
        let strip_now = prefs.with(|p| p.mode == ReaderMode::Strip);
        let cp = if strip_now { checkpoint.get() } else { 0.0 };
        let Some(c) = info() else { return };
        for i in (p + 1)..(p + 5).min(c.pages) {
            ipc::preload_image(&url(&c, i));
        }
        let Some(m) = media_id else { return };
        let total = c.pages;
        let shown = if end { total.saturating_sub(1) } else { p };
        let last_in_view = match prefs.get_untracked().mode {
            ReaderMode::Double => groups()
                .get(group_of(shown))
                .and_then(|g| g.last().copied())
                .unwrap_or(shown),
            _ => shown,
        };
        let saved = if end {
            total.saturating_sub(1) as f64
        } else if strip_now {
            cp
        } else {
            last_in_view as f64
        };
        set_timeout(
            move || {
                if page.try_get_untracked() != Some(p)
                    || at_end.try_get_untracked() != Some(end)
                    || (strip_now && checkpoint.try_get_untracked() != Some(cp))
                {
                    return;
                }
                leptos::task::spawn_local(async move {
                    let _ = ipc::presence_reading(m, number, last_in_view, total).await;
                    match ipc::reader_progress(m, number, saved, total).await {
                        Ok(_) => progress_warned.set_value(false),
                        Err(e) if !progress_warned.get_value() => {
                            progress_warned.set_value(true);
                            toast.error(progress_failed.replace("{0}", &e));
                        }
                        Err(_) => {}
                    }
                });
            },
            Duration::from_millis(750),
        );
    });

    let prefetched = StoredValue::new(false);
    let prefetch_source = source_id.clone();
    Effect::new(move |_| {
        let p = page.get();
        let end = at_end.get();
        let Some(c) = info() else { return };
        if prefetched.get_value() || !has_next || (!end && p + 3 < c.pages) {
            return;
        }
        prefetched.set_value(true);
        let Some(nc) = chapters.with_value(|l| l.get(index + 1).cloned()) else {
            return;
        };
        let src = prefetch_source.clone();
        leptos::task::spawn_local(async move {
            if let Ok(rc) = ipc::open_chapter(media_id, &src, &nc.id, nc.number).await {
                for i in 0..rc.pages.min(4) {
                    ipc::preload_image(&url(&rc, i));
                }
            }
        });
    });

    let restore_offset = move |child: &web_sys::Element, frac: f64| {
        child.scroll_into_view();
        if frac > 0.0
            && let Some(sc) = scroller.get_untracked()
        {
            sc.scroll_by_with_x_and_y(0.0, child.get_bounding_client_rect().height() * frac);
        }
    };
    let scrolled_to_start = StoredValue::new(false);
    let resumed = StoredValue::new(false);
    Effect::new(move |_| {
        if !prefs_loaded.get() || info().is_none() {
            return;
        }
        if mode.get() != ReaderMode::Strip {
            scrolled_to_start.set_value(false);
            return;
        }
        if scrolled_to_start.get_value() {
            return;
        }
        scrolled_to_start.set_value(true);
        let cp = checkpoint.get_untracked();
        let p = page.get_untracked();
        let cp = if cp.floor() as usize == p {
            cp
        } else {
            p as f64
        };
        request_animation_frame(move || {
            if let Some(el) = strip.get_untracked()
                && let Some(child) = el.children().item(cp.floor() as u32)
            {
                restore_offset(&child, cp.fract());
                if cp.fract() > 0.0 {
                    pending_restore.set_value(Some(cp));
                }
            }
            if resume_scroll && resumed.try_get_value() == Some(false) {
                resumed.set_value(true);
                start_scroll();
            }
        });
    });
    let on_strip_load = move |i: usize, ev: leptos::ev::Event| {
        if let Some(cp) = pending_restore.get_value()
            && cp.floor() as usize == i
        {
            pending_restore.set_value(None);
            let img = event_target::<web_sys::Element>(&ev);
            restore_offset(&img, cp.fract());
        }
    };
    let interrupt = move || {
        pending_restore.set_value(None);
        if autoscroll.get_untracked() {
            stop_scroll();
        }
    };

    let on_strip_scroll = move |_| {
        let (Some(el), Some(sc)) = (strip.get_untracked(), scroller.get_untracked()) else {
            return;
        };
        let top = f64::from(sc.scroll_top());
        let dy = top - scroll_anchor.get_value();
        if dy > 48.0 {
            if bar.get_untracked() && !menu.get_untracked() {
                pin_bar(false);
            }
            scroll_anchor.set_value(top);
        } else if dy < -32.0 {
            if !autoscroll.get_untracked() {
                poke_bar();
            }
            scroll_anchor.set_value(top);
        }
        let view_top = sc.get_bounding_client_rect().top();
        let mid = view_top + f64::from(sc.client_height()) / 2.0;
        let n = pages();
        let kids = el.children();
        let mut cp = None;
        for i in 0..kids.length() {
            let Some(k) = kids.item(i) else { continue };
            let r = k.get_bounding_client_rect();
            let i = i as usize;
            if cp.is_none() && i < n && r.bottom() > view_top {
                cp =
                    Some(i as f64 + ((view_top - r.top()) / r.height().max(1.0)).clamp(0.0, 0.999));
            }
            if r.bottom() > mid {
                if i < n && page.get_untracked() != i {
                    page.set(i);
                }
                if at_end.get_untracked() != (i >= n) {
                    at_end.set(i >= n);
                }
                break;
            }
        }
        if let Some(cp) = cp
            && (cp - checkpoint.get_untracked()).abs() > 0.02
        {
            checkpoint.set(cp);
        }
    };
    let scroll_by_view = move |frac: f64| {
        if let Some(sc) = scroller.get_untracked() {
            sc.scroll_by_with_x_and_y(0.0, f64::from(sc.client_height()) * frac);
        }
    };

    Effect::new(move |_| {
        if !panel.get() {
            return;
        }
        request_animation_frame(move || {
            if let Some(list) = panel_list.get_untracked()
                && let Ok(Some(cur)) = list.query_selector("[data-current]")
            {
                let opts = web_sys::ScrollIntoViewOptions::new();
                opts.set_block(web_sys::ScrollLogicalPosition::Center);
                cur.scroll_into_view_with_scroll_into_view_options(&opts);
            }
        });
    });

    let key_handle = window_event_listener(leptos::ev::keydown, move |e| {
        if e.ctrl_key() || e.meta_key() || e.alt_key() {
            return;
        }
        let target = e
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok());
        if let Some(t) = &target
            && matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA")
        {
            if e.key() == "Escape"
                && let Ok(el) = wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(t.clone())
            {
                let _ = el.blur();
            }
            return;
        }
        let on_page = target
            .as_ref()
            .is_none_or(|t| matches!(t.tag_name().as_str(), "BODY" | "HTML" | "MAIN"));
        let strip = strip_mode();
        let zoomed = zoom.get_untracked() > 1.0;
        if e.key() == "Escape" {
            e.prevent_default();
            if zoomed {
                reset_zoom();
            } else if menu.get_untracked() {
                menu.set(false);
            } else if panel.get_untracked() {
                panel.set(false);
            } else if fullscreen.get_untracked() {
                toggle_fullscreen();
            } else {
                let _ = window().history().map(|h| h.back());
            }
            return;
        }
        let mut action = app_settings.shortcut(ShortcutGroup::Reader, &e.key());
        // Shift turns "next page" around, like Shift+Space in a browser.
        if e.shift_key() && action == Some("next_page") {
            action = Some("prev_page");
        }
        let handled = match action {
            Some("left") if !strip => {
                go_left();
                true
            }
            Some("right") if !strip => {
                go_right();
                true
            }
            Some("next_page") if !strip => {
                next();
                true
            }
            Some("prev_page") if !strip => {
                prev();
                true
            }
            Some("next_page") => {
                interrupt();
                scroll_by_view(0.9);
                true
            }
            Some("prev_page") => {
                interrupt();
                scroll_by_view(-0.9);
                true
            }
            Some("scroll_down") if strip => {
                interrupt();
                scroll_by_view(0.15);
                true
            }
            Some("scroll_up") if strip => {
                interrupt();
                scroll_by_view(-0.15);
                true
            }
            Some("first_page") => {
                interrupt();
                if strip {
                    if let Some(sc) = scroller.get_untracked() {
                        sc.set_scroll_top(0);
                    }
                } else {
                    at_end.set(false);
                    page.set(0);
                }
                true
            }
            Some("last_page") => {
                interrupt();
                if strip {
                    if let Some(sc) = scroller.get_untracked() {
                        sc.set_scroll_top(sc.scroll_height());
                    }
                } else {
                    at_end.set(false);
                    page.set(pages().saturating_sub(1));
                }
                true
            }
            Some("zoom_in") => {
                if strip {
                    change_speed(1)
                } else {
                    zoom_at(zoom.get_untracked() * 1.25, None)
                };
                true
            }
            Some("zoom_out") => {
                if strip {
                    change_speed(-1)
                } else {
                    zoom_at(zoom.get_untracked() / 1.25, None)
                };
                true
            }
            Some("reset_zoom") if !strip => {
                reset_zoom();
                true
            }
            Some("autoscroll") if strip => {
                toggle_scroll();
                true
            }
            Some("chapters") => {
                panel.update(|v| *v = !*v);
                true
            }
            Some("prev_chapter") if has_prev => {
                open_index(index - 1);
                true
            }
            Some("next_chapter") if has_next => {
                open_index(index + 1);
                true
            }
            Some("toggle_bar") if on_page => {
                pin_bar(!bar.get_untracked());
                true
            }
            Some("fullscreen") => {
                toggle_fullscreen();
                true
            }
            Some("reading_mode") => {
                cycle_mode();
                true
            }
            Some("shift_pairs") if mode.get_untracked() == ReaderMode::Double => {
                toggle_pairs();
                true
            }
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
    let record_dims = move |i: usize, ev: &leptos::ev::Event| {
        if !dims.get_untracked().contains_key(&i) {
            let img = event_target::<web_sys::HtmlImageElement>(ev);
            dims.update(|d| {
                d.insert(i, (img.natural_width(), img.natural_height()));
            });
        }
    };
    let on_paged_wheel = move |e: web_sys::WheelEvent| {
        if e.ctrl_key() {
            e.prevent_default();
            let factor = (1.0 - e.delta_y() * 0.002).clamp(0.5, 1.5);
            zoom_at(
                zoom.get_untracked() * factor,
                Some((f64::from(e.client_x()), f64::from(e.client_y()))),
            );
        } else if zoom.get_untracked() > 1.0 {
            e.prevent_default();
            let (px, py) = pan.get_untracked();
            pan.set(clamp_pan(
                (px - e.delta_x(), py - e.delta_y()),
                zoom.get_untracked(),
            ));
        }
    };
    let end_drag = move |_: web_sys::PointerEvent| {
        drag.set_value(None);
        dragging.set(false);
    };
    let transform = move || {
        let (px, py) = pan.get();
        let z = zoom.get();
        let ease = if dragging.get() {
            "none"
        } else {
            "transform 120ms ease-out"
        };
        format!(
            "transform: translate({px}px, {py}px) scale({z}); transition: {ease}; transform-origin: center"
        )
    };

    let title = state.title.clone();
    let chapter_label = format!(
        "{}{}",
        tf("reader.ch_n", &[&fmt_num(number)]),
        chapter
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .map(|t| format!(" · {t}"))
            .unwrap_or_default()
    );
    let chapter_end = move || {
        view! {
            <ChapterEnd
                has_next=has_next
                next_label=next_label.clone()
                active=Signal::derive(move || at_end.get())
                auto=Signal::derive(move || prefs.get().auto_next)
                on_next=Callback::new(move |_| open_index(index + 1))
            />
        }
    };

    view! {
        <div class="relative h-full w-full" on:mousemove=move |e| if e.client_y() < 90 && !autoscroll.get_untracked() { poke_bar() }>
            <div class=move || if bar.get() { "absolute inset-x-0 top-0 z-20 flex items-center gap-3 bg-gradient-to-b from-black/80 to-transparent px-5 pt-4 pb-8 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 top-0 z-20 flex items-center gap-3 px-5 pt-4 pb-8 opacity-0 transition-opacity duration-150" }>
                <button class="grid h-9 w-9 place-items-center rounded-full bg-white/10 text-white hover:bg-white/20" title=t("reader.back_esc") on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
                    <Icon name="back" class="h-4 w-4"/>
                </button>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium text-white">{title}</p>
                    <p class="truncate text-xs text-white/60">{chapter_label}</p>
                </div>
                <select class="h-9 rounded-lg bg-white/10 px-2 text-sm text-white focus:outline-none" on:change=move |e| {
                    let mut p = prefs.get_untracked();
                    p.mode = match event_target_value(&e).as_str() { "double" => ReaderMode::Double, "strip" => ReaderMode::Strip, _ => ReaderMode::Paged };
                    stop_scroll();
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
                <button class=move || if panel.get() { CHROME_BTN_ON } else { CHROME_BTN } title=move || app_settings.titled(t("reader.chapters"), ShortcutGroup::Reader, "chapters") on:click=move |_| panel.update(|v| *v = !*v)>
                    <Icon name="list" class="h-4 w-4"/>
                </button>
                <div class="relative">
                    <button class=move || if menu.get() { CHROME_BTN_ON } else { CHROME_BTN } title=t("reader.settings") on:click=move |_| menu.update(|v| *v = !*v)>
                        <Icon name="settings" class="h-4 w-4"/>
                    </button>
                    <Show when=move || menu.get()>
                        <ReaderMenu prefs=prefs save=Callback::new(save_prefs)/>
                    </Show>
                </div>
                <button class=CHROME_BTN title=move || app_settings.titled(t("novel.fullscreen"), ShortcutGroup::Reader, "fullscreen") on:click=move |_| toggle_fullscreen()>
                    {move || if fullscreen.get() { view! { <Icon name="minimize" class="h-4 w-4"/> } } else { view! { <Icon name="fullscreen" class="h-4 w-4"/> } }}
                </button>
            </div>

            {move || match data.get() {
                None => view! { <div class="grid h-full place-items-center"><Spinner class="h-8 w-8"/></div> }.into_any(),
                Some(Err(e)) => view! { <div class="grid h-full place-items-center"><ErrorBox message=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
                Some(Ok(c)) => {
                    let c2 = c.clone();
                    let chapter_end = chapter_end.clone();
                    match mode.get() {
                        ReaderMode::Strip => view! {
                            <div node_ref=scroller class="h-full overflow-y-auto" on:scroll=on_strip_scroll on:wheel=move |_| interrupt() on:pointerdown=move |_| interrupt() on:click=move |_| poke_bar()>
                                <div node_ref=strip class="flex flex-col pb-24">
                                    {(0..c.pages).map(|i| view! {
                                        <img src=url(&c, i) loading="lazy" class=img_class style="min-height:200px" style:filter=move || prefs.get().image_filter() on:load=move |e| { record_dims(i, &e); on_strip_load(i, e) }/>
                                    }).collect_view()}
                                    {chapter_end()}
                                </div>
                            </div>
                        }.into_any(),
                        mode => view! {
                            <div class={move || if zoom.get() > 1.0 { "flex h-full w-full overflow-hidden" } else { "flex h-full w-full overflow-auto" }}>
                                <div node_ref=paged_box class="relative m-auto flex h-full min-h-0 w-full items-center justify-center" on:wheel=on_paged_wheel>
                                    {move || if at_end.get() {
                                        chapter_end().into_any()
                                    } else {
                                        let p = page.get();
                                        let group = if mode == ReaderMode::Double { groups().get(group_of(p)).cloned().unwrap_or(vec![p]) } else { vec![p] };
                                        let c = c2.clone();
                                        view! {
                                            <div style=transform class=move || if rtl() { "flex h-full max-h-full w-full flex-row-reverse items-center justify-center will-change-transform" } else { "flex h-full max-h-full w-full items-center justify-center will-change-transform" }>
                                                {group.into_iter().map(|i| view! {
                                                    <img src=url(&c, i) class=img_class style:filter=move || prefs.get().image_filter() on:load=move |e| record_dims(i, &e) draggable="false"/>
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }}
                                    {move || if zoom.get() > 1.0 {
                                        view! {
                                            <div
                                                class=move || if dragging.get() { "absolute inset-0 z-10 cursor-grabbing touch-none" } else { "absolute inset-0 z-10 cursor-grab touch-none" }
                                                on:pointerdown=move |e| {
                                                    e.prevent_default();
                                                    let (px, py) = pan.get_untracked();
                                                    drag.set_value(Some((f64::from(e.client_x()), f64::from(e.client_y()), px, py)));
                                                    dragging.set(true);
                                                    let _ = event_target::<web_sys::Element>(&e).set_pointer_capture(e.pointer_id());
                                                }
                                                on:pointermove=move |e| {
                                                    if let Some((sx, sy, px, py)) = drag.get_value() {
                                                        pan.set(clamp_pan((px + f64::from(e.client_x()) - sx, py + f64::from(e.client_y()) - sy), zoom.get_untracked()));
                                                    }
                                                }
                                                on:pointerup=end_drag
                                                on:pointercancel=end_drag
                                                on:dblclick=move |_| reset_zoom()
                                            ></div>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <button class="absolute inset-y-0 left-0 w-1/3 cursor-w-resize focus:outline-none" aria-label=t("reader.left") on:click=move |_| go_left()></button>
                                            <button class="absolute inset-y-0 left-1/3 w-1/3 focus:outline-none" aria-label=t("reader.menu") title=t("reader.dblclick_zoom")
                                                on:click=move |_| poke_bar()
                                                on:dblclick=move |e| zoom_at(2.0, Some((f64::from(e.client_x()), f64::from(e.client_y()))))></button>
                                            <button class="absolute inset-y-0 right-0 w-1/3 cursor-e-resize focus:outline-none" aria-label=t("reader.right") on:click=move |_| go_right()></button>
                                        }.into_any()
                                    }}
                                </div>
                            </div>
                        }.into_any(),
                    }
                }
            }}

            <Show when=move || panel.get()>
                <div class="animate-fade-in absolute inset-y-0 right-0 z-30 flex w-80 max-w-[85vw] flex-col bg-[#111113]/95 text-white shadow-2xl backdrop-blur-md">
                    <div class="flex items-center justify-between gap-3 px-4 pt-4 pb-3">
                        <div>
                            <p class="text-sm font-semibold">{t("details.chapters")}</p>
                            <p class="text-xs text-white/50">{tf("novel.chapter_of", &[&(index + 1).to_string(), &chapters.with_value(|l| l.len()).to_string()])}</p>
                        </div>
                        <button class="grid h-8 w-8 place-items-center rounded-full text-white/60 hover:bg-white/10 hover:text-white" title=t("action.close") aria-label=t("reader.close_list") on:click=move |_| panel.set(false)>
                            <Icon name="x" class="h-4 w-4"/>
                        </button>
                    </div>
                    <div node_ref=panel_list class="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
                        {move || {
                            let read_upto = progress.get().flatten().unwrap_or(-1.0);
                            chapters.with_value(|list| list.iter().enumerate().rev().map(|(i, c)| {
                                let current = i == index;
                                let read = c.number <= read_upto;
                                let label = c.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| tf("reader.chapter_n", &[&fmt_num(c.number)]));
                                let class = if current {
                                    "flex w-full items-center gap-3 rounded-lg bg-accent/25 px-3 py-2 text-left text-sm text-white"
                                } else if read {
                                    "flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm text-white/40 hover:bg-white/10"
                                } else {
                                    "flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm text-white/85 hover:bg-white/10"
                                };
                                view! {
                                    <button class=class data-current=current.then_some("") on:click=move |_| { if i != index { open_index(i) } else { panel.set(false) } }>
                                        <span class="w-12 shrink-0 tabular-nums text-xs opacity-70">{fmt_num(c.number)}</span>
                                        <span class="min-w-0 flex-1 truncate">{label}</span>
                                        {read.then(|| view! { <Icon name="check" class="h-3.5 w-3.5 shrink-0 opacity-60"/> })}
                                    </button>
                                }
                            }).collect_view())
                        }}
                    </div>
                </div>
            </Show>

            <div class=move || if bar.get() || autoscroll.get() { "pointer-events-none absolute inset-x-0 bottom-0 z-20 flex justify-center pb-5 transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 bottom-0 z-20 flex justify-center pb-5 opacity-0 transition-opacity duration-150" }>
                <div class=move || if bar.get() { "pointer-events-auto flex items-center gap-3 rounded-pill bg-black/60 px-4 py-2 text-xs text-white/80 backdrop-blur-md" } else { "pointer-events-auto flex items-center gap-3 rounded-pill bg-black/40 px-3 py-1.5 text-xs text-white/70 backdrop-blur-md" }>
                    <Show when=move || bar.get()>
                        <button class="disabled:opacity-30" disabled=!has_prev title=t("reader.prev_chapter") on:click=move |_| open_index(index - 1)><Icon name="left" class="h-4 w-4"/></button>
                        <span class="tabular-nums">{move || format!("{} / {}", (page.get() + 1).min(pages().max(1)), pages())}</span>
                        <input type="range" min="0" max=move || pages().saturating_sub(1).to_string() class="w-48 accent-white"
                            prop:value=move || page.get().to_string()
                            on:input=move |e| {
                                if let Ok(p) = event_target_value(&e).parse::<usize>() {
                                    at_end.set(false);
                                    page.set(p);
                                    if strip_mode()
                                        && let Some(el) = strip.get_untracked()
                                        && let Some(child) = el.children().item(p as u32)
                                    {
                                        interrupt();
                                        child.scroll_into_view();
                                    }
                                }
                            }/>
                        <button class="disabled:opacity-30" disabled=!has_next title=t("reader.next_chapter") on:click=move |_| open_index(index + 1)><Icon name="right" class="h-4 w-4"/></button>
                    </Show>
                    <Show when=move || prefs.get().mode == ReaderMode::Strip>
                        <span class=move || if bar.get() { "h-4 w-px bg-white/20" } else { "hidden" }></span>
                        <button class="flex items-center gap-1.5 hover:text-white" title=move || app_settings.titled(t("reader.autoscroll"), ShortcutGroup::Reader, "autoscroll") on:click=move |_| toggle_scroll()>
                            {move || if autoscroll.get() { view! { <Icon name="pause" class="h-3.5 w-3.5"/> }.into_any() } else { view! { <Icon name="scroll" class="h-4 w-4"/> }.into_any() }}
                            <span>{move || if autoscroll.get() { t("reader.scrolling") } else { t("reader.autoscroll") }}</span>
                        </button>
                        <button class="grid h-5 w-5 place-items-center rounded-full hover:bg-white/10" title=t("reader.slower") on:click=move |_| change_speed(-1)><Icon name="minus" class="h-3 w-3"/></button>
                        <span class="w-4 text-center tabular-nums">{move || prefs.get().scroll_speed}</span>
                        <button class="grid h-5 w-5 place-items-center rounded-full hover:bg-white/10" title=t("reader.faster") on:click=move |_| change_speed(1)><Icon name="plus" class="h-3 w-3"/></button>
                    </Show>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ReaderMenu(prefs: RwSignal<ReaderPrefs>, save: Callback<ReaderPrefs>) -> impl IntoView {
    let shortcuts: [(&str, &str); 11] = [
        ("← → / A D", t("reader.sc_turn")),
        ("Space / PgUp PgDn", t("reader.sc_page")),
        ("↑ ↓", t("reader.sc_strip")),
        ("P", t("reader.autoscroll")),
        ("+ −", t("reader.sc_zoom")),
        (t("reader.double_click"), t("reader.sc_zoom_point")),
        ("[ ]", t("reader.sc_chapters")),
        ("C", t("reader.sc_list")),
        ("M · F · Tab", t("reader.sc_misc")),
        ("O", t("reader.shift_pairs")),
        ("Esc", t("novel.back")),
    ];
    view! {
        <div class="animate-fade-in absolute top-11 right-0 z-30 w-72 rounded-2xl bg-[#111113]/95 p-4 text-sm text-white shadow-2xl ring-1 ring-white/10 backdrop-blur-md">
            <label class="flex cursor-pointer items-center justify-between gap-3">
                <span>
                    <span class="block">{t("reader.auto_next")}</span>
                    <span class="block text-xs text-white/50">{t("reader.auto_next_hint")}</span>
                </span>
                <input type="checkbox" class="h-4 w-4 accent-[var(--accent-9)]" prop:checked=move || prefs.get().auto_next on:change=move |e| {
                    let mut p = prefs.get_untracked();
                    p.auto_next = event_target_checked(&e);
                    save.run(p);
                }/>
            </label>
            <Show when=move || prefs.get().mode == ReaderMode::Double>
                <label class="mt-4 flex cursor-pointer items-center justify-between gap-3">
                    <span>
                        <span class="block">{t("reader.shift_pairs")}</span>
                        <span class="block text-xs text-white/50">{t("reader.shift_pairs_hint")}</span>
                    </span>
                    <input type="checkbox" class="h-4 w-4 accent-[var(--accent-9)]" prop:checked=move || prefs.get().shift_pairs on:change=move |e| {
                        let mut p = prefs.get_untracked();
                        p.shift_pairs = event_target_checked(&e);
                        save.run(p);
                    }/>
                </label>
            </Show>
            <div class="mt-4">
                <div class="flex items-center justify-between text-xs text-white/60">
                    <span>{t("reader.speed")}</span>
                    <span class="tabular-nums">{move || prefs.get().scroll_speed}" / 10"</span>
                </div>
                <input type="range" min="1" max="10" class="mt-1 w-full accent-white" prop:value=move || prefs.get().scroll_speed.to_string()
                    on:change=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<u8>() {
                            let mut p = prefs.get_untracked();
                            p.scroll_speed = v.clamp(1, 10);
                            save.run(p);
                        }
                    }/>
            </div>
            <div class="mt-4">
                <div class="flex items-center justify-between text-xs text-white/60">
                    <span>{t("reader.brightness")}</span>
                    <span class="tabular-nums">{move || format!("{}%", prefs.get().brightness)}</span>
                </div>
                <input type="range" min="30" max="100" step="5" class="mt-1 w-full accent-white" prop:value=move || prefs.get().brightness.to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<u8>() {
                            let mut p = prefs.get_untracked();
                            p.brightness = v.clamp(30, 100);
                            prefs.set(p);
                        }
                    }
                    on:change=move |_| save.run(prefs.get_untracked())/>
            </div>
            <div class="mt-4">
                <p class="text-xs text-white/60">{t("reader.tone")}</p>
                <div class="mt-1.5 grid grid-cols-4 gap-1 rounded-xl bg-white/5 p-1">
                    {[(ReaderTone::Normal, t("reader.tone_normal")), (ReaderTone::Sepia, t("reader.tone_sepia")), (ReaderTone::Grayscale, t("reader.tone_gray")), (ReaderTone::Invert, t("reader.tone_invert"))].into_iter().map(|(tone, label)| view! {
                        <button
                            class=move || if prefs.get().tone == tone { "rounded-lg bg-white/15 px-1 py-1.5 text-xs text-white" } else { "rounded-lg px-1 py-1.5 text-xs text-white/60 hover:bg-white/10 hover:text-white" }
                            aria-pressed=move || (prefs.get().tone == tone).to_string()
                            on:click=move |_| {
                                let mut p = prefs.get_untracked();
                                p.tone = tone;
                                save.run(p);
                            }
                        >{label}</button>
                    }).collect_view()}
                </div>
            </div>
            <div class="mt-4 border-t border-white/10 pt-3">
                <p class="mb-2 text-xs font-semibold uppercase tracking-wider text-white/40">{t("reader.shortcuts")}</p>
                <div class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
                    {shortcuts.into_iter().map(|(k, v)| view! {
                        <kbd class="whitespace-nowrap font-sans text-white/80">{k}</kbd>
                        <span class="text-white/50">{v}</span>
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}

#[component]
fn ChapterEnd(
    has_next: bool,
    next_label: Option<String>,
    active: Signal<bool>,
    auto: Signal<bool>,
    on_next: Callback<()>,
) -> impl IntoView {
    let remaining = RwSignal::new(None::<u32>);
    let cancelled = RwSignal::new(false);
    let timer = StoredValue::new(None::<IntervalHandle>);
    let stop = move || {
        if let Some(Some(h)) = timer.try_get_value() {
            h.clear();
        }
        timer.try_set_value(None);
        remaining.try_set(None);
    };
    Effect::new(move |_| {
        let on = has_next && auto.get() && active.get() && !cancelled.get();
        stop();
        if !on {
            return;
        }
        remaining.set(Some(3));
        let tick = move || {
            let left = remaining
                .try_get_untracked()
                .flatten()
                .unwrap_or(0)
                .saturating_sub(1);
            if left == 0 {
                stop();
                on_next.run(());
            } else {
                remaining.try_set(Some(left));
            }
        };
        if let Ok(h) = set_interval_with_handle(tick, Duration::from_secs(1)) {
            timer.set_value(Some(h));
        }
    });
    Effect::new(move |_| {
        if !active.get() {
            cancelled.set(false);
        }
    });
    on_cleanup(stop);
    view! {
        <div class="flex min-h-[50vh] w-full flex-col items-center justify-center gap-4 text-center">
            <p class="text-sm text-white/60">{t("reader.end")}</p>
            {if has_next {
                view! {
                    <button class="rounded-pill bg-accent px-5 py-2 text-sm font-semibold text-white hover:bg-accent-hi" on:click=move |_| on_next.run(())>
                        {t("reader.next_chapter")}
                        {next_label.map(|l| format!(" · {l}"))}
                    </button>
                    {move || remaining.get().map(|n| view! {
                        <p class="flex items-center gap-2 text-xs text-white/50">
                            {tf("reader.opening_in", &[&n.to_string()])}
                            <button class="text-white/70 underline hover:text-white" on:click=move |_| cancelled.set(true)>{t("action.cancel")}</button>
                        </p>
                    })}
                }.into_any()
            } else {
                view! { <p class="text-xs text-white/40">{t("reader.caught_up")}</p> }.into_any()
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_pages() {
        let none = HashMap::new();
        assert_eq!(spreads(5, &none, false), [vec![0], vec![1, 2], vec![3, 4]]);
        assert_eq!(spreads(5, &none, true), [vec![0, 1], vec![2, 3], vec![4]]);
        // A wide page is a spread of its own, and pairs start over after it.
        let wide = HashMap::from([(1, (2000, 1400))]);
        assert_eq!(
            spreads(5, &wide, true),
            [vec![0], vec![1], vec![2, 3], vec![4]]
        );
        assert!(spreads(0, &none, true).is_empty());
    }
}
