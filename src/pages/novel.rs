use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use yomimi_core::{BookInfo, BookTocEntry, NovelPrefs, NovelTheme};

use crate::app::{AppSettings, ReaderCtx, ReaderState};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{ErrorBox, Spinner};
use crate::i18n::{t, tf};
use crate::ipc;
use crate::pages::read_aloud::{self, Aloud, AloudBar};
use crate::pages::settings::update_settings;
use crate::util::fmt_num;

const BTN: &str = "grid h-9 w-9 place-items-center rounded-full transition-colors duration-150";
const STYLE: &str = r#"
.novel-body { font-family: var(--novel-font); font-size: var(--novel-size); line-height: var(--novel-line); overflow-wrap: break-word; hyphens: auto; }
.novel-body p { margin: 0 0 1em; text-align: start; }
.novel-body h1, .novel-body h2, .novel-body h3, .novel-body h4 { font-weight: 650; line-height: 1.3; margin: 1.6em 0 0.8em; }
.novel-body h1 { font-size: 1.6em; } .novel-body h2 { font-size: 1.35em; } .novel-body h3 { font-size: 1.15em; }
.novel-body img { display: block; max-width: 100%; max-height: 85vh; height: auto; margin: 1.5em auto; border-radius: 6px; }
.novel-body blockquote { margin: 1em 0; padding-left: 1em; border-left: 3px solid var(--novel-rule); opacity: 0.9; }
.novel-body hr { border: 0; border-top: 1px solid var(--novel-rule); margin: 2em 20%; }
.novel-body ul, .novel-body ol { margin: 0 0 1em 1.4em; } .novel-body ul { list-style: disc; } .novel-body ol { list-style: decimal; }
.novel-body table { border-collapse: collapse; margin: 1em 0; } .novel-body td, .novel-body th { border: 1px solid var(--novel-rule); padding: 0.3em 0.6em; }
.novel-body rt { font-size: 0.55em; }
.novel-body .novel-link { color: var(--novel-link); text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
.novel-body pre { white-space: pre-wrap; font-family: ui-monospace, monospace; font-size: 0.85em; }
.novel-body .novel-speaking { background: rgba(110,140,255,0.28); }
::highlight(yomimi-speech) { background-color: rgba(110,140,255,0.28); }
"#;

pub fn is_book(s: &ReaderState) -> bool {
    s.source_id == "local"
        && s.chapters
            .get(s.index)
            .is_some_and(|c| c.id.to_ascii_lowercase().ends_with(".epub"))
}

struct Palette {
    bg: &'static str,
    text: &'static str,
    muted: &'static str,
    rule: &'static str,
    link: &'static str,
    chrome: &'static str,
    button: &'static str,
}

fn palette(theme: NovelTheme) -> Palette {
    match theme {
        NovelTheme::Dark => Palette {
            bg: "#141417",
            text: "#dcdce0",
            muted: "#8b8b93",
            rule: "#33333a",
            link: "#9eb1ff",
            chrome: "rgba(20,20,23,0.92)",
            button: "rgba(255,255,255,0.08)",
        },
        NovelTheme::Black => Palette {
            bg: "#000000",
            text: "#c9c9ce",
            muted: "#77777f",
            rule: "#26262b",
            link: "#9eb1ff",
            chrome: "rgba(0,0,0,0.92)",
            button: "rgba(255,255,255,0.08)",
        },
        NovelTheme::Sepia => Palette {
            bg: "#f4ecd8",
            text: "#4a3b2a",
            muted: "#8a7558",
            rule: "#dccfb1",
            link: "#7a4b12",
            chrome: "rgba(244,236,216,0.94)",
            button: "rgba(74,59,42,0.08)",
        },
        NovelTheme::Light => Palette {
            bg: "#fbfbfa",
            text: "#1f1f23",
            muted: "#71717a",
            rule: "#e4e4e7",
            link: "#3e63dd",
            chrome: "rgba(251,251,250,0.94)",
            button: "rgba(0,0,0,0.06)",
        },
    }
}

#[derive(Clone)]
enum Restore {
    Top,
    End,
    Offset(f64),
    Anchor(String),
}

/// An online chapter's position is saved as a page out of this many, the last one meaning read.
const PARTS: f64 = 100.0;

type PrefsChange = Box<dyn FnOnce(&mut NovelPrefs)>;

#[component]
pub fn BookGate(state: ReaderState, fallback: Callback<ReaderState, AnyView>) -> impl IntoView {
    let path = state.chapters[state.index].id.clone();
    let info = LocalResource::new(move || {
        let path = path.clone();
        async move { ipc::open_book(&path).await }
    });
    let state = StoredValue::new(state);
    view! {
        {move || match info.get() {
            None => view! { <div class="grid h-full place-items-center"><Spinner class="h-8 w-8"/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="grid h-full place-items-center"><ErrorBox message=e retry=Callback::new(move |_| info.refetch())/></div> }.into_any(),
            Some(Ok(b)) if b.fixed_layout => fallback.run(state.get_value()),
            Some(Ok(b)) => view! { <NovelView state=state.get_value() book=Some(b)/> }.into_any(),
        }}
    }
}

/// Shows a book, or the chapters of an online novel when there's no book.
#[component]
pub fn NovelView(state: ReaderState, book: Option<BookInfo>) -> impl IntoView {
    let ctx = expect_context::<ReaderCtx>().0;
    let settings = expect_context::<AppSettings>().0;
    let prefs = Signal::derive(move || {
        settings.with(|s| s.as_ref().map(|s| s.novel.clone()).unwrap_or_default())
    });
    let save = move |f: PrefsChange| update_settings(move |s| f(&mut s.novel));

    let media_id = state.media_id;
    let file = state.chapters[state.index].clone();
    let path = StoredValue::new(file.id.clone());
    let series = state.title.clone();
    let online = book.is_none();
    let source = StoredValue::new(state.source_id.clone());
    let online_chapters = StoredValue::new(if online {
        state.chapters.clone()
    } else {
        vec![]
    });
    // The next volume. An online novel is one long list of chapters instead.
    let next_file = (!online)
        .then_some(state.index + 1)
        .filter(|&i| i < state.chapters.len());
    let total = book
        .as_ref()
        .map_or(state.chapters.len(), |b| b.chapters)
        .max(1);
    let key = StoredValue::new(book.as_ref().map(|b| b.key.clone()).unwrap_or_default());
    let toc = StoredValue::new(match &book {
        Some(b) => b.toc.clone(),
        None => state
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let n = tf("details.ch_n", &[&fmt_num(c.number)]);
                let title = c
                    .title
                    .as_ref()
                    .filter(|t| !t.is_empty())
                    .map_or(n.clone(), |t| format!("{n} · {t}"));
                BookTocEntry {
                    title,
                    chapter: i,
                    depth: 0,
                    anchor: None,
                }
            })
            .collect(),
    });
    let book_title = match &book {
        Some(b) => b
            .title
            .clone()
            .or_else(|| file.title.clone())
            .unwrap_or_default(),
        None => series.clone(),
    };
    let language = match &book {
        Some(b) => b.language.clone(),
        None => file.language.clone(),
    }
    .unwrap_or_default();
    let number_of = move |ch: usize| {
        online_chapters.with_value(|c| c.get(ch).map_or(file.number, |c| c.number))
    };

    let (first, from) = match &book {
        Some(b) => b.position.map_or((0, 0.0), |p| (p.chapter, p.offset)),
        None => (
            state.index,
            (state.start_page.unwrap_or(0.0) / (PARTS - 1.0)).clamp(0.0, 1.0),
        ),
    };
    let chapter = RwSignal::new(first.min(total - 1));
    let restore = StoredValue::new(if from > 0.0 {
        Restore::Offset(from)
    } else {
        Restore::Top
    });
    let offset = RwSignal::new(from);
    // The chapter whose text is on screen, in place. Until then, scrolling comes from the page changing.
    let shown = StoredValue::new(None::<usize>);
    let finished = StoredValue::new(None::<usize>);
    let bar = RwSignal::new(true);
    let bar_timer = StoredValue::new(0u32);
    let save_timer = StoredValue::new(0u32);
    let panel = RwSignal::new(false);
    let menu = RwSignal::new(false);
    let fullscreen = expect_context::<crate::pages::reader::ReaderFullscreen>().0;
    let scroller = NodeRef::<html::Div>::new();
    let toc_list = NodeRef::<html::Nav>::new();

    let html = LocalResource::new(move || {
        let ch = chapter.get();
        async move {
            match online_chapters.with_value(|c| c.get(ch).cloned()) {
                Some(c) => ipc::chapter_text(media_id, &source.get_value(), &c).await,
                None => ipc::book_chapter(&key.get_value(), ch).await,
            }
        }
    });

    let toc_pos = RwSignal::new(None::<usize>);
    let locate = move || {
        let Some(el) = scroller.get_untracked() else {
            return;
        };
        let ch = chapter.get_untracked();
        let line = el.get_bounding_client_rect().top() + 110.0;
        let found = toc.with_value(|entries| {
            let mut best = entries.iter().rposition(|e| e.chapter < ch);
            let mut first_here = None;
            for (i, e) in entries.iter().enumerate().filter(|(_, e)| e.chapter == ch) {
                first_here.get_or_insert(i);
                let above = match &e.anchor {
                    None => true,
                    Some(a) => document()
                        .get_element_by_id(a)
                        .filter(|n| el.contains(Some(n)))
                        .is_some_and(|n| n.get_bounding_client_rect().top() <= line),
                };
                if above {
                    best = Some(i);
                }
            }
            best.or(first_here)
        });
        if toc_pos.get_untracked() != found {
            toc_pos.set(found);
        }
    };
    let current_toc = move || {
        let ch = chapter.get();
        toc_pos
            .get()
            .and_then(|i| toc.with_value(|t| t.get(i).map(|e| e.title.clone())))
            .unwrap_or_else(|| tf("novel.section", &[&(ch + 1).to_string()]))
    };

    let report = move |ch: usize, end: bool| {
        let Some(m) = media_id else { return };
        let number = number_of(ch);
        let (page, pages) = match (online, end) {
            (true, true) => (PARTS - 1.0, PARTS as usize),
            (true, false) => (
                (offset.get_untracked() * (PARTS - 1.0)).min(PARTS - 2.0),
                PARTS as usize,
            ),
            (false, true) => (total as f64, total + 1),
            (false, false) => (ch as f64, total + 1),
        };
        leptos::task::spawn_local(async move {
            let _ = ipc::reader_progress(m, number, page, pages).await;
            let _ = if online {
                ipc::presence_reading(m, number, page as usize + 1, pages).await
            } else {
                ipc::presence_reading(m, number, ch + 1, total).await
            };
        });
    };
    // Reaching the end marks an online chapter read, and a book when it's the last chapter.
    let reached_end = move |ch: usize| {
        // A chapter that didn't load wasn't read.
        if shown.get_value() == Some(ch)
            && (online || ch + 1 == total)
            && finished.get_value() != Some(ch)
        {
            finished.set_value(Some(ch));
            report(ch, true);
        }
    };

    let poke_bar = move || {
        bar.set(true);
        let n = bar_timer.get_value() + 1;
        bar_timer.set_value(n);
        set_timeout(
            move || {
                if bar_timer.try_get_value() == Some(n)
                    && !menu.get_untracked()
                    && !panel.get_untracked()
                {
                    bar.try_set(false);
                }
            },
            Duration::from_millis(2500),
        );
    };

    let toast = toasts();
    let aloud = RwSignal::new(Aloud::Off);
    // Set when the voice reaches the end of a chapter.
    let chapter_read = RwSignal::new(0u32);
    let lang = StoredValue::new(language.clone());
    // Browsers only start loading their voices when asked for them.
    read_aloud::has_voices();
    let on_speech =
        StoredValue::new_local(Closure::<dyn Fn(String)>::new(
            move |event: String| match event.as_str() {
                "end" => chapter_read.update(|n| *n += 1),
                "paused" => aloud.set(Aloud::Paused),
                _ => {
                    read_aloud::stop();
                    aloud.set(Aloud::Off);
                    toast.error(t("novel.aloud_failed"));
                }
            },
        ));
    let speak_from_here = move || {
        if let Some(el) = scroller.get_untracked() {
            let rate = prefs.with_untracked(|p| p.speech_rate);
            on_speech.with_value(|cb| read_aloud::start(&el, &lang.get_value(), rate, cb));
        }
    };
    // After a jump, the voice goes on from the new place.
    let follow_jump = move || match aloud.get_untracked() {
        Aloud::Playing => speak_from_here(),
        Aloud::Paused => read_aloud::stop(),
        Aloud::Off => {}
    };
    let stop_aloud = move || {
        read_aloud::stop();
        aloud.set(Aloud::Off);
    };
    let toggle_aloud = move || match aloud.get_untracked() {
        Aloud::Playing => {
            read_aloud::pause();
            aloud.set(Aloud::Paused);
        }
        Aloud::Paused => {
            aloud.set(Aloud::Playing);
            if !read_aloud::resume() {
                speak_from_here();
            }
        }
        Aloud::Off if read_aloud::has_voices() => {
            aloud.set(Aloud::Playing);
            speak_from_here();
        }
        Aloud::Off => leptos::task::spawn_local(async move {
            let found = read_aloud::wait_voices().await;
            // The book may have been closed, or the button clicked again.
            if aloud.try_get_untracked() != Some(Aloud::Off) {
                return;
            }
            if found {
                aloud.set(Aloud::Playing);
                speak_from_here();
            } else {
                toast.error(t("novel.aloud_missing"));
            }
        }),
    };
    on_cleanup(read_aloud::stop);

    let go_to = move |ch: usize, how: Restore| {
        if ch >= total {
            return;
        }
        restore.set_value(how.clone());
        if ch == chapter.get_untracked() {
            apply_restore(scroller, how);
            locate();
            follow_jump();
        } else {
            read_aloud::stop();
            shown.set_value(None);
            offset.set(0.0);
            chapter.set(ch);
        }
    };

    Effect::new(move |_| {
        if chapter_read.get() == 0 {
            return;
        }
        let ch = chapter.get_untracked();
        reached_end(ch);
        if ch + 1 < total {
            go_to(ch + 1, Restore::Top);
        } else {
            stop_aloud();
        }
    });

    Effect::new(move |_| {
        if let Some(Ok(_)) = html.get() {
            let how = restore.get_value();
            let ch = chapter.get_untracked();
            request_animation_frame(move || {
                apply_restore(scroller, how);
                locate();
                follow_jump();
                shown.set_value(Some(ch));
            });
            restore.set_value(Restore::Top);
            report(ch, false);
            if let Some(el) = scroller.get_untracked() {
                let _ = el.focus();
            }
        }
    });

    Effect::new(move |_| {
        if panel.get() {
            request_animation_frame(move || {
                if let Some(nav) = toc_list.get_untracked()
                    && let Ok(Some(cur)) = nav.query_selector("[aria-current='true']")
                {
                    let opts = web_sys::ScrollIntoViewOptions::new();
                    opts.set_block(web_sys::ScrollLogicalPosition::Center);
                    cur.scroll_into_view_with_scroll_into_view_options(&opts);
                }
            });
        }
    });

    let on_scroll = move |_| {
        let Some(el) = scroller.get_untracked() else {
            return;
        };
        let ch = chapter.get_untracked();
        if shown.get_value() != Some(ch) {
            return;
        }
        let room = (el.scroll_height() - el.client_height()).max(1) as f64;
        let o = (el.scroll_top() as f64 / room).clamp(0.0, 1.0);
        offset.set(o);
        locate();
        if o > 0.98 {
            reached_end(ch);
        }
        let n = save_timer.get_value() + 1;
        save_timer.set_value(n);
        set_timeout(
            move || {
                if save_timer.try_get_value() == Some(n) {
                    if online {
                        if finished.get_value() != Some(ch) && chapter.get_untracked() == ch {
                            report(ch, false);
                        }
                        return;
                    }
                    leptos::task::spawn_local(async move {
                        let _ = ipc::set_book_position(&path.get_value(), ch, o).await;
                    });
                }
            },
            Duration::from_millis(700),
        );
    };

    let page = move |down: bool| {
        let Some(el) = scroller.get_untracked() else {
            return;
        };
        let step = (el.client_height() as f64 * 0.9) as i32;
        let top = el.scroll_top();
        let max = el.scroll_height() - el.client_height();
        if down {
            if top >= max - 2 {
                reached_end(chapter.get_untracked());
                go_to(chapter.get_untracked() + 1, Restore::Top);
            } else {
                let opts = web_sys::ScrollToOptions::new();
                opts.set_top(f64::from((top + step).min(max)));
                opts.set_behavior(web_sys::ScrollBehavior::Smooth);
                el.scroll_to_with_scroll_to_options(&opts);
            }
        } else if top <= 2 {
            if let Some(prev) = chapter.get_untracked().checked_sub(1) {
                go_to(prev, Restore::End);
            }
        } else {
            let opts = web_sys::ScrollToOptions::new();
            opts.set_top(f64::from((top - step).max(0)));
            opts.set_behavior(web_sys::ScrollBehavior::Smooth);
            el.scroll_to_with_scroll_to_options(&opts);
        }
    };

    let toggle_fullscreen = move || {
        let on = !fullscreen.get_untracked();
        fullscreen.set(on);
        leptos::task::spawn_local(async move {
            let _ = ipc::set_fullscreen(on).await;
        });
    };

    let open_next_file = move || {
        let Some(i) = next_file else { return };
        ctx.update(|s| {
            if let Some(s) = s {
                s.index = i;
                s.start_page = None;
            }
        });
    };

    let key_handle = window_event_listener(leptos::ev::keydown, move |e| {
        if e.ctrl_key() || e.meta_key() || e.alt_key() {
            return;
        }
        if let Some(t) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            && matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA")
        {
            return;
        }
        let handled = match e.key().as_str() {
            "ArrowRight" | "PageDown" | "d" | "D" => {
                page(true);
                true
            }
            " " if !e.shift_key() => {
                page(true);
                true
            }
            " " => {
                page(false);
                true
            }
            "ArrowLeft" | "PageUp" | "a" | "A" => {
                page(false);
                true
            }
            "]" => {
                go_to(chapter.get_untracked() + 1, Restore::Top);
                true
            }
            "[" => {
                if let Some(p) = chapter.get_untracked().checked_sub(1) {
                    go_to(p, Restore::Top);
                }
                true
            }
            "t" | "T" | "c" | "C" => {
                panel.update(|v| *v = !*v);
                true
            }
            "f" | "F" => {
                toggle_fullscreen();
                true
            }
            "Escape" if panel.get_untracked() || menu.get_untracked() => {
                panel.set(false);
                menu.set(false);
                true
            }
            "r" | "R" => {
                toggle_aloud();
                true
            }
            "Escape" if aloud.get_untracked() != Aloud::Off => {
                stop_aloud();
                true
            }
            "Escape" => {
                let _ = window().history().map(|h| h.back());
                true
            }
            _ => false,
        };
        if handled {
            e.prevent_default();
        }
    });
    on_cleanup(move || key_handle.remove());

    let on_click = move |e: leptos::ev::MouseEvent| {
        let Some(target) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(link)) = target.closest("[data-chapter],[data-anchor],[data-external]") else {
            menu.set(false);
            if bar.get_untracked() {
                bar.set(false)
            } else {
                poke_bar()
            }
            return;
        };
        e.prevent_default();
        if let Some(url) = link.get_attribute("data-external") {
            let _ = window().open_with_url_and_target(&url, "_blank");
            return;
        }
        let anchor = link.get_attribute("data-anchor");
        let ch = link
            .get_attribute("data-chapter")
            .and_then(|c| c.parse::<usize>().ok())
            .unwrap_or(chapter.get_untracked());
        go_to(ch, anchor.map(Restore::Anchor).unwrap_or(Restore::Top));
    };

    let colors = move || palette(prefs.get().theme);
    let root_style = move || {
        let p = prefs.get();
        let c = palette(p.theme);
        let font = if p.serif {
            "'Literata', 'Noto Serif', 'Noto Serif JP', Georgia, 'Times New Roman', serif"
        } else {
            "Inter, 'Noto Sans', 'Noto Sans JP', system-ui, sans-serif"
        };
        format!(
            "background:{};color:{};--novel-font:{font};--novel-size:{}px;--novel-line:{};--novel-rule:{};--novel-link:{};",
            c.bg, c.text, p.font_size, p.line_height, c.rule, c.link
        )
    };
    let chrome_style = move || {
        let c = colors();
        format!(
            "background:{};color:{};border-color:{};",
            c.chrome, c.text, c.rule
        )
    };
    let button_style = move || format!("background:{};", colors().button);
    let muted_style = move || format!("color:{};", colors().muted);
    // An online novel can still be growing, so its bar follows the chapter.
    let progress = move || {
        if online {
            offset.get() * 100.0
        } else {
            (chapter.get() as f64 + offset.get()) / total as f64 * 100.0
        }
        .clamp(0.0, 100.0)
    };

    let same_title = series.trim().eq_ignore_ascii_case(book_title.trim());
    let series_label = series.clone();
    let title_label = book_title.clone();

    view! {
        <div class="relative h-full w-full" style=root_style on:mousemove=move |e| if e.client_y() < 80 { poke_bar() }>
            <style>{STYLE}</style>
            <div
                class=move || if bar.get() { "absolute inset-x-0 top-0 z-20 flex items-center gap-3 border-b px-5 py-3 backdrop-blur transition-opacity duration-150" } else { "pointer-events-none absolute inset-x-0 top-0 z-20 flex items-center gap-3 border-b px-5 py-3 opacity-0 transition-opacity duration-150" }
                style=chrome_style
            >
                <button class=BTN style=button_style title=t("novel.back") aria-label=t("novel.back") on:click=move |_| { let _ = window().history().map(|h| h.back()); }>
                    <Icon name="back" class="h-4 w-4"/>
                </button>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium">{series_label}</p>
                    <p class="truncate text-xs" style=muted_style>{move || if same_title { current_toc() } else { format!("{title_label} · {}", current_toc()) }}</p>
                </div>
                <button
                    class=BTN
                    style=button_style
                    title=t("novel.aloud")
                    aria-label=t("novel.aloud")
                    aria-pressed=move || (aloud.get() != Aloud::Off).to_string()
                    on:click=move |_| if aloud.get_untracked() == Aloud::Off { toggle_aloud() } else { stop_aloud() }
                >
                    <Icon name="volume" class="h-4 w-4"/>
                </button>
                <button class=BTN style=button_style title=t("novel.contents") aria-label=t("novel.contents") aria-expanded=move || panel.get().to_string() on:click=move |_| { menu.set(false); panel.update(|v| *v = !*v) }>
                    <Icon name="list" class="h-4 w-4"/>
                </button>
                <div class="relative">
                    <button class=BTN style=button_style title=t("novel.text_settings") aria-label=t("novel.text_settings") aria-expanded=move || menu.get().to_string() on:click=move |_| { panel.set(false); menu.update(|v| *v = !*v) }>
                        <span class="text-sm font-semibold">"Aa"</span>
                    </button>
                    <Show when=move || menu.get()>
                        <TextMenu prefs=prefs save=Callback::new(save) chrome=Signal::derive(chrome_style) button=Signal::derive(button_style)/>
                    </Show>
                </div>
                <button class=BTN style=button_style title=t("novel.fullscreen") aria-label=t("novel.fullscreen") on:click=move |_| toggle_fullscreen()>
                    {move || if fullscreen.get() { view! { <Icon name="minimize" class="h-4 w-4"/> } } else { view! { <Icon name="fullscreen" class="h-4 w-4"/> } }}
                </button>
            </div>

            <Show when=move || panel.get()>
                <aside class="absolute inset-y-0 right-0 z-30 flex w-80 max-w-[85vw] flex-col border-l shadow-2xl animate-fade-in" style=chrome_style>
                    <div class="flex items-center justify-between px-5 pt-5 pb-3">
                        <p class="text-sm font-semibold">{t("novel.contents")}</p>
                        <button class=BTN style=button_style aria-label=t("action.close") on:click=move |_| panel.set(false)><Icon name="x" class="h-4 w-4"/></button>
                    </div>
                    <nav node_ref=toc_list class="flex-1 overflow-y-auto px-2 pb-6">
                        {move || {
                            let entries = toc.get_value();
                            let from_toc = !entries.is_empty();
                            let list: Vec<(String, usize, usize, Option<String>)> = if from_toc {
                                entries.into_iter().map(|e| (e.title, e.chapter, e.depth, e.anchor)).collect()
                            } else {
                                (0..total).map(|i| (tf("novel.section", &[&(i + 1).to_string()]), i, 0, None)).collect()
                            };
                            list.into_iter().enumerate().map(|(i, (title, ch, depth, anchor))| {
                                let active = move || if from_toc { toc_pos.get() == Some(i) } else { chapter.get() == ch };
                                view! {
                                    <button
                                        class="block w-full truncate rounded-lg py-2 pr-3 text-left text-sm transition-colors duration-150"
                                        style=move || format!("padding-left:{}px;{}", 12 + depth * 16, if active() { button_style() } else { String::new() })
                                        aria-current=move || active().then_some("true")
                                        on:click=move |_| { panel.set(false); go_to(ch, anchor.clone().map(Restore::Anchor).unwrap_or(Restore::Top)) }
                                    >
                                        {title}
                                    </button>
                                }
                            }).collect_view()
                        }}
                    </nav>
                </aside>
            </Show>

            <div node_ref=scroller tabindex="0" class="h-full overflow-y-auto outline-none" on:scroll=on_scroll on:click=on_click>
                <div class="mx-auto px-6 pt-20 pb-10" style=move || format!("max-width:{}px;", prefs.get().width)>
                    {move || match html.get() {
                        None => view! { <div class="grid h-[60vh] place-items-center"><Spinner class="h-8 w-8"/></div> }.into_any(),
                        Some(Err(e)) => view! { <div class="grid h-[60vh] place-items-center"><ErrorBox message=e retry=Callback::new(move |_| html.refetch())/></div> }.into_any(),
                        Some(Ok(body)) => view! { <article class="novel-body" lang=language.clone() inner_html=body></article> }.into_any(),
                    }}
                    <div class="mt-12 flex items-center justify-between gap-3 border-t pt-6 pb-16" style=move || format!("border-color:{};", colors().rule)>
                        <button
                            class="flex items-center gap-2 rounded-full px-4 py-2 text-sm disabled:opacity-30"
                            style=button_style
                            disabled=move || chapter.get() == 0
                            on:click=move |e| { e.stop_propagation(); go_to(chapter.get_untracked().saturating_sub(1), Restore::Top) }
                        >
                            <Icon name="back" class="h-4 w-4"/>{t("novel.previous")}
                        </button>
                        <span class="text-xs tabular-nums" style=muted_style>{move || tf("novel.chapter_of", &[&(chapter.get() + 1).to_string(), &total.to_string()])}</span>
                        {move || if chapter.get() + 1 < total {
                            view! {
                                <button class="flex items-center gap-2 rounded-full px-4 py-2 text-sm" style=button_style on:click=move |e| { e.stop_propagation(); reached_end(chapter.get_untracked()); go_to(chapter.get_untracked() + 1, Restore::Top) }>
                                    {t("novel.next")}<Icon name="chevron-right" class="h-4 w-4"/>
                                </button>
                            }.into_any()
                        } else if next_file.is_some() {
                            view! {
                                <button class="flex items-center gap-2 rounded-full bg-accent px-4 py-2 text-sm font-medium text-white" on:click=move |e| { e.stop_propagation(); open_next_file() }>
                                    {t("novel.next_volume")}<Icon name="chevron-right" class="h-4 w-4"/>
                                </button>
                            }.into_any()
                        } else {
                            view! { <span class="text-sm" style=muted_style>{t("novel.the_end")}</span> }.into_any()
                        }}
                    </div>
                </div>
            </div>

            <Show when=move || aloud.get() != Aloud::Off>
                <AloudBar
                    state=aloud
                    lang=lang.get_value()
                    rate=Signal::derive(move || prefs.get().speech_rate)
                    on_rate=Callback::new(move |r| save(Box::new(move |p| p.speech_rate = r)))
                    on_toggle=Callback::new(move |()| toggle_aloud())
                    on_stop=Callback::new(move |()| stop_aloud())
                    chrome=Signal::derive(chrome_style)
                    button=Signal::derive(button_style)
                />
            </Show>

            <div class="pointer-events-none absolute inset-x-0 bottom-0 z-10 h-1" style=move || format!("background:{};", colors().rule)>
                <div class="h-full bg-accent transition-[width] duration-150" style=move || format!("width:{:.2}%;", progress())></div>
            </div>
            <span class="pointer-events-none absolute right-4 bottom-3 z-10 text-[11px] tabular-nums" style=muted_style>
                {move || format!("{}%", fmt_num(progress().floor()))}
            </span>
        </div>
    }
}

