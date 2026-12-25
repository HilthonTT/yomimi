//! Keeps the user's place when they go back: scroll positions per page, and whether a page is
//! being opened by the back or forward button rather than by a link.

use std::collections::HashMap;

use leptos::prelude::*;

/// Content loads after the page opens, so the old position may only be reachable later.
const GIVE_UP_MS: f64 = 8000.0;
/// Frames the position has to hold before the page counts as settled.
const SETTLED_FRAMES: u32 = 20;

#[derive(Clone, Copy)]
pub struct Nav {
    current: StoredValue<String>,
    back_to: StoredValue<Option<String>>,
    scroll: StoredValue<HashMap<String, i32>>,
    /// Horizontal positions of the card rows, by page and row title.
    rows: StoredValue<HashMap<(String, String), i32>>,
    restoring: StoredValue<bool>,
    run: StoredValue<u32>,
}

impl Nav {
    /// Call before the router is created, so its popstate listener runs after this one.
    pub fn provide() -> Self {
        let nav = Self {
            current: StoredValue::new(String::new()),
            back_to: StoredValue::new(None),
            scroll: StoredValue::new(HashMap::new()),
            rows: StoredValue::new(HashMap::new()),
            restoring: StoredValue::new(false),
            run: StoredValue::new(0),
        };
        provide_context(nav);
        let popstate = window_event_listener(leptos::ev::popstate, move |_| {
            nav.back_to.set_value(window().location().pathname().ok());
        });
        // The user takes over as soon as they touch anything.
        let wheel = window_event_listener(leptos::ev::wheel, move |_| nav.stop());
        let pointer = window_event_listener(leptos::ev::pointerdown, move |_| nav.stop());
        let key = window_event_listener(leptos::ev::keydown, move |_| nav.stop());
        on_cleanup(move || {
            popstate.remove();
            wheel.remove();
            pointer.remove();
            key.remove();
        });
        nav
    }

    /// Whether `path` is being opened with back or forward.
    pub fn returning(&self, path: &str) -> bool {
        self.back_to.with_value(|b| b.as_deref() == Some(path))
    }

    /// Saves how far the open page is scrolled.
    pub fn remember(&self) {
        if self.restoring.get_value() {
            return;
        }
        if let Some(main) = main_element() {
            let path = self.current.get_value();
            self.scroll.update_value(|s| {
                s.insert(path, main.scroll_top());
            });
        }
    }

    pub fn remember_row(&self, row: (String, String), left: i32) {
        self.rows.update_value(|r| {
            r.insert(row, left);
        });
    }

    pub fn row(&self, row: &(String, String)) -> Option<i32> {
        self.rows.with_value(|r| r.get(row).copied())
    }

    fn stop(&self) {
        self.run.update_value(|n| *n += 1);
        self.restoring.set_value(false);
    }

    fn opened(&self, path: String) {
        self.stop();
        self.current.set_value(path.clone());
        if self.returning(&path) {
            let target = self
                .scroll
                .with_value(|s| s.get(&path).copied())
                .unwrap_or(0);
            self.restoring.set_value(true);
            self.restore(self.run.get_value(), target, js_sys::Date::now(), 0);
            return;
        }
        self.back_to.set_value(None);
        self.rows
            .update_value(|r| r.retain(|(page, _), _| *page != path));
        self.scroll.update_value(|s| {
            s.insert(path, 0);
        });
        if let Some(main) = main_element() {
            main.set_scroll_top(0);
        }
    }

    fn restore(self, run: u32, target: i32, started: f64, settled: u32) {
        request_animation_frame(move || {
            if self.run.try_get_value() != Some(run) {
                return;
            }
            let Some(main) = main_element() else { return };
            main.set_scroll_top(target);
            // Placeholders are replaced by content of another height, which moves the page again.
            let loading = matches!(main.query_selector(".skeleton, .animate-spin"), Ok(Some(_)));
            let there = (main.scroll_top() - target).abs() <= 1;
            let settled = if there && !loading { settled + 1 } else { 0 };
            if settled >= SETTLED_FRAMES || js_sys::Date::now() - started > GIVE_UP_MS {
                self.restoring.set_value(false);
            } else {
                self.restore(run, target, started, settled);
            }
        });
    }
}

fn main_element() -> Option<web_sys::Element> {
    document().get_element_by_id("main")
}

/// New pages open at the top, pages reached with back or forward where they were left.
#[component]
pub fn ScrollMemory() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let location = leptos_router::hooks::use_location();
    Effect::new(move |previous: Option<String>| {
        let path = location.pathname.get();
        match previous {
            None => nav.current.set_value(path.clone()),
            Some(p) if p != path => nav.opened(path.clone()),
            Some(_) => {}
        }
        path
    });
}
