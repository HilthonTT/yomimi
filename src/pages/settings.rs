use leptos::prelude::*;
use yomimi_core::{
    ACCENTS, ExtensionInfo, Grouping, MAX_CHAPTER_CONCURRENCY, MAX_PAGE_CONCURRENCY, MAX_RETRIES, MediaKind, OutputFormat,
    MalState, ReaderFit, ReaderMode, ReadingDirection, RepoExtension, Settings, ShortcutGroup, SiteKind, TorrentSite, bindable,
    key_label, normalize_key,
};

use crate::app::{AppSettings, Auth, refresh_auth};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_DANGER, BTN_GHOST, BTN_PRIMARY, INPUT, PageHeader, SELECT, Spinner, Toggle};
use crate::i18n::{LANGUAGES, t, tf};
use crate::ipc;
use crate::util::{ago, fmt_bytes};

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
    static SAVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DIRTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static AFTER_SAVE: std::cell::RefCell<Vec<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn update_settings_then(f: impl FnOnce(&mut Settings) + 'static, done: impl FnOnce() + 'static) {
    let ctx = expect_context::<AppSettings>().0;
    let toast = toasts();
    let Some(mut s) = ctx.get_untracked() else { return };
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
            match ipc::save_settings(&s).await {
                Ok(saved) if !DIRTY.get() => ctx.set(Some(saved)),
                Ok(_) => {}
                Err(e) => {
                    toast.error(tf("settings.save_failed", &[&e]));
                    if !DIRTY.get()
                        && let Ok(stored) = ipc::get_settings().await
                    {
                        ctx.set(Some(stored));
                    }
                }
            }
        }
        SAVING.set(false);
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
fn Card(#[prop(into)] title: String, #[prop(optional, into)] hint: Option<String>, children: Children) -> impl IntoView {
    view! {
        <section class="mb-5 rounded-2xl bg-surface p-5 ring-1 ring-border">
            <h2 class="text-[15px] font-semibold">{title}</h2>
            {hint.map(|h| view! { <p class="mt-1 text-xs leading-relaxed text-muted">{h}</p> })}
            <div class="mt-4 flex flex-col gap-4">{children()}</div>
        </section>
    }
}

#[component]
fn Row(#[prop(into)] label: String, #[prop(optional, into)] hint: Option<String>, children: Children) -> impl IntoView {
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
fn SwitchRow(#[prop(into)] label: String, #[prop(optional, into)] hint: Option<String>, value: Signal<bool>, set: fn(&mut Settings, bool)) -> impl IntoView {
    view! {
        <Row label=label.clone() hint=hint.unwrap_or_default()>
            <Toggle value=value label=label on_change=Callback::new(move |v| update_settings(move |s| set(s, v)))/>
        </Row>
    }
}

/// When a list service last synced, or why it can't.
fn sync_line(sync: yomimi_core::SyncStatus) -> impl IntoView {
    let last = sync.last_ok.map(|at| tf("settings.last_synced", &[&ago(at)]));
    let error = sync.error.map(|e| tf("settings.sync_failed", &[&e]));
    view! {
        {error.map(|e| view! { <p class="mt-1 text-xs text-danger" role="status">{e}</p> })}
        {last.map(|l| view! { <p class="mt-0.5 text-xs text-faint">{l}</p> })}
    }
}

// ---- account --------------------------------------------------------------------------

#[component]
fn AccountSection() -> impl IntoView {
    let toast = toasts();
    let auth = expect_context::<Auth>().0;
    let client_id = setting(|s| s.anilist_client_id.clone());
    let token = RwSignal::new(String::new());
    let syncing = RwSignal::new(false);

    let login = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::anilist_login().await {
                toast.error(e);
            }
        });
    };
    let save_token = move |_| {
        let tk = token.get_untracked();
        if tk.trim().is_empty() {
            return;
        }
        leptos::task::spawn_local_scoped(async move {
            match ipc::anilist_set_token(&tk).await {
                Ok(()) => {
                    token.set(String::new());
                    refresh_auth();
                }
                Err(e) => toast.error(e),
            }
        });
    };
    let logout = move |_| {
        leptos::task::spawn_local_scoped(async move {
            match ipc::anilist_logout().await {
                Ok(()) => refresh_auth(),
                Err(e) => toast.error(e),
            }
        });
    };
    let sync = move |_| {
        syncing.set(true);
        leptos::task::spawn_local(async move {
            match ipc::sync_now().await {
                Ok(a) => {
                    auth.set(Some(a));
                    toast.info(t("settings.synced_anilist"));
                }
                Err(e) => toast.error(e),
            }
            syncing.set(false);
        });
    };
    let open_dev = move |_| {
        let _ = window().open_with_url_and_target("https://anilist.co/settings/developer", "_blank");
    };

    view! {
        {move || match auth.get().and_then(|a| a.viewer.map(|v| (v, a.pending_sync, a.sync))) {
            Some((v, pending, status)) => view! {
                <Card title="AniList">
                    <div class="flex items-center gap-4">
                        {v.avatar.clone().map(|a| view! { <img src=a class="h-12 w-12 rounded-full object-cover"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{v.name.clone()}</p>
                            <p class="text-xs text-muted">{match pending { 0 => t("settings.all_synced").to_string(), 1 => t("settings.one_pending_sync").to_string(), n => tf("settings.n_pending_sync", &[&n.to_string()]) }}</p>
                            {sync_line(status)}
                        </div>
                        <button class=BTN disabled=move || syncing.get() on:click=sync>
                            {move || if syncing.get() { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name="refresh" class="h-4 w-4"/> }.into_any() }}
                            {t("settings.sync_now")}
                        </button>
                        <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                    </div>
                </Card>
            }.into_any(),
            None => view! {
                <Card title="AniList" hint=t("settings.anilist_login_hint")>
                    <div class="flex flex-wrap items-center gap-3">
                        <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() on:click=login>{tf("settings.login_with", &["AniList"])}</button>
                        <Show when=move || client_id.get().trim().is_empty()>
                            <span class="text-xs text-muted">{t("settings.client_id_first")}</span>
                        </Show>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">{t("settings.anilist_token_hint")}</p>
                        <div class="flex gap-2">
                            <input class=INPUT type="password" placeholder=t("settings.access_token") prop:value=move || token.get() on:input=move |e| token.set(event_target_value(&e))/>
                            <button class=BTN on:click=save_token>{t("action.save")}</button>
                        </div>
                    </div>
                </Card>
            }.into_any(),
        }}
        <Card title=t("settings.api_client") hint=t("settings.api_client_hint")>
            <div class="flex gap-2">
                <input class=INPUT placeholder=t("settings.client_id") prop:value=move || client_id.get()
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.anilist_client_id = v); refresh_auth(); }/>
                <button class=BTN on:click=open_dev>{tf("settings.open", &["AniList"])}</button>
            </div>
            <Row label=t("settings.sync_interval") hint=t("settings.sync_interval_hint")>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(5); update_settings(move |s| s.sync_interval_min = v) }>
                    {[1u64, 5, 15, 30, 60].into_iter().map(|m| view! {
                        <option value=m.to_string() selected=move || setting(|s| s.sync_interval_min).get() == m>{tf("settings.minutes", &[&m.to_string()])}</option>
                    }).collect_view()}
                </select>
            </Row>
        </Card>
        <MalCard/>
        <KitsuCard/>
        <SimklCard/>
    }
}

#[component]
fn KitsuCard() -> impl IntoView {
    let toast = toasts();
    let state = RwSignal::new(None::<yomimi_core::KitsuState>);
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<&'static str>);
    let confirm_copy = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(s) = ipc::kitsu_state().await {
                state.try_set(Some(s));
            }
        });
    };
    load();
    ipc::on_event_scoped("library-changed", move |_| load());
    ipc::on_event_scoped("sync-changed", move |_| load());
    let run = move |key: &'static str, done: Option<&'static str>, fut: std::pin::Pin<Box<dyn std::future::Future<Output = Result<yomimi_core::KitsuState, String>>>>| {
        busy.set(Some(key));
        leptos::task::spawn_local(async move {
            match fut.await {
                Ok(s) => {
                    state.try_set(Some(s));
                    if let Some(msg) = done {
                        toast.info(t(msg));
                    }
                }
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
        });
    };
    let login = move || {
        let (e, p) = (email.get_untracked(), password.get_untracked());
        if e.trim().is_empty() || p.is_empty() || busy.get_untracked().is_some() {
            return;
        }
        password.set(String::new());
        run("login", None, Box::pin(async move { ipc::kitsu_login(&e, &p).await }));
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::kitsu_logout().await;
            load();
        });
    };
    let spinner_or = move |key: &'static str, icon: &'static str| {
        move || if busy.get() == Some(key) { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name=icon class="h-4 w-4"/> }.into_any() }
    };
    view! {
        {move || match state.get().and_then(|s| s.name.clone().map(|n| (n, s))) {
            Some((name, s)) => view! {
                <Card title="Kitsu" hint=t("settings.kitsu_connected_hint")>
                    <div class="flex items-center gap-4">
                        {s.avatar.clone().map(|p| view! { <img src=p class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{name}</p>
                            <p class="text-xs text-muted">{match s.pending { 0 => t("settings.all_sent").to_string(), 1 => t("settings.one_pending_send").to_string(), n => tf("settings.n_pending_send", &[&n.to_string()]) }}</p>
                            {sync_line(s.sync.clone())}
                        </div>
                        <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| run("sync", Some("settings.kitsu_sent"), Box::pin(ipc::kitsu_sync_now()))>{spinner_or("sync", "refresh")}{t("settings.sync_now")}</button>
                        <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                    </div>
                    <Row label=t("settings.kitsu_copy") hint=t("settings.kitsu_copy_hint")>
                        {move || if confirm_copy.get() {
                            view! {
                                <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                <button class=BTN_PRIMARY on:click=move |_| { confirm_copy.set(false); run("copy", Some("settings.kitsu_copied"), Box::pin(ipc::kitsu_copy_library())) }>{t("settings.copy_everything")}</button>
                            }.into_any()
                        } else {
                            view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}{t("settings.copy")}</button> }.into_any()
                        }}
                    </Row>
                </Card>
            }.into_any(),
            None => view! {
                <Card title="Kitsu" hint=t("settings.kitsu_hint")>
                    <form class="flex flex-wrap gap-2" on:submit=move |ev| { ev.prevent_default(); login() }>
                        <input class=INPUT style="width: 15rem" type="email" autocomplete="username" placeholder=t("settings.kitsu_email") prop:value=move || email.get() on:input=move |e| email.set(event_target_value(&e))/>
                        <input class=INPUT style="width: 12rem" type="password" autocomplete="current-password" placeholder=t("settings.password") prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                        <button type="submit" class=BTN_PRIMARY disabled=move || busy.get().is_some() || email.get().trim().is_empty() || password.get().is_empty()>
                            {move || (busy.get() == Some("login")).then(|| view! { <Spinner class="h-4 w-4"/> })}
                            {tf("settings.login_with", &["Kitsu"])}
                        </button>
                    </form>
                    <p class="text-xs text-faint">{t("settings.kitsu_password_note")}</p>
                </Card>
            }.into_any(),
        }}
    }
}

