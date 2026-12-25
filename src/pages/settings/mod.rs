use leptos::prelude::*;
use yomimi_core::{
    ACCENTS, ExtensionInfo, Grouping, MAX_CHAPTER_CONCURRENCY, MAX_PAGE_CONCURRENCY, MAX_RETRIES,
    MalState, MediaKind, OutputFormat, ReaderFit, ReaderMode, ReadingDirection, RepoExtension,
    Settings, ShortcutGroup, SiteKind, TorrentSite, bindable, key_label, normalize_key,
};

use crate::app::{AppSettings, Auth, refresh_auth};
use crate::components::icons::Icon;
use crate::components::toasts::{Toasts, toasts};
use crate::components::ui::{
    BTN, BTN_DANGER, BTN_GHOST, BTN_PRIMARY, INPUT, PageHeader, SELECT, Spinner, Toggle,
};
use crate::i18n::{LANGUAGES, t, tf};
use crate::ipc;
use crate::util::{ago, fmt_bytes};

mod about;
mod accounts;
mod appearance;
mod data;
mod downloads;
mod extensions;
mod mangaupdates;
mod moving;
mod playback;
mod reader;
mod remote;
mod shikimori;
mod shortcuts;

use about::AboutSection;
use accounts::AccountSection;
use appearance::AppearanceSection;
use data::DataSection;
use downloads::DownloadsSection;
use extensions::ExtensionsSection;
use playback::PlaybackSection;
use reader::ReaderSection;
use remote::RemoteSection;
use shortcuts::ShortcutsSection;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Account,
    Appearance,
    Playback,
    Reader,
    Shortcuts,
    Downloads,
    Extensions,
    Remote,
    Data,
    About,
}

/// Applies a change to the settings and persists it.
pub(crate) fn update_settings(f: impl FnOnce(&mut Settings) + 'static) {
    update_settings_then(f, || {});
}

