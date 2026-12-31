//! Minimal localisation: `t("key")` looks the key up in the active language,
//! falling back to English, then to the key itself. Changing the language reloads the UI.

use std::collections::HashMap;
use std::sync::OnceLock;

use leptos::prelude::*;

mod en;
mod fr;
mod ja;
#[cfg(test)]
mod tests;

use en::EN;
use fr::FR;
use ja::JA;

pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("fr", "Français"), ("ja", "日本語")];

#[derive(Clone, Copy)]
pub struct Lang(pub RwSignal<String>);

pub fn provide() -> Lang {
    let l = Lang(RwSignal::new("en".into()));
    provide_context(l);
    l
}

thread_local! {
    /// Language last seen through the context. Async blocks started with
    /// `spawn_local` run without a reactive owner, so they read this instead.
    static CURRENT: std::cell::RefCell<String> = std::cell::RefCell::new("en".into());
}

pub fn t(key: &'static str) -> &'static str {
    match use_context::<Lang>() {
        Some(l) => {
            let lang = l.0.get_untracked();
            let found = lookup(&lang, key);
            CURRENT.with(|c| {
                if *c.borrow() != lang {
                    *c.borrow_mut() = lang;
                }
            });
            found
        }
        None => CURRENT.with(|c| lookup(&c.borrow(), key)),
    }
}

pub fn tf(key: &'static str, args: &[&str]) -> String {
    args.iter()
        .enumerate()
        .fold(t(key).to_string(), |s, (i, a)| {
            s.replace(&format!("{{{i}}}"), a)
        })
}

/// The interface language, for dates written by the browser.
pub fn locale() -> String {
    t("nav.home"); // Notes the language for async code.
    CURRENT.with(|c| c.borrow().clone())
}

type Table = HashMap<&'static str, &'static str>;

fn index(table: &'static [(&'static str, &'static str)]) -> Table {
    table.iter().copied().collect()
}

fn table(lang: &str) -> &'static Table {
    static EN_T: OnceLock<Table> = OnceLock::new();
    static FR_T: OnceLock<Table> = OnceLock::new();
    static JA_T: OnceLock<Table> = OnceLock::new();
    match lang {
        "fr" => FR_T.get_or_init(|| index(FR)),
        "ja" => JA_T.get_or_init(|| index(JA)),
        _ => EN_T.get_or_init(|| index(EN)),
    }
}

pub fn lookup(lang: &str, key: &'static str) -> &'static str {
    table(lang)
        .get(key)
        .or_else(|| table("en").get(key))
        .copied()
        .unwrap_or(key)
}

pub fn status_label(s: yomimi_core::ListStatus, kind: yomimi_core::MediaKind) -> &'static str {
    use yomimi_core::{ListStatus::*, MediaKind::*};
    match (s, kind) {
        (Current, Anime) => t("status.CURRENT.anime"),
        (Current, Manga) => t("status.CURRENT.manga"),
        (Repeating, Anime) => t("status.REPEATING.anime"),
        (Repeating, Manga) => t("status.REPEATING.manga"),
        _ => t(status_key(s)),
    }
}

pub fn status_key(s: yomimi_core::ListStatus) -> &'static str {
    use yomimi_core::ListStatus::*;
    match s {
        Current => "status.CURRENT",
        Planning => "status.PLANNING",
        Completed => "status.COMPLETED",
        Paused => "status.PAUSED",
        Dropped => "status.DROPPED",
        Repeating => "status.REPEATING",
    }
}