#[component]
fn SimklCard() -> impl IntoView {
    let toast = toasts();
    let state = RwSignal::new(None::<yomimi_core::SimklState>);
    let client_id = setting(|s| s.simkl_client_id.clone());
    let busy = RwSignal::new(None::<&'static str>);
    let confirm_copy = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(s) = ipc::simkl_state().await {
                state.try_set(Some(s));
            }
        });
    };
    load();
    ipc::on_event_scoped("auth-changed", move |_| load());
    ipc::on_event_scoped("library-changed", move |_| load());
    ipc::on_event_scoped("sync-changed", move |_| load());
    let run = move |key: &'static str, done: Option<&'static str>, fut: std::pin::Pin<Box<dyn std::future::Future<Output = Result<yomimi_core::SimklState, String>>>>| {
        busy.set(Some(key));
        leptos::task::spawn_local(async move {
            match fut.await {
                Ok(s) => {
                    state.try_set(Some(s));
                    if let Some(msg) = done {
                        toast.info(t(msg));
                    }
                }
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
        });
    };
    let open = |url: &str| {
        let _ = window().open_with_url_and_target(url, "_blank");
    };
    let login = move |_| {
        busy.set(Some("login"));
        leptos::task::spawn_local(async move {
            match ipc::simkl_login().await {
                Ok(s) => {
                    if let Some(l) = &s.login {
                        open(&l.url);
                    }
                    state.try_set(Some(s));
                }
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
        });
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::simkl_logout().await;
            load();
        });
    };
    let spinner_or = move |key: &'static str, icon: &'static str| {
        move || if busy.get() == Some(key) { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name=icon class="h-4 w-4"/> }.into_any() }
    };
    view! {
        {move || {
            let s = state.get().unwrap_or_default();
            match (s.name.clone(), s.login.clone()) {
                (Some(name), _) => view! {
                    <Card title="Simkl" hint=t("settings.simkl_connected_hint")>
                        <div class="flex items-center gap-4">
                            {s.avatar.clone().map(|p| view! { <img src=p class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                            <div class="min-w-0 flex-1">
                                <p class="font-medium">{if name.is_empty() { t("settings.connected").to_string() } else { name }}</p>
                                <p class="text-xs text-muted">{match s.pending { 0 => t("settings.all_sent").to_string(), 1 => t("settings.one_pending_send").to_string(), n => tf("settings.n_pending_send", &[&n.to_string()]) }}</p>
                                {sync_line(s.sync.clone())}
                            </div>
                            <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| run("sync", Some("settings.simkl_sent"), Box::pin(ipc::simkl_sync_now()))>{spinner_or("sync", "refresh")}{t("settings.sync_now")}</button>
                            <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                        </div>
                        <Row label=t("settings.simkl_copy") hint=t("settings.simkl_copy_hint")>
                            {move || if confirm_copy.get() {
                                view! {
                                    <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                    <button class=BTN_PRIMARY on:click=move |_| { confirm_copy.set(false); run("copy", Some("settings.simkl_copied"), Box::pin(ipc::simkl_copy_library())) }>{t("settings.copy_everything")}</button>
                                }.into_any()
                            } else {
                                view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}{t("settings.copy")}</button> }.into_any()
                            }}
                        </Row>
                    </Card>
                }.into_any(),
                (None, Some(pending)) => {
                    let url = pending.url.clone();
                    view! {
                        <Card title="Simkl" hint=t("settings.simkl_code_hint")>
                            <div class="flex flex-wrap items-center gap-4">
                                <code class="rounded-xl bg-raised px-4 py-2 font-mono text-2xl tracking-[0.2em] select-all">{pending.user_code.clone()}</code>
                                <button class=BTN_PRIMARY on:click=move |_| open(&url)>{tf("settings.open", &["Simkl"])}</button>
                                <button class=BTN_GHOST on:click=move |_| run("cancel", None, Box::pin(ipc::simkl_cancel_login()))>{t("action.cancel")}</button>
                            </div>
                            <p class="flex items-center gap-2 text-xs text-muted"><Spinner class="h-3 w-3"/>{t("settings.simkl_waiting")}</p>
                        </Card>
                    }.into_any()
                }
                (None, None) => view! {
                    <Card title="Simkl" hint=t("settings.simkl_hint")>
                        <div class="flex flex-wrap items-center gap-3">
                            <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() || busy.get().is_some() on:click=login>
                                {move || (busy.get() == Some("login")).then(|| view! { <Spinner class="h-4 w-4"/> })}
                                {tf("settings.login_with", &["Simkl"])}
                            </button>
                            <Show when=move || client_id.get().trim().is_empty()>
                                <span class="text-xs text-muted">{t("settings.client_id_first")}</span>
                            </Show>
                        </div>
                        <div class="border-t border-border pt-4">
                            <p class="mb-2 text-xs text-muted">{t("settings.simkl_client_hint")}</p>
                            <div class="flex gap-2">
                                <input class=INPUT placeholder=t("settings.client_id") prop:value=move || client_id.get()
                                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.simkl_client_id = v); load(); }/>
                                <button class=BTN on:click=move |_| open("https://simkl.com/settings/developer/")>{tf("settings.open", &["Simkl"])}</button>
                            </div>
                        </div>
                    </Card>
                }.into_any(),
            }
        }}
    }
}

#[component]
fn MalCard() -> impl IntoView {
    let toast = toasts();
    let state = RwSignal::new(None::<MalState>);
    let client_id = setting(|s| s.mal_client_id.clone());
    let code = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<&'static str>);
    let confirm_copy = RwSignal::new(false);

    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(s) = ipc::mal_state().await {
                state.try_set(Some(s));
            }
        });
    };
    load();
    ipc::on_event_scoped("auth-changed", move |_| load());
    ipc::on_event_scoped("library-changed", move |_| load());
    ipc::on_event_scoped("sync-changed", move |_| load());

    let login = move |_| {
        leptos::task::spawn_local(async move {
            let res = if ipc::is_tauri() {
                ipc::mal_login().await
            } else {
                ipc::mal_login_url().await.map(|u| {
                    let _ = window().open_with_url_and_target(&u, "_blank");
                })
            };
            if let Err(e) = res {
                toast.error(e);
            }
        });
    };
    let finish = move |_| {
        let input = code.get_untracked();
        if input.trim().is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            match ipc::mal_finish_login(&input).await {
                Ok(()) => {
                    code.try_set(String::new());
                    load();
                }
                Err(e) => toast.error(e),
            }
        });
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::mal_logout().await {
                Ok(()) => load(),
                Err(e) => toast.error(e),
            }
        });
    };
    let sync = move |_| {
        busy.set(Some("sync"));
        leptos::task::spawn_local(async move {
            match ipc::mal_sync_now().await {
                Ok(s) => {
                    state.try_set(Some(s));
                    toast.info(t("settings.mal_sent"));
                }
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
        });
    };
    let import = move |_| {
        busy.set(Some("import"));
        leptos::task::spawn_local(async move {
            match ipc::mal_import().await {
                Ok(0) => toast.info(t("settings.mal_import_none")),
                Ok(n) => toast.info(tf("settings.mal_imported", &[&n.to_string()])),
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
            load();
        });
    };
    let copy = move |_| {
        confirm_copy.set(false);
        busy.set(Some("copy"));
        leptos::task::spawn_local(async move {
            match ipc::mal_copy_library().await {
                Ok(s) => {
                    state.try_set(Some(s));
                    toast.info(t("settings.mal_copied"));
                }
                Err(e) => toast.error(e),
            }
            busy.try_set(None);
        });
    };
    let open_api = move |_| {
        let _ = window().open_with_url_and_target("https://myanimelist.net/apiconfig", "_blank");
    };
    let spinner_or = move |key: &'static str, icon: &'static str| {
        move || if busy.get() == Some(key) { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name=icon class="h-4 w-4"/> }.into_any() }
    };

    view! {
        {move || match state.get().and_then(|s| s.name.clone().map(|n| (n, s))) {
            Some((name, s)) => view! {
                <Card title="MyAnimeList" hint=t("settings.mal_connected_hint")>
                    <div class="flex items-center gap-4">
                        {s.picture.clone().map(|p| view! { <img src=p class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{if name.is_empty() { t("settings.connected").to_string() } else { name }}</p>
                            <p class="text-xs text-muted">{match s.pending { 0 => t("settings.all_sent").to_string(), 1 => t("settings.one_pending_send").to_string(), n => tf("settings.n_pending_send", &[&n.to_string()]) }}</p>
                            {sync_line(s.sync.clone())}
                        </div>
                        <button class=BTN disabled=move || busy.get().is_some() on:click=sync>{spinner_or("sync", "refresh")}{t("settings.sync_now")}</button>
                        <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                    </div>
                    <div class="border-t border-border pt-4">
                        <Row label=tf("settings.import_from", &["MyAnimeList"]) hint=t("settings.mal_import_hint")>
                            <button class=BTN disabled=move || busy.get().is_some() on:click=import>{spinner_or("import", "download")}{t("settings.import")}</button>
                        </Row>
                    </div>
                    <Row label=t("settings.mal_copy") hint=t("settings.mal_copy_hint")>
                        {move || if confirm_copy.get() {
                            view! {
                                <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                <button class=BTN_PRIMARY on:click=copy>{t("settings.copy_everything")}</button>
                            }.into_any()
                        } else {
                            view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}{t("settings.copy")}</button> }.into_any()
                        }}
                    </Row>
                </Card>
            }.into_any(),
            None => view! {
                <Card title="MyAnimeList" hint=t("settings.mal_hint")>
                    <div class="flex flex-wrap items-center gap-3">
                        <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() on:click=login>{tf("settings.login_with", &["MyAnimeList"])}</button>
                        <Show when=move || client_id.get().trim().is_empty()>
                            <span class="text-xs text-muted">{t("settings.client_id_first")}</span>
                        </Show>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">{t("settings.mal_code_hint")}</p>
                        <div class="flex gap-2">
                            <input class=INPUT placeholder="yomimi://mal?code=…" prop:value=move || code.get() on:input=move |e| code.set(event_target_value(&e))/>
                            <button class=BTN on:click=finish>{t("settings.connect")}</button>
                        </div>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">{t("settings.mal_client_hint")}</p>
                        <div class="flex gap-2">
                            <input class=INPUT placeholder=t("settings.client_id") prop:value=move || client_id.get()
                                on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.mal_client_id = v); load(); }/>
                            <button class=BTN on:click=open_api>{tf("settings.open", &["MyAnimeList"])}</button>
                        </div>
                    </div>
                </Card>
            }.into_any(),
        }}
    }
}

// ---- playback & torrents -----------------------------------------------------------------

pub(crate) fn reject_input(e: &leptos::ev::Event, keep: String, why: &str) {
    toasts().error(why.to_string());
    event_target::<web_sys::HtmlInputElement>(e).set_value(&keep);
}

fn ratio_input() -> impl IntoView {
    let value = setting(|s| s.seed_ratio_limit);
    view! {
        <input class="h-10 w-28 rounded-xl border border-border bg-bg px-3 text-sm focus:border-accent focus:outline-none" type="number" min="0" step="0.1" placeholder=t("settings.no_limit")
            prop:value=move || value.get().map(|v| v.to_string()).unwrap_or_default()
            on:change=move |e| {
                let text = event_target_value(&e);
                if text.trim().is_empty() {
                    update_settings(|s| s.seed_ratio_limit = None);
                    return;
                }
                match text.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0) {
                    Some(v) => update_settings(move |s| s.seed_ratio_limit = Some(v)),
                    None => reject_input(&e, value.get_untracked().map(|v| v.to_string()).unwrap_or_default(), t("settings.ratio_invalid")),
                }
            }/>
        <span class="text-xs text-faint">{t("settings.times_size")}</span>
    }
}