fn apply_restore(scroller: NodeRef<html::Div>, how: Restore) {
    let Some(el) = scroller.get_untracked() else {
        return;
    };
    match how {
        Restore::Top => el.set_scroll_top(0),
        Restore::End => el.set_scroll_top(el.scroll_height()),
        Restore::Offset(o) => {
            let room = (el.scroll_height() - el.client_height()).max(0) as f64;
            el.set_scroll_top((room * o).round() as i32);
        }
        Restore::Anchor(id) => {
            let found = document()
                .get_element_by_id(&id)
                .filter(|a| el.contains(Some(a)));
            match found {
                Some(a) => a.scroll_into_view(),
                None => el.set_scroll_top(0),
            }
        }
    }
}

#[component]
fn TextMenu(
    prefs: Signal<NovelPrefs>,
    save: Callback<PrefsChange>,
    chrome: Signal<String>,
    button: Signal<String>,
) -> impl IntoView {
    let step = move |f: fn(&mut NovelPrefs)| save.run(Box::new(f));
    let row = "flex items-center justify-between gap-4";
    let small = "grid h-8 w-8 place-items-center rounded-full text-sm disabled:opacity-30";
    view! {
        <div class="absolute right-0 top-12 z-30 flex w-72 flex-col gap-4 rounded-2xl border p-4 shadow-2xl animate-fade-in" style=chrome on:click=|e| e.stop_propagation()>
            <div class=row>
                <span class="text-sm">{t("novel.font_size")}</span>
                <div class="flex items-center gap-2">
                    <button class=small style=button aria-label=t("novel.smaller") disabled=move || { prefs.get().font_size <= 12 } on:click=move |_| step(|p| p.font_size = p.font_size.saturating_sub(1).max(12))>"A−"</button>
                    <span class="w-8 text-center text-sm tabular-nums">{move || prefs.get().font_size}</span>
                    <button class=small style=button aria-label=t("novel.larger") disabled=move || { prefs.get().font_size >= 34 } on:click=move |_| step(|p| p.font_size = (p.font_size + 1).min(34))>"A+"</button>
                </div>
            </div>
            <div class=row>
                <span class="text-sm">{t("novel.line_spacing")}</span>
                <div class="flex items-center gap-2">
                    <button class=small style=button aria-label=t("novel.tighter") disabled=move || { prefs.get().line_height <= 1.21 } on:click=move |_| step(|p| p.line_height = ((p.line_height - 0.1) * 10.0).round() / 10.0)>"−"</button>
                    <span class="w-8 text-center text-sm tabular-nums">{move || format!("{:.1}", prefs.get().line_height)}</span>
                    <button class=small style=button aria-label=t("novel.looser") disabled=move || { prefs.get().line_height >= 2.39 } on:click=move |_| step(|p| p.line_height = ((p.line_height + 0.1) * 10.0).round() / 10.0)>"+"</button>
                </div>
            </div>
            <div class=row>
                <span class="text-sm">{t("novel.width")}</span>
                <div class="flex items-center gap-2">
                    <button class=small style=button aria-label=t("novel.narrower") disabled=move || { prefs.get().width <= 480 } on:click=move |_| step(|p| p.width = p.width.saturating_sub(60).max(480))>"−"</button>
                    <span class="w-10 text-center text-sm tabular-nums">{move || prefs.get().width}</span>
                    <button class=small style=button aria-label=t("novel.wider") disabled=move || { prefs.get().width >= 1200 } on:click=move |_| step(|p| p.width = (p.width + 60).min(1200))>"+"</button>
                </div>
            </div>
            <div class="grid grid-cols-2 gap-2">
                <button class="rounded-xl py-2 text-sm" style=move || if prefs.get().serif { format!("{};font-weight:600;", button.get()) } else { String::new() } on:click=move |_| step(|p| p.serif = true)>
                    <span style="font-family:Georgia,serif">{t("novel.serif")}</span>
                </button>
                <button class="rounded-xl py-2 text-sm" style=move || if !prefs.get().serif { format!("{};font-weight:600;", button.get()) } else { String::new() } on:click=move |_| step(|p| p.serif = false)>
                    {t("novel.sans")}
                </button>
            </div>
            <div class="grid grid-cols-4 gap-2">
                {[(NovelTheme::Dark, "novel.theme_dark"), (NovelTheme::Black, "novel.theme_black"), (NovelTheme::Sepia, "novel.theme_sepia"), (NovelTheme::Light, "novel.theme_light")].into_iter().map(|(theme, label)| {
                    let c = palette(theme);
                    view! {
                        <button
                            class="flex flex-col items-center gap-1.5 rounded-xl py-2 text-[11px]"
                            aria-pressed=move || (prefs.get().theme == theme).to_string()
                            on:click=move |_| save.run(Box::new(move |p: &mut NovelPrefs| p.theme = theme))
                        >
                            <span
                                class="grid h-8 w-8 place-items-center rounded-full text-xs font-semibold"
                                style=move || format!("background:{};color:{};box-shadow:0 0 0 {};", c.bg, c.text, if prefs.get().theme == theme { "2px var(--accent-9)" } else { "1px rgba(128,128,128,0.45)" })
                            >"Aa"</span>
                            {t(label)}
                        </button>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}