thread_local! {
    static HANDLES: std::cell::Cell<Option<(RwSignal<Option<Settings>>, Toasts)>> = const { std::cell::Cell::new(None) };
    /// The settings as the backend last had them, to save only what changed since.
    static BASE: std::cell::RefCell<Option<Settings>> = const { std::cell::RefCell::new(None) };
    /// They changed somewhere else while saving.
    static STALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SAVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DIRTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static AFTER_SAVE: std::cell::RefCell<Vec<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Call once, before anything reads or changes the settings.
pub(crate) fn keep_settings(ctx: AppSettings, toast: Toasts) {
    HANDLES.set(Some((ctx.0, toast)));
}

/// Shows settings that came from the backend.
pub(crate) fn settings_loaded(s: Settings) {
    let Some((ctx, _)) = HANDLES.get() else {
        return;
    };
    if SAVING.get() {
        STALE.set(true);
        return;
    }
    BASE.set(Some(s.clone()));
    if ctx.with_untracked(|now| now.as_ref() != Some(&s)) {
        ctx.set(Some(s));
    }
}

/// Loads the settings again after something else changed them.
pub(crate) fn reload_settings() {
    if SAVING.get() {
        STALE.set(true);
        return;
    }
    leptos::task::spawn_local(async move {
        if let Ok(s) = ipc::get_settings().await {
            settings_loaded(s);
        }
    });
}

/// `done` runs once it's saved, or when saving failed.
pub(crate) fn update_settings_then(
    f: impl FnOnce(&mut Settings) + 'static,
    done: impl FnOnce() + 'static,
) {
    let Some((ctx, toast)) = HANDLES.get() else {
        return;
    };
    let Some(mut s) = ctx.get_untracked() else {
        return;
    };
    f(&mut s);
    ctx.set(Some(s));
    DIRTY.set(true);
    AFTER_SAVE.with_borrow_mut(|v| v.push(Box::new(done)));
    if SAVING.replace(true) {
        return;
    }
    leptos::task::spawn_local(async move {
        while DIRTY.replace(false) {
            let Some(s) = ctx.get_untracked() else { break };
            let base = BASE.with_borrow(Clone::clone);
            match ipc::save_settings(&s, base.as_ref()).await {
                Ok(saved) if !DIRTY.get() => {
                    BASE.set(Some(saved.clone()));
                    ctx.set(Some(saved));
                }
                // Changed again meanwhile: the next save sends what's different from this one.
                Ok(_) => BASE.set(Some(s)),
                Err(e) => {
                    toast.error(tf("settings.save_failed", &[&e]));
                    if !DIRTY.get()
                        && let Ok(stored) = ipc::get_settings().await
                    {
                        BASE.set(Some(stored.clone()));
                        ctx.set(Some(stored));
                    }
                }
            }
        }
        SAVING.set(false);
        if STALE.replace(false) {
            reload_settings();
        }
        for done in AFTER_SAVE.with_borrow_mut(std::mem::take) {
            done();
        }
    });
}

pub(crate) fn setting<T>(f: impl Fn(&Settings) -> T + Send + Sync + 'static) -> Signal<T>
where
    T: Default + Send + Sync + Clone + 'static,
{
    let ctx = expect_context::<AppSettings>().0;
    Signal::derive(move || ctx.with(|s| s.as_ref().map(&f).unwrap_or_default()))
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let section = RwSignal::new(Section::Account);
    let mut options = vec![
        (Section::Account, "user", t("settings.account")),
        (Section::Appearance, "layers", t("settings.appearance")),
        (Section::Playback, "play", t("settings.playback")),
        (Section::Reader, "book", t("settings.reader")),
        (Section::Shortcuts, "keyboard", t("settings.shortcuts")),
        (Section::Downloads, "download", t("settings.downloads")),
        (Section::Extensions, "puzzle", t("settings.extensions")),
        (Section::Remote, "link", t("settings.remote")),
        (Section::Data, "folder", t("settings.data")),
        (Section::About, "settings", t("settings.about")),
    ];
    if !ipc::is_tauri() {
        options.retain(|(s, _, _)| *s != Section::Remote);
    }
    view! {
        <div class="pb-16">
            <PageHeader title=t("nav.settings")/>
            <div class="flex flex-col gap-6 px-10 lg:flex-row lg:items-start lg:gap-10">
                <nav class="flex flex-wrap gap-1 lg:sticky lg:top-6 lg:w-52 lg:shrink-0 lg:flex-col" aria-label=t("nav.settings")>
                    {options.into_iter().map(|(value, icon, label)| view! {
                        <button
                            class=move || if section.get() == value {
                                "flex items-center gap-3 rounded-xl bg-raised px-3 py-2 text-left text-sm font-medium text-text"
                            } else {
                                "flex items-center gap-3 rounded-xl px-3 py-2 text-left text-sm text-muted transition-colors duration-150 hover:bg-surface hover:text-text"
                            }
                            aria-current=move || (section.get() == value).then_some("page")
                            on:click=move |_| section.set(value)
                        >
                            <Icon name=icon class="h-4 w-4 shrink-0"/>
                            {label}
                        </button>
                    }).collect_view()}
                </nav>
                <div class="min-w-0 max-w-3xl flex-1 animate-fade-in">
                    {(!ipc::is_tauri()).then(|| view! { <p class="mb-5 rounded-2xl bg-surface px-5 py-3 text-xs text-muted ring-1 ring-border">{t("settings.browser_note")}</p> })}
                    {move || match section.get() {
                        Section::Account => view! { <AccountSection/> }.into_any(),
                        Section::Appearance => view! { <AppearanceSection/> }.into_any(),
                        Section::Playback => view! { <PlaybackSection/> }.into_any(),
                        Section::Reader => view! { <ReaderSection/> }.into_any(),
                        Section::Shortcuts => view! { <ShortcutsSection/> }.into_any(),
                        Section::Downloads => view! { <DownloadsSection/> }.into_any(),
                        Section::Extensions => view! { <ExtensionsSection/> }.into_any(),
                        Section::Remote => view! { <RemoteSection/> }.into_any(),
                        Section::Data => view! { <DataSection/> }.into_any(),
                        Section::About => view! { <AboutSection/> }.into_any(),
                    }}
                </div>
            </div>
        </div>
    }
}

#[component]
fn Card(
    #[prop(into)] title: String,
    #[prop(optional, into)] hint: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <section class="mb-5 rounded-2xl bg-surface p-5 ring-1 ring-border">
            <h2 class="text-[15px] font-semibold">{title}</h2>
            {hint.map(|h| view! { <p class="mt-1 text-xs leading-relaxed text-muted">{h}</p> })}
            <div class="mt-4 flex flex-col gap-4">{children()}</div>
        </section>
    }
}

#[component]
fn Row(
    #[prop(into)] label: String,
    #[prop(optional, into)] hint: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="flex items-center justify-between gap-6">
            <div class="min-w-0">
                <p class="text-sm">{label}</p>
                {hint.map(|h| view! { <p class="mt-0.5 text-xs text-faint">{h}</p> })}
            </div>
            <div class="flex shrink-0 items-center gap-2">{children()}</div>
        </div>
    }
}

#[component]
fn SwitchRow(
    #[prop(into)] label: String,
    #[prop(optional, into)] hint: Option<String>,
    value: Signal<bool>,
    set: fn(&mut Settings, bool),
) -> impl IntoView {
    view! {
        <Row label=label.clone() hint=hint.unwrap_or_default()>
            <Toggle value=value label=label on_change=Callback::new(move |v| update_settings(move |s| set(s, v)))/>
        </Row>
    }
}

pub(crate) fn reject_input(e: &leptos::ev::Event, keep: String, why: &str) {
    toasts().error(why.to_string());
    event_target::<web_sys::HtmlInputElement>(e).set_value(&keep);
}