fn limit_input(value: Signal<Option<u32>>, set: fn(&mut Settings, Option<u32>)) -> impl IntoView {
    view! {
        <input class="h-10 w-28 rounded-xl border border-border bg-bg px-3 text-sm focus:border-accent focus:outline-none" type="number" min="0" placeholder=t("settings.unlimited")
            prop:value=move || value.get().map(|v| v.to_string()).unwrap_or_default()
            on:change=move |e| {
                let text = event_target_value(&e);
                if text.trim().is_empty() {
                    update_settings(move |s| set(s, None));
                    return;
                }
                match text.trim().parse::<u32>().ok().filter(|v| *v > 0) {
                    Some(v) => update_settings(move |s| set(s, Some(v))),
                    None => reject_input(&e, value.get_untracked().map(|v| v.to_string()).unwrap_or_default(), t("settings.speed_invalid")),
                }
            }/>
        <span class="text-xs text-faint">{t("settings.kbps")}</span>
    }
}

#[component]
fn PlaybackSection() -> impl IntoView {
    let toast = toasts();
    let detecting = RwSignal::new(false);
    let encoder = setting(|s| s.hw_encoder.clone());
    let detect = move |_| {
        detecting.set(true);
        leptos::task::spawn_local_scoped(async move {
            match ipc::detect_encoder().await {
                Ok(e) => {
                    let label = e.clone().unwrap_or_else(|| t("settings.encoder_software").into());
                    update_settings(move |s| s.hw_encoder = e);
                    toast.info(tf("settings.using", &[&label]));
                }
                Err(e) => toast.error(e),
            }
            detecting.set(false);
        });
    };
    let choose_dir = move |_| {
        leptos::task::spawn_local_scoped(async move {
            match ipc::choose_folder().await {
                Ok(Some(p)) => {
                    update_settings(move |s| s.download_dir = Some(p));
                    toast.info(t("settings.download_dir_restart"));
                }
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };

    view! {
        <Card title=t("settings.playback")>
            <Row label=t("settings.preferred_resolution") hint=t("settings.preferred_resolution_hint")>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.preferred_resolution = v) }>
                    {["2160", "1080", "720", "480"].into_iter().map(|r| view! {
                        <option value=r selected=move || setting(|s| s.preferred_resolution.clone()).get() == r>{format!("{r}p")}</option>
                    }).collect_view()}
                </select>
            </Row>
            <SwitchRow label=t("settings.autoplay_next") value=setting(|s| s.autoplay_next) set=|s, v| s.autoplay_next = v/>
            <SwitchRow label=t("settings.skip_filler") hint=t("settings.skip_filler_hint") value=setting(|s| s.skip_filler) set=|s, v| s.skip_filler = v/>
            <SwitchRow label=t("settings.auto_skip_intro") hint=t("settings.auto_skip_intro_hint") value=setting(|s| s.auto_skip_intro) set=|s, v| s.auto_skip_intro = v/>
            <Row label=t("settings.video_encoder") hint=t("settings.video_encoder_hint")>
                <span class="text-xs text-muted">{move || encoder.get().unwrap_or_else(|| t("settings.auto").into())}</span>
                <button class=BTN disabled=move || detecting.get() on:click=detect>
                    {move || detecting.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                    {t("settings.detect")}
                </button>
            </Row>
        </Card>
        <TorrentSitesCard/>
        <ExternalPlayerCard/>
        <TorrentClientCard/>
        <DebridCard/>
        <JimakuCard/>
        <DiscordCard/>
        <Card title=t("settings.torrents") hint=t("settings.seeding_hint")>
            <SwitchRow label=t("settings.seed_after") value=setting(|s| s.seeding_enabled) set=|s, v| s.seeding_enabled = v/>
            <Show when=move || setting(|s| s.seeding_enabled).get()>
                <Row label=t("settings.seed_ratio") hint=t("settings.seed_ratio_hint")>
                    {ratio_input()}
                </Row>
            </Show>
            <SwitchRow label=t("settings.keep_after_watch") hint=t("settings.keep_after_watch_hint") value=setting(|s| s.keep_torrents_after_watch) set=|s, v| s.keep_torrents_after_watch = v/>
            <Row label=t("settings.download_limit")>{limit_input(setting(|s| s.download_limit_kbps), |s, v| s.download_limit_kbps = v)}</Row>
            <Row label=t("settings.upload_limit")>{limit_input(setting(|s| s.upload_limit_kbps), |s, v| s.upload_limit_kbps = v)}</Row>
            <Row label=t("settings.download_folder")>
                {move || {
                    let dir = setting(|s| s.download_dir.clone()).get().unwrap_or_else(|| t("settings.download_folder_default").into());
                    view! { <span class="max-w-xs truncate text-xs text-faint" title=dir.clone()>{dir.clone()}</span> }
                }}
                <button class=BTN on:click=choose_dir><Icon name="folder" class="h-4 w-4"/>{t("settings.change")}</button>
            </Row>
        </Card>
    }
}

#[component]
fn TorrentSitesCard() -> impl IntoView {
    let toast = toasts();
    let sites = setting(|s| s.torrent_search.sites.clone());
    let new_kind = RwSignal::new(SiteKind::Nyaa);
    let new_url = RwSignal::new(String::new());
    let testing = RwSignal::new(None::<usize>);
    let add = move || {
        let url = new_url.get_untracked().trim().to_string();
        if url.is_empty() {
            return;
        }
        let site = TorrentSite { kind: new_kind.get_untracked(), url, enabled: true };
        if sites.get_untracked().iter().any(|s| s.host() == site.host()) {
            toast.error(t("settings.site_exists"));
            return;
        }
        new_url.set(String::new());
        update_settings(move |s| s.torrent_search.sites.push(site));
    };
    let test = move |i: usize, site: TorrentSite| {
        testing.set(Some(i));
        leptos::task::spawn_local_scoped(async move {
            match ipc::test_torrent_site(&site).await {
                Ok(n) => toast.info(tf("settings.site_works", &[&site.host(), &n.to_string()])),
                Err(e) => toast.error(e),
            }
            testing.set(None);
        });
    };
    view! {
        <Card title=t("settings.torrent_sites") hint=t("settings.torrent_sites_hint")>
            {move || {
                let list = sites.get();
                if list.is_empty() {
                    return view! { <p class="text-sm text-muted">{t("settings.no_sites")}</p> }.into_any();
                }
                view! {
                    <div class="-my-2 flex flex-col divide-y divide-border">
                        {list.into_iter().enumerate().map(|(i, site)| {
                            let enabled = site.enabled;
                            let s2 = site.clone();
                            view! {
                                <div class="flex items-center gap-3 py-2">
                                    <div class="min-w-0 flex-1">
                                        <p class="truncate text-sm" title=site.url.clone()>{site.host()}</p>
                                        <p class="text-xs text-faint">{site.kind.label()}</p>
                                    </div>
                                    <button class=BTN disabled=move || testing.get().is_some() on:click=move |_| test(i, s2.clone())>
                                        {move || (testing.get() == Some(i)).then(|| view! { <Spinner class="h-4 w-4"/> })}
                                        {t("settings.test")}
                                    </button>
                                    <Toggle value=Signal::derive(move || enabled) on_change=Callback::new(move |v| update_settings(move |s| {
                                        if let Some(site) = s.torrent_search.sites.get_mut(i) {
                                            site.enabled = v;
                                        }
                                    }))/>
                                    <button class=BTN_GHOST title=t("action.remove") on:click=move |_| update_settings(move |s| {
                                        if i < s.torrent_search.sites.len() {
                                            s.torrent_search.sites.remove(i);
                                        }
                                    })>
                                        <Icon name="trash" class="h-4 w-4"/>
                                    </button>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
            <div class="flex flex-wrap gap-2 border-t border-border pt-4">
                <select class=SELECT on:change=move |e| new_kind.set(SiteKind::parse(&event_target_value(&e)))>
                    {SiteKind::ALL.into_iter().map(|k| view! { <option value=k.as_str() selected=move || new_kind.get() == k>{k.label()}</option> }).collect_view()}
                </select>
                <input class=INPUT style="flex:1 1 14rem" placeholder="https://…" prop:value=move || new_url.get()
                    on:input=move |e| new_url.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { add() }/>
                <button class=BTN_PRIMARY on:click=move |_| add()>{t("settings.add")}</button>
            </div>
            <Row label=t("settings.prefer_groups") hint=t("settings.prefer_groups_hint")>
                <input class=format!("{INPUT} w-48") prop:value=move || setting(|s| s.torrent_search.prefer_groups.clone()).get()
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.torrent_search.prefer_groups = v) }/>
            </Row>
            <Row label=t("settings.avoid_groups") hint=t("settings.avoid_groups_hint")>
                <input class=format!("{INPUT} w-48") prop:value=move || setting(|s| s.torrent_search.avoid_groups.clone()).get()
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.torrent_search.avoid_groups = v) }/>
            </Row>
        </Card>
    }
}

#[component]
fn ExternalPlayerCard() -> impl IntoView {
    let toast = toasts();
    let kind = setting(|s| s.external_player.kind.clone());
    let path = move || {
        setting(|s| match s.external_player.kind.as_str() {
            "mpv" => s.external_player.mpv_path.clone(),
            "vlc" => s.external_player.vlc_path.clone(),
            "mpc-hc" => s.external_player.mpc_path.clone(),
            _ => String::new(),
        })
    };
    let set_path = |s: &mut Settings, v: String| match s.external_player.kind.as_str() {
        "mpv" => s.external_player.mpv_path = v,
        "vlc" => s.external_player.vlc_path = v,
        "mpc-hc" => s.external_player.mpc_path = v,
        _ => {}
    };
    let browse = move |_| {
        leptos::task::spawn_local_scoped(async move {
            match ipc::choose_program().await {
                Ok(Some(p)) => update_settings(move |s| set_path(s, p)),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    view! {
        <Card title=t("settings.external_player") hint=t("settings.external_player_hint")>
            <Row label=t("settings.player")>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.external_player.kind = v) }>
                    {[("", t("settings.builtin_player")), ("mpv", "mpv"), ("vlc", "VLC"), ("mpc-hc", "MPC-HC / MPC-BE")].into_iter().map(|(v, l)| view! {
                        <option value=v selected=move || kind.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !kind.get().is_empty()>
                <Row label=t("settings.program") hint=t("settings.program_hint")>
                    <input class=INPUT style="width: 18rem" placeholder=t("settings.auto_detect") prop:value=move || path().get()
                        on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| set_path(s, v)) }/>
                    <button class=BTN on:click=browse><Icon name="folder" class="h-4 w-4"/>{t("settings.browse")}</button>
                </Row>
            </Show>
            <Show when=move || kind.get() == "mpc-hc">
                <Row label=t("settings.mpc_port") hint=t("settings.mpc_port_hint")>
                    <input class=INPUT style="width: 7rem" type="number" prop:value=move || setting(|s| s.external_player.mpc_port).get().to_string()
                        on:change=move |e| {
                            match event_target_value(&e).trim().parse::<u16>() {
                                Ok(v) if v > 0 => update_settings(move |s| s.external_player.mpc_port = v),
                                _ => reject_input(&e, setting(|s| s.external_player.mpc_port).get_untracked().to_string(), t("settings.mpc_port_invalid")),
                            }
                        }/>
                </Row>
            </Show>
        </Card>
    }
}

#[component]
fn TorrentClientCard() -> impl IntoView {
    let toast = toasts();
    let kind = setting(|s| s.torrent_client.kind.clone());
    let ctx = expect_context::<AppSettings>().0;
    let testing = RwSignal::new(false);
    let text_row = |label: &'static str, hint: &'static str, placeholder: Signal<String>, get: fn(&Settings) -> String, set: fn(&mut Settings, String), password: bool| {
        view! {
            <Row label=label hint=hint>
                <input class=INPUT style="width: 16rem" type=if password { "password" } else { "text" } placeholder=move || placeholder.get()
                    prop:value=move || setting(get).get()
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| set(s, v)) }/>
            </Row>
        }
    };
    let test = move |_| {
        let Some(cfg) = ctx.get_untracked().map(|s| s.torrent_client) else { return };
        testing.set(true);
        leptos::task::spawn_local(async move {
            match ipc::test_torrent_client(&cfg).await {
                Ok(v) => toast.info(tf("settings.connected_to", &[&v])),
                Err(e) => toast.error(e),
            }
            testing.set(false);
        });
    };
    let default_url = Signal::derive(move || yomimi_core::TorrentClient::default_url(&kind.get()).to_string());
    let none = Signal::derive(String::new);
    let client_default = t("settings.client_default");
    view! {
        <Card title=t("settings.torrent_client") hint=t("settings.torrent_client_hint")>
            <Row label=t("settings.client")>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.torrent_client.kind = v) }>
                    {[("", t("settings.none")), ("qbittorrent", "qBittorrent"), ("transmission", "Transmission")].into_iter().map(|(v, l)| view! {
                        <option value=v selected=move || kind.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !kind.get().is_empty()>
                {text_row(t("settings.address"), t("settings.address_hint"), default_url, |s| s.torrent_client.url.clone(), |s, v| s.torrent_client.url = v, false)}
                {text_row(t("settings.username"), t("settings.username_hint"), none, |s| s.torrent_client.username.clone(), |s, v| s.torrent_client.username = v, false)}
                {text_row(t("settings.password"), "", none, |s| s.torrent_client.password.clone(), |s, v| s.torrent_client.password = v, true)}
                {text_row(t("settings.category"), t("settings.category_hint"), none, |s| s.torrent_client.category.clone(), |s, v| s.torrent_client.category = v, false)}
                {text_row(t("settings.save_to"), t("settings.save_to_hint"), Signal::derive(move || client_default.to_string()), |s| s.torrent_client.save_path.clone(), |s, v| s.torrent_client.save_path = v, false)}
                <SwitchRow label=t("settings.use_for_auto") value=setting(|s| s.torrent_client.use_for_auto) set=|s, v| s.torrent_client.use_for_auto = v/>
                <SwitchRow label=t("settings.rescan_on_finish") value=setting(|s| s.torrent_client.rescan_on_finish) set=|s, v| s.torrent_client.rescan_on_finish = v/>
                <div class="flex justify-end">
                    <button class=BTN disabled=move || testing.get() on:click=test>
                        {move || testing.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                        {t("settings.test_connection")}
                    </button>
                </div>
            </Show>
        </Card>
    }
}

#[component]
fn JimakuCard() -> impl IntoView {
    let toast = toasts();
    let has = LocalResource::new(ipc::jimaku_has_key);
    let key = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let save = move || {
        let k = key.get_untracked();
        if saving.get_untracked() || k.trim().is_empty() {
            return;
        }
        saving.set(true);
        leptos::task::spawn_local(async move {
            match ipc::jimaku_set_key(&k).await {
                Ok(()) => {
                    key.set(String::new());
                    toast.info(t("settings.jimaku_saved"));
                    has.refetch();
                }
                Err(e) => toast.error(e),
            }
            saving.set(false);
        });
    };
    let remove = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::jimaku_clear_key().await;
            has.refetch();
        });
    };
    view! {
        <Card title="Jimaku" hint=t("settings.jimaku_hint")>
            {move || if has.get().and_then(|r| r.ok()).unwrap_or(false) {
                view! {
                    <Row label=t("settings.api_key") hint=t("settings.jimaku_ready")>
                        <button class=BTN_GHOST on:click=remove>{t("settings.remove_key")}</button>
                    </Row>
                }.into_any()
            } else {
                view! {
                    <Row label=t("settings.api_key") hint=t("settings.jimaku_key_hint")>
                        <button class=BTN_GHOST on:click=move |_| { let _ = window().open_with_url_and_target("https://jimaku.cc/account", "_blank"); }>
                            <Icon name="link" class="h-4 w-4"/>
                            {t("settings.get_key")}
                        </button>
                        <input class=INPUT style="width: 16rem" type="password" placeholder=t("settings.paste_key") prop:value=move || key.get() on:input=move |e| key.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { save() }/>
                        <button class=BTN disabled=move || saving.get() || key.get().trim().is_empty() on:click=move |_| save()>
                            {move || saving.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                            {t("action.save")}
                        </button>
                    </Row>
                }.into_any()
            }}
        </Card>
    }
}

#[component]
fn DebridCard() -> impl IntoView {
    let toast = toasts();
    let provider = setting(|s| s.debrid.provider.clone());
    let key = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let account = LocalResource::new(move || {
        provider.track();
        ipc::debrid_account()
    });
    let save_key = move || {
        let p = provider.get_untracked();
        let k = key.get_untracked();
        if saving.get_untracked() || k.trim().is_empty() {
            return;
        }
        saving.set(true);
        leptos::task::spawn_local(async move {
            match ipc::debrid_set_key(&p, &k).await {
                Ok(a) => {
                    key.set(String::new());
                    toast.info(tf("settings.connected_as", &[&a.provider, &a.username]));
                    account.refetch();
                }
                Err(e) => toast.error(e),
            }
            saving.set(false);
        });
    };
    let confirm_forget = RwSignal::new(false);
    let forget = move |_| {
        if !confirm_forget.get_untracked() {
            confirm_forget.set(true);
            return;
        }
        confirm_forget.set(false);
        let p = provider.get_untracked();
        leptos::task::spawn_local(async move {
            match ipc::debrid_clear_key(&p).await {
                Ok(_) => toast.info(t("settings.key_removed")),
                Err(e) => toast.error(tf("settings.key_remove_failed", &[&e])),
            }
            account.refetch();
        });
    };
    let remove_button = move || view! {
        <button class=move || if confirm_forget.get() { BTN_DANGER } else { BTN_GHOST } on:click=forget>{move || if confirm_forget.get() { t("settings.click_again_remove") } else { t("settings.remove_key") }}</button>
    };
    let key_url = move || match provider.get().as_str() {
        "realdebrid" => "real-debrid.com/apitoken",
        "torbox" => "torbox.app/settings",
        "premiumize" => "www.premiumize.me/account",
        "debridlink" => "debrid-link.com/webapp/apikey",
        _ => "alldebrid.com/apikeys",
    };
    let open_key_page = move |_| {
        let _ = window().open_with_url_and_target(&format!("https://{}", key_url()), "_blank");
    };
    view! {
        <Card title=t("settings.debrid") hint=t("settings.debrid_hint")>
            <Row label=t("settings.service")>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.debrid.provider = v) }>
                    {std::iter::once(("", t("settings.none"))).chain(yomimi_core::DEBRID_SERVICES.iter().copied()).map(|(v, l)| view! {
                        <option value=v selected=move || provider.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !provider.get().is_empty()>
                {move || match account.get() {
                    None => view! {
                        <Row label=t("settings.account_label") hint=t("settings.checking_account")>
                            <Spinner class="h-4 w-4"/>
                        </Row>
                    }.into_any(),
                    Some(Ok(Some(a))) => {
                        let hint = format!("{}{}", if a.premium { t("settings.premium") } else { t("settings.not_premium") }, a.expires.map(|e| tf("settings.until", &[&e])).unwrap_or_default());
                        view! {
                            <Row label=t("settings.account_label") hint=hint>
                                <span class="text-sm text-muted">{a.username}</span>
                                {remove_button()}
                            </Row>
                        }.into_any()
                    }
                    Some(Err(e)) => view! {
                        <Row label=t("settings.account_label") hint=e>
                            <button class=BTN on:click=move |_| account.refetch()>
                                <Icon name="refresh" class="h-4 w-4"/>
                                {t("action.retry")}
                            </button>
                            {remove_button()}
                        </Row>
                    }.into_any(),
                    Some(Ok(None)) => view! {
                        <Row label=t("settings.api_key") hint=t("settings.api_key_hint")>
                            <button class=BTN_GHOST on:click=open_key_page>
                                <Icon name="link" class="h-4 w-4"/>
                                {t("settings.get_key")}
                            </button>
                            <input class=INPUT style="width: 16rem" type="password" placeholder=t("settings.paste_key") prop:value=move || key.get() on:input=move |e| key.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { save_key() }/>
                            <button class=BTN disabled=move || saving.get() || key.get().trim().is_empty() on:click=move |_| save_key()>
                                {move || saving.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                                {t("settings.connect")}
                            </button>
                        </Row>
                    }.into_any(),
                }}
                <SwitchRow label=t("settings.debrid_stream") hint=t("settings.debrid_stream_hint") value=setting(|s| s.debrid.stream) set=|s, v| s.debrid.stream = v/>
                <SwitchRow label=t("settings.use_for_auto") value=setting(|s| s.debrid.use_for_auto) set=|s, v| s.debrid.use_for_auto = v/>
                <Row label=t("settings.debrid_wait") hint=t("settings.debrid_wait_hint")>
                    <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(90); update_settings(move |s| s.debrid.wait_seconds = v) }>
                        {[(30u32, t("settings.wait_30s")), (90, t("settings.wait_90s")), (300, t("settings.wait_5m")), (900, t("settings.wait_15m"))].into_iter().map(|(v, l)| view! {
                            <option value=v.to_string() selected=move || setting(|s| s.debrid.wait_seconds).get() == v>{l}</option>
                        }).collect_view()}
                    </select>
                </Row>
            </Show>
        </Card>
    }
}

#[component]
fn DiscordCard() -> impl IntoView {
    let enabled = setting(|s| s.discord.enabled);
    view! {
        <Card title="Discord" hint=t("settings.discord_hint")>
            <SwitchRow label="Rich Presence" value=enabled set=|s, v| s.discord.enabled = v/>
            <Show when=move || enabled.get()>
                <SwitchRow label=t("settings.discord_manga") value=setting(|s| s.discord.show_reading) set=|s, v| s.discord.show_reading = v/>
                <Row label=t("settings.discord_app_id") hint=t("settings.discord_app_id_hint")>
                    <input class=INPUT style="width: 14rem" placeholder="123456789012345678" prop:value=move || setting(|s| s.discord.client_id.clone()).get()
                        on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.discord.client_id = v) }/>
                </Row>
            </Show>
        </Card>
    }
}

#[component]
fn RemoteSection() -> impl IntoView {
    let toast = toasts();
    let status = LocalResource::new(ipc::remote_status);
    let password = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let enabled = setting(|s| s.remote.enabled);
    let save_password = move |_| {
        let pw = password.get_untracked();
        saving.set(true);
        leptos::task::spawn_local(async move {
            match ipc::remote_set_password(&pw).await {
                Ok(_) => {
                    password.set(String::new());
                    toast.info(t("settings.password_saved"));
                    status.refetch();
                }
                Err(e) => toast.error(e),
            }
            saving.set(false);
        });
    };
    let set_enabled = Callback::new(move |v: bool| {
        update_settings_then(move |s| s.remote.enabled = v, move || status.refetch());
    });
    view! {
        <Card title=t("settings.remote") hint=t("settings.remote_hint")>
            <Row label=t("settings.password") hint=t("settings.remote_password_hint")>
                <input class=INPUT style="width: 14rem" type="password" placeholder=move || if status.get().and_then(|r| r.ok()).is_some_and(|s| s.has_password) { t("settings.change_password") } else { t("settings.set_password") }
                    prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                <button class=BTN disabled=move || saving.get() || password.get().chars().count() < 6 on:click=save_password>{t("action.save")}</button>
            </Row>
            <Row label=t("settings.allow_remote")>
                <Toggle value=enabled on_change=set_enabled/>
            </Row>
            <Row label=t("settings.port") hint=t("settings.port_hint")>
                <input class=INPUT style="width: 7rem" type="number" prop:value=move || setting(|s| s.remote.port).get().to_string()
                    on:change=move |e| {
                        match event_target_value(&e).trim().parse::<u16>() {
                            Ok(v) if v >= 1024 => update_settings_then(move |s| s.remote.port = v, move || status.refetch()),
                            _ => reject_input(&e, setting(|s| s.remote.port).get_untracked().to_string(), t("settings.port_invalid")),
                        }
                    }/>
            </Row>
            {move || status.get().and_then(|r| r.ok()).map(|s| {
                if let Some(e) = s.error {
                    view! { <p class="text-sm text-danger">{e}</p> }.into_any()
                } else if s.running {
                    let opds = s.urls.first().map(|u| format!("{u}/opds"));
                    view! {
                        <div class="rounded-xl bg-raised p-4">
                            <p class="text-sm">{t("settings.remote_open")}</p>
                            <div class="mt-2 flex flex-col gap-1">
                                {s.urls.into_iter().map(|u| view! { <code class="select-all text-sm text-accent-fg">{u}</code> }).collect_view()}
                            </div>
                            <p class="mt-3 text-xs text-faint">{t("settings.remote_network_only")}</p>
                            <p class="mt-1 text-xs text-faint">{t("settings.remote_unencrypted")}</p>
                        </div>
                        {opds.map(|o| view! {
                            <div class="rounded-xl bg-raised p-4">
                                <p class="text-sm">{t("settings.opds")}</p>
                                <code class="mt-2 block select-all text-sm text-accent-fg">{o}</code>
                                <p class="mt-3 text-xs text-faint">{t("settings.opds_hint")}</p>
                            </div>
                        })}
                    }.into_any()
                } else if enabled.get() && !s.has_password {
                    view! { <p class="text-sm text-muted">{t("settings.remote_need_password")}</p> }.into_any()
                } else {
                    ().into_any()
                }
            })}
        </Card>
        <Card title=t("settings.watch_parties") hint=t("settings.watch_parties_hint")>
            <p class="text-xs text-faint">{t("settings.watch_parties_builtin")}</p>
        </Card>
    }
}

// ---- reader ------------------------------------------------------------------------------

#[component]
fn ReaderSection() -> impl IntoView {
    let prefs = setting(|s| s.default_reader);
    view! {
        <Card title=t("settings.reader") hint=t("settings.reader_hint")>
            <Row label=t("settings.layout")>
                <select class=SELECT on:change=move |e| {
                    let m = match event_target_value(&e).as_str() { "double" => ReaderMode::Double, "strip" => ReaderMode::Strip, _ => ReaderMode::Paged };
                    update_settings(move |s| s.default_reader.mode = m)
                }>
                    <option value="paged" selected=move || prefs.get().mode == ReaderMode::Paged>{t("reader.paged")}</option>
                    <option value="double" selected=move || prefs.get().mode == ReaderMode::Double>{t("reader.double")}</option>
                    <option value="strip" selected=move || prefs.get().mode == ReaderMode::Strip>{t("reader.strip")}</option>
                </select>
            </Row>
            <Row label=t("settings.fit")>
                <select class=SELECT on:change=move |e| {
                    let f = match event_target_value(&e).as_str() { "width" => ReaderFit::Width, "original" => ReaderFit::Original, _ => ReaderFit::Height };
                    update_settings(move |s| s.default_reader.fit = f)
                }>
                    <option value="height" selected=move || prefs.get().fit == ReaderFit::Height>{t("reader.fit_height")}</option>
                    <option value="width" selected=move || prefs.get().fit == ReaderFit::Width>{t("reader.fit_width")}</option>
                    <option value="original" selected=move || prefs.get().fit == ReaderFit::Original>{t("reader.original")}</option>
                </select>
            </Row>
            <Row label=t("settings.reading_direction")>
                <select class=SELECT on:change=move |e| {
                    let d = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    update_settings(move |s| s.default_reader.direction = d)
                }>
                    <option value="rtl" selected=move || prefs.get().direction == ReadingDirection::Rtl>{t("reader.rtl")}</option>
                    <option value="ltr" selected=move || prefs.get().direction == ReadingDirection::Ltr>{t("reader.ltr")}</option>
                </select>
            </Row>
            <SwitchRow label=t("settings.auto_next") hint=t("settings.auto_next_hint") value=setting(|s| s.default_reader.auto_next) set=|s, v| s.default_reader.auto_next = v/>
            <Row label=t("settings.scroll_speed") hint=t("settings.scroll_speed_hint")>
                <span class="w-10 text-right text-xs tabular-nums text-muted">{move || format!("{} / 10", prefs.get().scroll_speed)}</span>
                <input type="range" min="1" max="10" class="w-40 accent-[var(--accent-9)]" prop:value=move || prefs.get().scroll_speed.to_string()
                    on:change=move |e| {
                        let v = event_target_value(&e).parse::<u8>().unwrap_or(4).clamp(1, 10);
                        update_settings(move |s| s.default_reader.scroll_speed = v)
                    }/>
            </Row>
        </Card>
    }
}

#[component]
fn DownloadsSection() -> impl IntoView {
    let toast = toasts();
    let builtins = LocalResource::new(|| async { ipc::list_extensions().await.map(|v| v.into_iter().filter(|e| e.builtin).collect::<Vec<_>>()) });
    let d = setting(|s| s.downloads.clone());
    let toggle = move |id: String, v: bool| {
        leptos::task::spawn_local(async move {
            match ipc::toggle_extension(&id, v).await {
                Ok(()) => builtins.refetch(),
                Err(e) => toast.error(e),
            }
        });
    };
    let number = move |value: Signal<u8>, min: u8, max: u8, set: fn(&mut Settings, u8)| {
        view! {
            <input type="number" min=min.to_string() max=max.to_string() class=format!("{INPUT} w-20")
                prop:value=move || value.get().to_string()
                on:change=move |e| {
                    match event_target_value(&e).trim().parse::<u8>() {
                        Ok(v) if (min..=max).contains(&v) => update_settings(move |s| set(s, v)),
                        _ => reject_input(&e, value.get_untracked().to_string(), &tf("settings.whole_number", &[&min.to_string(), &max.to_string()])),
                    }
                }/>
        }
    };
    view! {
        <Card title=t("settings.builtin_sources") hint=t("settings.builtin_sources_hint")>
            {move || match builtins.get() {
                None => view! { <Spinner/> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) => list.into_iter().map(|e| {
                    let id = e.id.clone();
                    view! {
                        <Row label=e.name.clone() hint=t("settings.mangadex_hint")>
                            <Toggle value=Signal::derive(move || e.enabled) on_change=Callback::new(move |v| toggle(id.clone(), v))/>
                        </Row>
                    }
                }).collect_view().into_any(),
            }}
            <Row label=t("settings.mangadex_languages") hint=t("settings.mangadex_languages_hint")>
                <input class=format!("{INPUT} w-40") prop:value=move || setting(|s| s.mangadex.languages.clone()).get()
                    on:change=move |e| {
                        let v = event_target_value(&e).trim().to_string();
                        update_settings(move |s| s.mangadex.languages = v)
                    }/>
            </Row>
            <SwitchRow label=t("settings.mangadex_data_saver") hint=t("settings.mangadex_data_saver_hint") value=setting(|s| s.mangadex.data_saver) set=|s, v| s.mangadex.data_saver = v/>
        </Card>
        <Card title=t("settings.defaults") hint=t("settings.defaults_hint")>
            <Row label=t("settings.format")>
                <select class=SELECT on:change=move |e| {
                    let f = OutputFormat::parse(&event_target_value(&e));
                    update_settings(move |s| s.downloads.format = f)
                }>
                    {OutputFormat::ALL.into_iter().map(|f| view! { <option value=f.as_str() selected=move || d.get().format == f>{f.label()}</option> }).collect_view()}
                </select>
            </Row>
            <Row label=t("settings.files")>
                <select class=SELECT on:change=move |e| {
                    let g = Grouping::parse(&event_target_value(&e));
                    update_settings(move |s| s.downloads.grouping = g)
                }>
                    <option value="chapter" selected=move || d.get().grouping == Grouping::Chapter>{t("settings.group_chapter")}</option>
                    <option value="bundle" selected=move || d.get().grouping == Grouping::Bundle>{t("settings.group_bundle")}</option>
                    <option value="volume" selected=move || d.get().grouping == Grouping::Volume>{t("settings.group_volume")}</option>
                </select>
            </Row>
            <Row label=t("settings.reading_direction") hint=t("settings.download_direction_hint")>
                <select class=SELECT on:change=move |e| {
                    let v = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    update_settings(move |s| s.downloads.direction = v)
                }>
                    <option value="rtl" selected=move || d.get().direction == ReadingDirection::Rtl>{t("reader.rtl")}</option>
                    <option value="ltr" selected=move || d.get().direction == ReadingDirection::Ltr>{t("reader.ltr")}</option>
                </select>
            </Row>
            <Row label=t("settings.chapter_template")>
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().chapter_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.chapter_template = v) }/>
            </Row>
            <Row label=t("settings.bundle_template")>
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().bundle_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.bundle_template = v) }/>
            </Row>
            <Row label=t("settings.volume_template")>
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().volume_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.volume_template = v) }/>
            </Row>
            <p class="text-xs text-faint">{t("settings.template_placeholders")}</p>
            <SwitchRow label=t("settings.skip_existing") value=setting(|s| s.downloads.skip_existing) set=|s, v| s.downloads.skip_existing = v/>
            <SwitchRow label=t("settings.series_folder") hint=t("settings.series_folder_hint") value=setting(|s| s.downloads.series_folder) set=|s, v| s.downloads.series_folder = v/>
        </Card>
        <Card title=t("settings.speed") hint=t("settings.speed_hint")>
            <Row label=t("settings.files_at_once") hint=tf("settings.range", &["1", &MAX_CHAPTER_CONCURRENCY.to_string()])>{number(Signal::derive(move || d.get().chapter_concurrency), 1, MAX_CHAPTER_CONCURRENCY, |s, v| s.downloads.chapter_concurrency = v)}</Row>
            <Row label=t("settings.pages_at_once") hint=tf("settings.per_file_range", &["1", &MAX_PAGE_CONCURRENCY.to_string()])>{number(Signal::derive(move || d.get().page_concurrency), 1, MAX_PAGE_CONCURRENCY, |s, v| s.downloads.page_concurrency = v)}</Row>
            <Row label=t("settings.retries") hint=t("settings.retries_hint")>{number(Signal::derive(move || d.get().retries), 0, MAX_RETRIES, |s, v| s.downloads.retries = v)}</Row>
        </Card>
        {ipc::is_tauri().then(|| view! { <PostCommandCard/> })}
    }
}

#[component]
fn PostCommandCard() -> impl IntoView {
    let toast = toasts();
    let command = RwSignal::new(String::new());
    let touched = StoredValue::new(false);
    leptos::task::spawn_local(async move {
        if let Ok(c) = ipc::post_download_command().await
            && !touched.get_value()
        {
            command.set(c);
        }
    });
    let save = move |v: String| {
        leptos::task::spawn_local(async move {
            match ipc::set_post_download_command(&v).await {
                Ok(()) => {
                    command.set(v.trim().to_string());
                    toast.info(if v.trim().is_empty() { t("settings.post_cmd_cleared") } else { t("settings.post_cmd_saved") });
                }
                Err(e) => toast.error(tf("settings.post_cmd_failed", &[&e])),
            }
        });
    };
    view! {
        <Card title=t("settings.post_cmd") hint=t("settings.post_cmd_hint")>
            <input class=format!("{INPUT} font-mono") placeholder="cp \"$YOMIMI_FILE\" ~/Books/" prop:value=move || command.get()
                on:input=move |_| touched.set_value(true)
                on:change=move |e| save(event_target_value(&e))/>
            <p class="text-xs leading-relaxed text-faint">{t("settings.post_cmd_vars")}</p>
        </Card>
    }
}

#[component]
fn AppearanceSection() -> impl IntoView {
    let toast = toasts();
    let ctx = expect_context::<AppSettings>().0;
    let appearance = setting(|s| s.appearance.clone());
    let pick = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::choose_background().await {
                Ok(Some(s)) => ctx.set(Some(s)),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let clear = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::clear_background().await {
                Ok(s) => ctx.set(Some(s)),
                Err(e) => toast.error(e),
            }
        });
    };
    view! {
        <Card title=t("settings.accent") hint=t("settings.accent_hint")>
            <div class="flex flex-wrap gap-3">
                {ACCENTS.iter().map(|(id, c9, _, _)| {
                    let id = id.to_string();
                    let selected = { let id = id.clone(); move || appearance.get().accent == id };
                    let title = { let mut c = id.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() };
                    view! {
                        <button
                            title=title
                            class=move || if selected() {
                                "h-9 w-9 rounded-full ring-2 ring-text ring-offset-2 ring-offset-surface"
                            } else {
                                "h-9 w-9 rounded-full ring-1 ring-black/30 transition-transform duration-150 hover:scale-110"
                            }
                            style=format!("background:{c9}")
                            on:click=move |_| { let id = id.clone(); update_settings(move |s| s.appearance.accent = id) }
                        ></button>
                    }
                }).collect_view()}
            </div>
        </Card>
        <Card title=t("settings.background") hint=t("settings.background_hint")>
            <Row label=t("settings.image")>
                <Show when=move || appearance.get().background.is_some()>
                    <button class=BTN_GHOST on:click=clear>{t("action.remove")}</button>
                </Show>
                <button class=BTN on:click=pick>
                    {move || if appearance.get().background.is_some() { t("settings.change_ellipsis") } else { t("settings.choose_ellipsis") }}
                </button>
            </Row>
            <Show when=move || appearance.get().background.is_some()>
                <Row label=t("settings.visibility") hint=t("settings.visibility_hint")>
                    <input
                        type="range" min="5" max="80" step="5" class="w-40 accent-[var(--accent-9)]"
                        prop:value=move || appearance.get().background_opacity.to_string()
                        on:change=move |e| {
                            let v = event_target_value(&e).parse().unwrap_or(25);
                            update_settings(move |s| s.appearance.background_opacity = v)
                        }
                    />
                    <span class="w-10 text-right text-xs tabular-nums text-faint">{move || format!("{}%", appearance.get().background_opacity)}</span>
                </Row>
                <SwitchRow label=t("settings.blur") value=setting(|s| s.appearance.background_blur) set=|s, v| s.appearance.background_blur = v/>
            </Show>
        </Card>
    }
}

// ---- extensions --------------------------------------------------------------------------

#[component]
fn ExtensionsSection() -> impl IntoView {
    let toast = toasts();
    let installed = LocalResource::new(ipc::list_extensions);
    let url = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let repo_url = setting(|s| s.extension_repo.clone());
    let index = RwSignal::new(None::<Result<Vec<RepoExtension>, String>>);
    let show_nsfw = setting(|s| s.show_adult);

    let index_loading = RwSignal::new(false);
    let index_request = StoredValue::new(0u32);
    let load_index = move || {
        index_request.update_value(|n| *n += 1);
        if repo_url.get_untracked().trim().is_empty() {
            index.set(None);
            index_loading.set(false);
            return;
        }
        let request = index_request.get_value();
        index_loading.set(true);
        leptos::task::spawn_local(async move {
            let found = ipc::repo_index(None).await;
            if index_request.get_value() == request {
                index.set(Some(found));
                index_loading.set(false);
            }
        });
    };
    load_index();

    let install = move |u: String| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::install_extension_url(&u).await {
                Ok(e) => {
                    toast.info(tf("settings.installed_name", &[&e.name]));
                    url.set(String::new());
                    installed.refetch();
                }
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };
    let install_file = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::install_extension_file().await {
                Ok(Some(e)) => {
                    toast.info(tf("settings.installed_name", &[&e.name]));
                    installed.refetch();
                }
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let reload = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::reload_extensions().await {
                Ok(_) => installed.refetch(),
                Err(e) => toast.error(e),
            }
        });
    };

    view! {
        <div class="mb-5 rounded-xl bg-accent-bg px-4 py-3 text-xs leading-relaxed text-accent-fg">
            {t("settings.extensions_notice")}
        </div>
        <Card title=t("settings.installed_title")>
            {move || match installed.get() {
                None => view! { <Spinner/> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <p class="text-sm text-muted">{t("settings.no_extensions")}</p> }.into_any(),
                Some(Ok(list)) => view! {
                    <div class="-my-2 flex flex-col divide-y divide-border">
                        {list.into_iter().map(|e| view! { <ExtensionRow e=e on_change=Callback::new(move |_| installed.refetch())/> }).collect_view()}
                    </div>
                }.into_any(),
            }}
            <div class="flex flex-wrap gap-2 border-t border-border pt-4">
                <input class=INPUT style="flex:1 1 16rem" placeholder="https://…/source.lua" prop:value=move || url.get() on:input=move |e| url.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { install(url.get_untracked()) }/>
                <button class=BTN_PRIMARY disabled=move || busy.get() || url.get().trim().is_empty() on:click=move |_| install(url.get_untracked())>{t("action.install")}</button>
                <button class=BTN on:click=install_file><Icon name="file" class="h-4 w-4"/>{t("settings.from_file")}</button>
                <button class=BTN_GHOST title=t("settings.reload") on:click=reload><Icon name="refresh" class="h-4 w-4"/></button>
            </div>
        </Card>
        <Card title=t("settings.repository") hint=t("settings.repository_hint")>
            <div class="flex gap-2">
                <input class=INPUT placeholder="https://…/index.json" prop:value=move || repo_url.get()
                    on:change=move |e| {
                        let v = event_target_value(&e).trim().to_string();
                        update_settings_then(move |s| s.extension_repo = v, load_index);
                    }/>
                <button class=BTN title=t("settings.refresh_list") aria-label=t("settings.refresh_list") disabled=move || index_loading.get() on:click=move |_| load_index()><Icon name="refresh" class="h-4 w-4"/></button>
            </div>
            {move || match index.get() {
                None if index_loading.get() => view! { <Spinner/> }.into_any(),
                None => ().into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) => {
                    let installed_ids: Vec<(String, String)> = installed.get().and_then(|r| r.ok()).unwrap_or_default().into_iter().map(|e| (e.id, e.version)).collect();
                    let base = repo_url.get_untracked();
                    view! {
                        <div class="flex flex-col divide-y divide-border">
                            {list.into_iter().filter(|r| !r.nsfw || show_nsfw.get_untracked()).map(|r| {
                                let have = installed_ids.iter().find(|(id, _)| *id == r.id).map(|(_, v)| v.clone());
                                let file_url = resolve(&base, &r.file);
                                let (label, disabled) = match &have {
                                    None => (t("action.install"), false),
                                    Some(v) if *v != r.version => (t("settings.update"), false),
                                    Some(_) => (t("settings.installed"), true),
                                };
                                view! {
                                    <div class="flex items-center gap-3 py-2.5">
                                        <KindBadge kind=r.kind/>
                                        <div class="min-w-0 flex-1">
                                            <p class="truncate text-sm">{r.name.clone()}</p>
                                            <p class="text-xs text-faint">{format!("v{}", r.version)}{r.nsfw.then_some(" · 18+")}</p>
                                        </div>
                                        <button class=BTN disabled=move || disabled || busy.get() on:click=move |_| install(file_url.clone())>{label}</button>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
        </Card>
    }
}

fn resolve(index_url: &str, file: &str) -> String {
    if file.starts_with("http://") || file.starts_with("https://") {
        file.to_string()
    } else {
        let base = index_url.rsplit_once('/').map(|(b, _)| b).unwrap_or(index_url);
        format!("{base}/{}", file.trim_start_matches("./"))
    }
}

#[component]
fn KindBadge(kind: MediaKind) -> impl IntoView {
    let (label, icon) = match kind {
        MediaKind::Anime => (t("nav.anime"), "tv"),
        MediaKind::Manga => (t("nav.manga"), "book"),
    };
    view! {
        <span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-raised text-muted" title=label>
            <Icon name=icon class="h-4 w-4"/>
        </span>
    }
}

#[component]
fn ExtensionRow(e: ExtensionInfo, on_change: Callback<()>) -> impl IntoView {
    let toast = toasts();
    let builtin = e.builtin;
    let id = StoredValue::new(e.id.clone());
    let enabled = RwSignal::new(e.enabled);
    let confirm = RwSignal::new(false);
    let toggle = Callback::new(move |v: bool| {
        enabled.set(v);
        leptos::task::spawn_local(async move {
            if let Err(err) = ipc::toggle_extension(&id.get_value(), v).await {
                enabled.set(!v);
                toast.error(err);
            } else {
                on_change.run(());
            }
        });
    });
    let uninstall = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::uninstall_extension(&id.get_value()).await {
                Ok(()) => on_change.run(()),
                Err(err) => toast.error(err),
            }
        });
    };
    view! {
        <div class="py-3">
            <div class="flex items-center gap-3">
                <KindBadge kind=e.kind/>
                <div class="min-w-0 flex-1">
                    <p class="truncate text-sm">{e.name.clone()}</p>
                    <p class="text-xs text-faint">{format!("{} · v{}", e.id, e.version)}</p>
                </div>
                <Show when=move || builtin fallback=move || ()>
                    <span class="rounded-md bg-raised px-1.5 py-0.5 text-[11px] font-medium text-muted">{t("settings.built_in")}</span>
                </Show>
                <Show when=move || confirm.get() fallback=move || (!builtin).then(|| view! {
                    <button class=BTN_GHOST title=t("settings.uninstall") on:click=move |_| confirm.set(true)><Icon name="trash" class="h-4 w-4"/></button>
                })>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>{t("action.cancel")}</button>
                    <button class="rounded-pill bg-danger/15 px-3 py-1.5 text-sm text-danger hover:bg-danger/25" on:click=uninstall>{t("settings.uninstall")}</button>
                </Show>
                <Toggle value=enabled.into() on_change=toggle/>
            </div>
            {e.error.clone().map(|err| view! { <p class="mt-2 rounded-lg bg-danger/10 px-3 py-2 font-mono text-xs text-danger">{err}</p> })}
        </div>
    }
}

// ---- data & general ---------------------------------------------------------------------

#[component]
fn DataSection() -> impl IntoView {
    let toast = toasts();
    let cache = LocalResource::new(ipc::page_cache_size);
    let cache_cleared = RwSignal::new(0u32);
    let language = setting(|s| s.language.clone());

    let export = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::export_data().await {
                Ok(Some(p)) => toast.info(tf("settings.saved_to", &[&p])),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let ctx = expect_context::<AppSettings>().0;
    let import = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::import_data().await {
                Ok(Some(n)) => {
                    toast.info(tf("settings.imported_entries", &[&n.to_string()]));
                    if let Ok(s) = ipc::get_settings().await {
                        let relabel = ctx.with_untracked(|c| c.as_ref().is_some_and(|c| c.language != s.language));
                        ctx.set(Some(s));
                        if relabel {
                            let _ = window().location().reload();
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let clear = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::clear_page_cache().await {
                Ok(()) => {
                    cache.refetch();
                    cache_cleared.update(|n| *n += 1);
                    toast.info(t("settings.cache_cleared"));
                }
                Err(e) => toast.error(tf("settings.cache_clear_failed", &[&e])),
            }
        });
    };

    view! {
        <Card title=t("settings.general")>
            <Row label=t("settings.language") hint=t("settings.language_hint")>
                <select class=SELECT on:change=move |e| {
                    let Some(mut s) = ctx.get_untracked() else { return };
                    s.language = event_target_value(&e);
                    leptos::task::spawn_local(async move {
                        match ipc::save_settings(&s).await {
                            Ok(_) => { let _ = window().location().reload(); }
                            Err(e) => toast.error(e),
                        }
                    });
                }>
                    {LANGUAGES.iter().map(|(code, name)| view! {
                        <option value=*code selected=move || language.get() == *code>{*name}</option>
                    }).collect_view()}
                </select>
            </Row>
            <SwitchRow label=t("settings.show_adult") value=setting(|s| s.show_adult) set=|s, v| s.show_adult = v/>
            <SwitchRow label=t("settings.offline") hint=t("settings.offline_hint") value=setting(|s| s.offline_mode) set=|s, v| s.offline_mode = v/>
            {ipc::is_tauri().then(|| view! {
                <SwitchRow label=t("settings.close_to_tray") hint=t("settings.close_to_tray_hint") value=setting(|s| s.close_to_tray) set=|s, v| s.close_to_tray = v/>
            })}
        </Card>
        <Card title=t("settings.data")>
            <Row label=t("settings.backup") hint=t("settings.backup_hint")>
                <button class=BTN on:click=export>{t("settings.export")}</button>
                <button class=BTN on:click=import>{t("settings.import")}</button>
            </Row>
            <Row label=t("settings.page_cache") hint=t("settings.page_cache_hint")>
                <span class="text-xs tabular-nums text-muted">{move || cache.get().and_then(|r| r.ok()).map(fmt_bytes).unwrap_or_default()}</span>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(2048); update_settings(move |s| s.page_cache_mb = v) }>
                    {[512u64, 1024, 2048, 4096, 8192].into_iter().map(|mb| view! {
                        <option value=mb.to_string() selected=move || setting(|s| s.page_cache_mb).get() == mb>{fmt_bytes(mb * 1024 * 1024)}</option>
                    }).collect_view()}
                </select>
                <button class=BTN on:click=clear>{t("settings.clear")}</button>
            </Row>
        </Card>
        <StorageCard on_clear_cache=Callback::new(move |_| cache.refetch()) cache_cleared=cache_cleared/>
        <DnsCard/>
    }
}

#[component]
fn StorageCard(on_clear_cache: Callback<()>, cache_cleared: RwSignal<u32>) -> impl IntoView {
    let toast = toasts();
    let usage = LocalResource::new(move || {
        cache_cleared.track();
        ipc::storage_usage()
    });
    let confirm = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let delete_series = move |name: String| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::delete_manga_series(&name).await {
                Ok(_) => {
                    toast.info(tf("settings.deleted_name", &[&name]));
                    confirm.set(None);
                    usage.refetch();
                }
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };
    let prune = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::prune_downloads().await {
                Ok(0) => toast.info(t("settings.prune_none")),
                Ok(n) => toast.info(tf("settings.pruned", &[&n.to_string()])),
                Err(e) => toast.error(e),
            }
        });
    };
    let clear_cache = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::clear_page_cache().await {
                Ok(()) => {
                    usage.refetch();
                    on_clear_cache.run(());
                }
                Err(e) => toast.error(e),
            }
        });
    };
    view! {
        <Card title=t("settings.storage") hint=t("settings.storage_hint")>
            {move || match usage.get() {
                None => view! { <div class="grid h-16 place-items-center"><Spinner/></div> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(u)) => {
                    let manga_total: u64 = u.manga.iter().map(|m| m.bytes).sum();
                    let parts = [
                        (t("settings.saved_chapters"), manga_total, "bg-accent"),
                        (t("settings.page_cache"), u.page_cache, "bg-sky-400"),
                        (t("settings.other_downloads"), u.other_downloads, "bg-emerald-400"),
                        (t("settings.database"), u.database, "bg-amber-400"),
                    ];
                    let total: u64 = parts.iter().map(|p| p.1).sum::<u64>().max(1);
                    view! {
                        <div>
                            <div class="flex h-2.5 overflow-hidden rounded-full bg-raised">
                                {parts.iter().filter(|p| p.1 > 0).map(|(_, b, c)| view! {
                                    <div class=*c style=format!("width: {:.2}%", *b as f64 / total as f64 * 100.0)></div>
                                }).collect_view()}
                            </div>
                            <div class="mt-3 grid grid-cols-2 gap-x-6 gap-y-1.5 text-xs sm:grid-cols-4">
                                {parts.into_iter().map(|(label, b, c)| view! {
                                    <div class="flex items-center gap-2">
                                        <span class=format!("h-2 w-2 shrink-0 rounded-full {c}")></span>
                                        <span class="text-muted">{label}</span>
                                        <span class="ml-auto tabular-nums">{fmt_bytes(b)}</span>
                                    </div>
                                }).collect_view()}
                            </div>
                        </div>
                        <Row label=t("settings.page_cache") hint=t("settings.page_cache_online_hint")>
                            <button class=BTN on:click=clear_cache>{t("settings.clear_cache")}</button>
                        </Row>
                        <Row label=t("settings.download_list") hint=t("settings.download_list_hint")>
                            <button class=BTN on:click=prune>{t("settings.clean_up")}</button>
                        </Row>
                        <div>
                            <p class="mb-2 text-sm">{t("settings.saved_by_series")}</p>
                            {if u.manga.is_empty() {
                                view! { <p class="text-xs text-faint">{t("settings.no_downloaded_chapters")}</p> }.into_any()
                            } else {
                                view! {
                                    <div class="flex max-h-80 flex-col overflow-y-auto rounded-xl ring-1 ring-border">
                                        {u.manga.into_iter().map(|m| {
                                            let name = m.name.clone();
                                            let n2 = name.clone();
                                            let n3 = name.clone();
                                            let asking = move || confirm.get().as_deref() == Some(name.as_str());
                                            view! {
                                                <div class="flex items-center gap-3 border-b border-border px-3 py-2 text-sm last:border-0">
                                                    <span class="min-w-0 flex-1 truncate">{m.name.clone()}</span>
                                                    <span class="text-xs text-faint">{if m.files == 1 { t("settings.one_file").to_string() } else { tf("settings.n_files", &[&m.files.to_string()]) }}</span>
                                                    <span class="w-20 text-right text-xs tabular-nums text-muted">{fmt_bytes(m.bytes)}</span>
                                                    {move || if asking() {
                                                        let n = n2.clone();
                                                        view! {
                                                            <span class="flex items-center gap-1">
                                                                <button class="rounded-pill bg-danger px-2.5 py-1 text-xs font-medium text-white disabled:opacity-50" disabled=move || busy.get() on:click=move |_| delete_series(n.clone())>{t("action.delete")}</button>
                                                                <button class="rounded-pill px-2 py-1 text-xs text-muted hover:text-text" on:click=move |_| confirm.set(None)>{t("settings.keep")}</button>
                                                            </span>
                                                        }.into_any()
                                                    } else {
                                                        let n = n3.clone();
                                                        view! {
                                                            <button class="grid h-7 w-7 place-items-center rounded-full text-faint hover:bg-hover hover:text-danger" title=t("settings.delete_series") on:click=move |_| confirm.set(Some(n.clone()))>
                                                                <Icon name="trash" class="h-4 w-4"/>
                                                            </button>
                                                        }.into_any()
                                                    }}
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }}
                        </div>
                    }.into_any()
                }
            }}
        </Card>
    }
}

#[component]
fn DnsCard() -> impl IntoView {
    let toast = toasts();
    let dns = setting(|s| s.dns.clone());
    let saved = StoredValue::new(None::<yomimi_core::Dns>);
    Effect::new(move |_| {
        if saved.get_value().is_none()
            && let Some(d) = expect_context::<AppSettings>().0.with(|s| s.as_ref().map(|s| s.dns.clone()))
        {
            saved.set_value(Some(d));
        }
    });
    let changed = move || saved.get_value().is_some_and(|d| d != dns.get());
    let custom = RwSignal::new(String::new());
    Effect::new(move |_| custom.set(dns.get().custom));
    let result = RwSignal::new(None::<Result<yomimi_core::DnsTest, String>>);
    let testing = RwSignal::new(false);
    let test = move |_| {
        testing.set(true);
        result.set(None);
        let d = dns.get_untracked();
        leptos::task::spawn_local(async move {
            result.set(Some(ipc::test_dns(&d, None).await));
            testing.set(false);
        });
    };
    let providers = [
        ("system", t("settings.dns_system")),
        ("cloudflare", "Cloudflare (1.1.1.1)"),
        ("google", "Google"),
        ("adguard", "AdGuard"),
        ("custom", t("settings.dns_custom")),
    ];
    view! {
        <Card title=t("settings.network") hint=t("settings.network_hint")>
            <Row label="DNS-over-HTTPS">
                <select class=SELECT on:change=move |e| {
                    let v = event_target_value(&e);
                    result.set(None);
                    update_settings(move |s| s.dns.provider = v)
                }>
                    {providers.into_iter().map(|(id, name)| view! {
                        <option value=id selected=move || dns.get().provider == id>{name}</option>
                    }).collect_view()}
                </select>
                <button class=BTN disabled=move || testing.get() on:click=test>{move || if testing.get() { t("settings.testing") } else { t("settings.test") }}</button>
            </Row>
            <Show when=move || dns.get().provider == "custom">
                <Row label=t("settings.dns_server") hint=t("settings.dns_server_hint")>
                    <input class=format!("{INPUT} w-72") placeholder="https://" prop:value=move || custom.get()
                        on:input=move |e| custom.set(event_target_value(&e))
                        on:change=move |_| {
                            let v = custom.get_untracked().trim().to_string();
                            if !v.is_empty() && !v.starts_with("https://") {
                                toast.error(t("settings.dns_https"));
                                return;
                            }
                            update_settings(move |s| s.dns.custom = v)
                        }/>
                </Row>
            </Show>
            {move || result.get().map(|r| match r {
                Ok(res) => view! {
                    <p class="text-xs text-success">
                        {tf("settings.dns_answered", &[if res.via_doh { "DNS-over-HTTPS" } else { t("settings.dns_system") }, &res.millis.to_string(), &res.addresses.into_iter().take(3).collect::<Vec<_>>().join(", ")])}
                    </p>
                }.into_any(),
                Err(e) => view! { <p class="text-xs text-danger">{e}</p> }.into_any(),
            })}
            <Show when=changed>
                <p class="rounded-xl bg-accent-bg px-3 py-2 text-xs text-accent-fg">{t("settings.dns_restart")}</p>
            </Show>
        </Card>
    }
}

// ---- shortcuts ---------------------------------------------------------------------------

fn shortcut_label(action: &str) -> &'static str {
    match action {
        "play_pause" => "shortcut.play_pause",
        "back" => "shortcut.back",
        "forward" => "shortcut.forward",
        "volume_up" => "shortcut.volume_up",
        "volume_down" => "shortcut.volume_down",
        "mute" => "shortcut.mute",
        "fullscreen" => "shortcut.fullscreen",
        "subtitles" => "shortcut.subtitles",
        "next_episode" => "shortcut.next_episode",
        "slower" => "shortcut.slower",
        "faster" => "shortcut.faster",
        "sub_earlier" => "shortcut.sub_earlier",
        "sub_later" => "shortcut.sub_later",
        "screenshot" => "shortcut.screenshot",
        "pip" => "shortcut.pip",
        "sleep_timer" => "shortcut.sleep_timer",
        "left" => "shortcut.left",
        "right" => "shortcut.right",
        "next_page" => "shortcut.next_page",
        "prev_page" => "shortcut.prev_page",
        "scroll_down" => "shortcut.scroll_down",
        "scroll_up" => "shortcut.scroll_up",
        "first_page" => "shortcut.first_page",
        "last_page" => "shortcut.last_page",
        "zoom_in" => "shortcut.zoom_in",
        "zoom_out" => "shortcut.zoom_out",
        "reset_zoom" => "shortcut.reset_zoom",
        "autoscroll" => "shortcut.autoscroll",
        "chapters" => "shortcut.chapters",
        "prev_chapter" => "shortcut.prev_chapter",
        "next_chapter" => "shortcut.next_chapter",
        "toggle_bar" => "shortcut.toggle_bar",
        "reading_mode" => "shortcut.reading_mode",
        _ => "shortcut.unknown",
    }
}

#[component]
fn ShortcutsSection() -> impl IntoView {
    view! {
        <ShortcutCard group=ShortcutGroup::Player title=t("settings.shortcuts_player")/>
        <ShortcutCard group=ShortcutGroup::Reader title=t("settings.shortcuts_reader")/>
        <p class="px-1 text-xs leading-relaxed text-faint">{t("settings.shortcuts_fixed")}</p>
    }
}

#[component]
fn ShortcutCard(group: ShortcutGroup, title: &'static str) -> impl IntoView {
    let toast = toasts();
    let capturing = RwSignal::new(None::<&'static str>);
    let changed = setting(move |s| match group {
        ShortcutGroup::Player => !s.shortcuts.player.is_empty(),
        ShortcutGroup::Reader => !s.shortcuts.reader.is_empty(),
    });
    let rows = group.actions().iter().map(|(id, _)| {
        let id: &'static str = id;
        let keys = setting(move |s| s.shortcuts.keys(group, id));
        let label = t(shortcut_label(id));
        let capture = move |e: web_sys::KeyboardEvent| {
            if capturing.get_untracked() != Some(id) {
                return;
            }
            let key = e.key();
            e.prevent_default();
            e.stop_propagation();
            if key == "Escape" {
                capturing.set(None);
                return;
            }
            // Shortcuts are single keys: wait for one that isn't a modifier.
            if !bindable(&key) || e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            capturing.set(None);
            update_settings(move |s| {
                if let Some(prev) = s.shortcuts.bind(group, id, &key) {
                    toast.info(tf("settings.shortcut_moved", &[&key_label(&normalize_key(&key)), t(shortcut_label(prev))]));
                }
            });
        };
        view! {
            <Row label=label>
                <div class="flex flex-wrap items-center justify-end gap-1.5">
                    {move || keys.get().into_iter().map(|k| {
                        let shown = key_label(&k);
                        let remove = tf("settings.shortcut_remove", &[&shown]);
                        view! {
                            <span class="inline-flex items-center gap-1 rounded-md bg-raised py-0.5 pr-0.5 pl-2 font-mono text-xs ring-1 ring-border">
                                {shown.clone()}
                                <button class="grid h-5 w-5 place-items-center rounded text-faint hover:bg-hover hover:text-text" title=remove.clone() aria-label=remove
                                    on:click=move |_| { let k = k.clone(); update_settings(move |s| s.shortcuts.unbind(group, id, &k)) }>
                                    <Icon name="x" class="h-3 w-3"/>
                                </button>
                            </span>
                        }
                    }).collect_view()}
                    <button
                        class=move || if capturing.get() == Some(id) { "rounded-md bg-accent-bg px-2 py-1 text-xs text-accent-fg ring-1 ring-accent" } else { "rounded-md px-2 py-1 text-xs text-muted hover:bg-hover hover:text-text" }
                        aria-label=tf("settings.shortcut_add_for", &[label])
                        on:click=move |_| capturing.set(Some(id))
                        on:keydown=capture
                        on:blur=move |_| if capturing.get_untracked() == Some(id) { capturing.set(None) }
                    >
                        {move || if capturing.get() == Some(id) { t("settings.shortcut_press") } else { t("settings.shortcut_add") }}
                    </button>
                </div>
            </Row>
        }
    }).collect_view();
    view! {
        <Card title=title hint=t("settings.shortcuts_hint")>
            {rows}
            <div class="flex justify-end">
                <button class=BTN_GHOST disabled=move || !changed.get() on:click=move |_| update_settings(move |s| s.shortcuts.reset(group))>
                    <Icon name="refresh" class="h-4 w-4"/>{t("settings.shortcuts_reset")}
                </button>
            </div>
        </Card>
    }
}

// ---- about -------------------------------------------------------------------------------

#[component]
fn AboutSection() -> impl IntoView {
    let toast = toasts();
    let info = LocalResource::new(ipc::app_info);
    let updates = crate::components::updates::updates();
    let up_to_date = RwSignal::new(false);
    let checking = RwSignal::new(false);
    let notes = RwSignal::new(false);

    let open_logs = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::open_logs_folder().await {
                toast.error(e);
            }
        });
    };
    let check = move |_| {
        checking.set(true);
        leptos::task::spawn_local(async move {
            match ipc::check_update().await {
                Ok(v) => {
                    up_to_date.set(v.is_none());
                    updates.available.set(v);
                }
                Err(e) => toast.error(e),
            }
            checking.set(false);
        });
    };

    view! {
        <section class="mb-5 flex flex-col items-center rounded-2xl bg-surface px-5 py-8 text-center ring-1 ring-border">
            <img src="/mark.svg" alt="" class="h-20 w-20"/>
            <p class="mt-3 text-lg font-semibold">"yomimi"</p>
            <p class="text-sm text-muted">{move || info.get().and_then(|r| r.ok()).map(|i| tf("settings.version", &[&i.version])).unwrap_or_default()}</p>
            <div class="mt-4 flex flex-col items-center gap-3">
                {move || match updates.available.get() {
                    Some(u) => {
                        let has_notes = !u.notes.is_empty();
                        let text = u.notes.clone();
                        view! {
                            <div class="flex flex-wrap items-center justify-center gap-2">
                                <crate::components::updates::InstallButton version=u.version.clone()/>
                                <Show when=move || has_notes && !updates.installing.get()>
                                    <button class=BTN on:click=move |_| notes.update(|n| *n = !*n)>
                                        {move || if notes.get() { t("update.hide_notes") } else { t("update.show_notes") }}
                                    </button>
                                </Show>
                            </div>
                            <Show when=move || notes.get()>
                                <div class="w-full max-w-md rounded-xl bg-bg/50 p-4"><crate::components::updates::Notes text=text.clone()/></div>
                            </Show>
                        }.into_any()
                    }
                    None if up_to_date.get() => view! { <p class="text-sm text-success">{t("settings.up_to_date")}</p> }.into_any(),
                    None => view! {
                        <button class=BTN disabled=move || checking.get() on:click=check>
                            {move || checking.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                            {t("settings.check_updates")}
                        </button>
                    }.into_any(),
                }}
            </div>
        </section>
        <Card title=t("settings.updates")>
            <SwitchRow label=t("settings.check_on_start") hint=t("settings.check_on_start_hint") value=setting(|s| s.check_updates) set=|s, v| s.check_updates = v/>
        </Card>
        <Card title=t("settings.paths")>
            {move || info.get().and_then(|r| r.ok()).map(|i| view! {
                <dl class="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 text-xs">
                    <dt class="text-muted">{t("settings.data")}</dt><dd class="break-all font-mono">{i.data_dir}</dd>
                    <dt class="text-muted">{t("settings.downloads")}</dt><dd class="break-all font-mono">{i.downloads_dir}</dd>
                    <dt class="text-muted">{t("settings.logs")}</dt><dd class="break-all font-mono">{i.logs_dir}</dd>
                    <dt class="text-muted">"ffmpeg"</dt><dd class="break-all font-mono">{i.ffmpeg}</dd>
                    <dt class="text-muted">{t("settings.encoder")}</dt><dd class="font-mono">{i.encoder.unwrap_or_else(|| t("settings.not_detected").into())}</dd>
                </dl>
            })}
            {ipc::is_tauri().then(|| view! {
                <Row label=t("settings.logs") hint=t("settings.logs_hint")>
                    <button class=BTN on:click=open_logs><Icon name="folder" class="h-4 w-4"/>{t("settings.open_logs")}</button>
                </Row>
            })}
        </Card>
        <p class="text-center text-xs leading-relaxed text-faint">
            {t("settings.credits")}
        </p>
    }
}
