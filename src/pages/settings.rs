use leptos::prelude::*;
use yomimi_core::{
    ACCENTS, ExtensionInfo, Grouping, MAX_CHAPTER_CONCURRENCY, MAX_PAGE_CONCURRENCY, MAX_RETRIES, MediaKind, OutputFormat,
    MalState, ReaderFit, ReaderMode, ReadingDirection, RepoExtension, Settings, SiteKind, TorrentSite,
};

use crate::app::{AppSettings, Auth, refresh_auth};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_GHOST, BTN_PRIMARY, INPUT, PageHeader, SELECT, Spinner, Toggle};
use crate::i18n::{LANGUAGES, t};
use crate::ipc;
use crate::util::fmt_bytes;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Account,
    Appearance,
    Playback,
    Reader,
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
                    toast.error(format!("Couldn't save your settings: {e}"));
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
                    {move || match section.get() {
                        Section::Account => view! { <AccountSection/> }.into_any(),
                        Section::Appearance => view! { <AppearanceSection/> }.into_any(),
                        Section::Playback => view! { <PlaybackSection/> }.into_any(),
                        Section::Reader => view! { <ReaderSection/> }.into_any(),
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
                    toast.info("Synced with AniList");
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
        {move || match auth.get().and_then(|a| a.viewer.map(|v| (v, a.pending_sync))) {
            Some((v, pending)) => view! {
                <Card title="AniList">
                    <div class="flex items-center gap-4">
                        {v.avatar.clone().map(|a| view! { <img src=a class="h-12 w-12 rounded-full object-cover"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{v.name.clone()}</p>
                            <p class="text-xs text-muted">{match pending { 0 => "Everything is synced".to_string(), 1 => "1 change waiting to sync".to_string(), n => format!("{n} changes waiting to sync") }}</p>
                        </div>
                        <button class=BTN disabled=move || syncing.get() on:click=sync>
                            {move || if syncing.get() { view! { <Spinner class="h-4 w-4"/> }.into_any() } else { view! { <Icon name="refresh" class="h-4 w-4"/> }.into_any() }}
                            "Sync now"
                        </button>
                        <button class=BTN_GHOST on:click=logout>"Log out"</button>
                    </div>
                </Card>
            }.into_any(),
            None => view! {
                <Card title="AniList" hint="Log in to sync your lists and progress. Browsing works without an account.">
                    <div class="flex flex-wrap items-center gap-3">
                        <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() on:click=login>"Log in with AniList"</button>
                        <Show when=move || client_id.get().trim().is_empty()>
                            <span class="text-xs text-muted">"Set a client ID below first."</span>
                        </Show>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">"If the browser doesn't hand the login back to yomimi, paste the access token (or the whole redirect URL) here."</p>
                        <div class="flex gap-2">
                            <input class=INPUT type="password" placeholder="Access token" prop:value=move || token.get() on:input=move |e| token.set(event_target_value(&e))/>
                            <button class=BTN on:click=save_token>"Save"</button>
                        </div>
                    </div>
                </Card>
            }.into_any(),
        }}
        <Card title="API client" hint="yomimi needs your own AniList API client. Create one in AniList's developer settings with the redirect URL yomimi://auth, then paste its ID here.">
            <div class="flex gap-2">
                <input class=INPUT placeholder="Client ID" prop:value=move || client_id.get()
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.anilist_client_id = v); refresh_auth(); }/>
                <button class=BTN on:click=open_dev>"Open AniList"</button>
            </div>
            <Row label="Sync interval" hint="How often local changes are pushed and your lists pulled.">
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(5); update_settings(move |s| s.sync_interval_min = v) }>
                    {[1u64, 5, 15, 30, 60].into_iter().map(|m| view! {
                        <option value=m.to_string() selected=move || setting(|s| s.sync_interval_min).get() == m>{format!("{m} min")}</option>
                    }).collect_view()}
                </select>
            </Row>
        </Card>
        <MalCard/>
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
                    toast.info("Sent your changes to MyAnimeList");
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
                Ok(0) => toast.info("Everything on your MyAnimeList list is already in yomimi"),
                Ok(n) => toast.info(format!("Added {n} title(s) from MyAnimeList")),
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
                    toast.info("Copied your library to MyAnimeList");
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
                <Card title="MyAnimeList" hint="Changes you make in yomimi are sent to your MyAnimeList list too.">
                    <div class="flex items-center gap-4">
                        {s.picture.clone().map(|p| view! { <img src=p class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{if name.is_empty() { "Connected".to_string() } else { name }}</p>
                            <p class="text-xs text-muted">{match s.pending { 0 => "Everything is sent".to_string(), 1 => "1 change waiting to be sent".to_string(), n => format!("{n} changes waiting to be sent") }}</p>
                        </div>
                        <button class=BTN disabled=move || busy.get().is_some() on:click=sync>{spinner_or("sync", "refresh")}"Sync now"</button>
                        <button class=BTN_GHOST on:click=logout>"Log out"</button>
                    </div>
                    <div class="border-t border-border pt-4">
                        <Row label="Import from MyAnimeList" hint="Adds titles from your MyAnimeList list that aren't in yomimi yet. Titles already in yomimi are left alone.">
                            <button class=BTN disabled=move || busy.get().is_some() on:click=import>{spinner_or("import", "download")}"Import"</button>
                        </Row>
                    </div>
                    <Row label="Copy library to MyAnimeList" hint="Sends every title in yomimi to MyAnimeList, replacing the status, progress and score there.">
                        {move || if confirm_copy.get() {
                            view! {
                                <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                <button class=BTN_PRIMARY on:click=copy>"Copy everything"</button>
                            }.into_any()
                        } else {
                            view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}"Copy"</button> }.into_any()
                        }}
                    </Row>
                </Card>
            }.into_any(),
            None => view! {
                <Card title="MyAnimeList" hint="Keep a MyAnimeList list in step with yomimi. Works with or without AniList.">
                    <div class="flex flex-wrap items-center gap-3">
                        <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() on:click=login>"Log in with MyAnimeList"</button>
                        <Show when=move || client_id.get().trim().is_empty()>
                            <span class="text-xs text-muted">"Set a client ID below first."</span>
                        </Show>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">"If the browser doesn't hand the login back to yomimi, paste the yomimi://mal?code=… address it tried to open here."</p>
                        <div class="flex gap-2">
                            <input class=INPUT placeholder="yomimi://mal?code=…" prop:value=move || code.get() on:input=move |e| code.set(event_target_value(&e))/>
                            <button class=BTN on:click=finish>"Connect"</button>
                        </div>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">"yomimi needs your own MyAnimeList API client. Create one with the app type \"other\" and the redirect URL yomimi://mal, then paste its client ID here."</p>
                        <div class="flex gap-2">
                            <input class=INPUT placeholder="Client ID" prop:value=move || client_id.get()
                                on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.mal_client_id = v); load(); }/>
                            <button class=BTN on:click=open_api>"Open MyAnimeList"</button>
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
        <input class="h-10 w-28 rounded-xl border border-border bg-bg px-3 text-sm focus:border-accent focus:outline-none" type="number" min="0" step="0.1" placeholder="No limit"
            prop:value=move || value.get().map(|v| v.to_string()).unwrap_or_default()
            on:change=move |e| {
                let text = event_target_value(&e);
                if text.trim().is_empty() {
                    update_settings(|s| s.seed_ratio_limit = None);
                    return;
                }
                match text.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0) {
                    Some(v) => update_settings(move |s| s.seed_ratio_limit = Some(v)),
                    None => reject_input(&e, value.get_untracked().map(|v| v.to_string()).unwrap_or_default(), "Enter a ratio above 0, like 1.5, or leave it empty for no limit."),
                }
            }/>
        <span class="text-xs text-faint">"× size"</span>
    }
}

fn limit_input(value: Signal<Option<u32>>, set: fn(&mut Settings, Option<u32>)) -> impl IntoView {
    view! {
        <input class="h-10 w-28 rounded-xl border border-border bg-bg px-3 text-sm focus:border-accent focus:outline-none" type="number" min="0" placeholder="Unlimited"
            prop:value=move || value.get().map(|v| v.to_string()).unwrap_or_default()
            on:change=move |e| {
                let text = event_target_value(&e);
                if text.trim().is_empty() {
                    update_settings(move |s| set(s, None));
                    return;
                }
                match text.trim().parse::<u32>().ok().filter(|v| *v > 0) {
                    Some(v) => update_settings(move |s| set(s, Some(v))),
                    None => reject_input(&e, value.get_untracked().map(|v| v.to_string()).unwrap_or_default(), "Enter a speed in KB/s above 0, or leave it empty for no limit."),
                }
            }/>
        <span class="text-xs text-faint">"KB/s"</span>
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
                    let label = e.clone().unwrap_or_else(|| "software (libx264)".into());
                    update_settings(move |s| s.hw_encoder = e);
                    toast.info(format!("Using {label}"));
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
                    toast.info("The new download folder is used after a restart.");
                }
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };

    view! {
        <Card title=t("settings.playback")>
            <Row label="Preferred resolution" hint="Used to rank streams and for autoplay.">
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.preferred_resolution = v) }>
                    {["2160", "1080", "720", "480"].into_iter().map(|r| view! {
                        <option value=r selected=move || setting(|s| s.preferred_resolution.clone()).get() == r>{format!("{r}p")}</option>
                    }).collect_view()}
                </select>
            </Row>
            <SwitchRow label="Autoplay next episode" value=setting(|s| s.autoplay_next) set=|s, v| s.autoplay_next = v/>
            <SwitchRow label="Skip intros automatically" hint="Uses AniSkip timestamps when they exist." value=setting(|s| s.auto_skip_intro) set=|s, v| s.auto_skip_intro = v/>
            <Row label="Video encoder" hint="Only used when a video has to be converted for playback.">
                <span class="text-xs text-muted">{move || encoder.get().unwrap_or_else(|| "auto".into())}</span>
                <button class=BTN disabled=move || detecting.get() on:click=detect>
                    {move || detecting.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                    "Detect"
                </button>
            </Row>
        </Card>
        <TorrentSitesCard/>
        <ExternalPlayerCard/>
        <TorrentClientCard/>
        <DebridCard/>
        <DiscordCard/>
        <Card title=t("settings.torrents") hint="Seeding shares finished episodes back with the swarm while yomimi is open.">
            <SwitchRow label="Seed after downloading" value=setting(|s| s.seeding_enabled) set=|s, v| s.seeding_enabled = v/>
            <Show when=move || setting(|s| s.seeding_enabled).get()>
                <Row label="Stop seeding at ratio" hint="Pauses a finished torrent once it has uploaded this many times its size. Leave empty to seed until you pause it.">
                    {ratio_input()}
                </Row>
            </Show>
            <SwitchRow label="Keep files after watching" hint="Off removes a torrent's files once you finish the episode." value=setting(|s| s.keep_torrents_after_watch) set=|s, v| s.keep_torrents_after_watch = v/>
            <Row label="Download limit">{limit_input(setting(|s| s.download_limit_kbps), |s, v| s.download_limit_kbps = v)}</Row>
            <Row label="Upload limit">{limit_input(setting(|s| s.upload_limit_kbps), |s, v| s.upload_limit_kbps = v)}</Row>
            <Row label="Download folder">
                {move || {
                    let dir = setting(|s| s.download_dir.clone()).get().unwrap_or_else(|| "Default (inside the app data folder)".into());
                    view! { <span class="max-w-xs truncate text-xs text-faint" title=dir.clone()>{dir.clone()}</span> }
                }}
                <button class=BTN on:click=choose_dir><Icon name="folder" class="h-4 w-4"/>"Change"</button>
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
            toast.error("That site is already in the list.");
            return;
        }
        new_url.set(String::new());
        update_settings(move |s| s.torrent_search.sites.push(site));
    };
    let test = move |i: usize, site: TorrentSite| {
        testing.set(Some(i));
        leptos::task::spawn_local_scoped(async move {
            match ipc::test_torrent_site(&site).await {
                Ok(n) => toast.info(format!("{} works: {n} releases in its latest feed.", site.host())),
                Err(e) => toast.error(e),
            }
            testing.set(None);
        });
    };
    view! {
        <Card title="Torrent sites" hint="Where yomimi looks for releases when you press Play on an episode. yomimi comes with no sites: add the address of a site you're allowed to use, with the kind of RSS feed it serves. Results from every site are ranked together, and Play best release starts the top one.">
            {move || {
                let list = sites.get();
                if list.is_empty() {
                    return view! { <p class="text-sm text-muted">"No sites yet."</p> }.into_any();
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
                                        "Test"
                                    </button>
                                    <Toggle value=Signal::derive(move || enabled) on_change=Callback::new(move |v| update_settings(move |s| {
                                        if let Some(site) = s.torrent_search.sites.get_mut(i) {
                                            site.enabled = v;
                                        }
                                    }))/>
                                    <button class=BTN_GHOST title="Remove" on:click=move |_| update_settings(move |s| {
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
                <button class=BTN_PRIMARY on:click=move |_| add()>"Add"</button>
            </div>
            <Row label="Preferred groups" hint="Release groups to pick first, comma separated.">
                <input class=format!("{INPUT} w-48") prop:value=move || setting(|s| s.torrent_search.prefer_groups.clone()).get()
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.torrent_search.prefer_groups = v) }/>
            </Row>
            <Row label="Avoided groups" hint="Release groups to never show, comma separated.">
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
        <Card title="External player" hint="Play episodes in mpv, VLC or MPC-HC instead of the built-in player. yomimi follows your progress and marks episodes watched when you finish them.">
            <Row label="Player">
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.external_player.kind = v) }>
                    {[("", "Built-in"), ("mpv", "mpv"), ("vlc", "VLC"), ("mpc-hc", "MPC-HC / MPC-BE")].into_iter().map(|(v, l)| view! {
                        <option value=v selected=move || kind.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !kind.get().is_empty()>
                <Row label="Program" hint="Leave empty to look in the usual install locations and your PATH.">
                    <input class=INPUT style="width: 18rem" placeholder="Auto-detect" prop:value=move || path().get()
                        on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| set_path(s, v)) }/>
                    <button class=BTN on:click=browse><Icon name="folder" class="h-4 w-4"/>"Browse"</button>
                </Row>
            </Show>
            <Show when=move || kind.get() == "mpc-hc">
                <Row label="Web interface port" hint="Turn on Options → Player → Web Interface in MPC-HC so yomimi can read your progress.">
                    <input class=INPUT style="width: 7rem" type="number" prop:value=move || setting(|s| s.external_player.mpc_port).get().to_string()
                        on:change=move |e| {
                            match event_target_value(&e).trim().parse::<u16>() {
                                Ok(v) if v > 0 => update_settings(move |s| s.external_player.mpc_port = v),
                                _ => reject_input(&e, setting(|s| s.external_player.mpc_port).get_untracked().to_string(), "Enter the port number shown in MPC-HC's Web Interface settings (1 to 65535)."),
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
                Ok(v) => toast.info(format!("Connected to {v}")),
                Err(e) => toast.error(e),
            }
            testing.set(false);
        });
    };
    let default_url = Signal::derive(move || yomimi_core::TorrentClient::default_url(&kind.get()).to_string());
    let none = Signal::derive(String::new);
    view! {
        <Card title="Torrent client" hint="Send torrents to qBittorrent or Transmission instead of downloading them inside yomimi. Turn on the Web UI in qBittorrent, or remote access in Transmission.">
            <Row label="Client">
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.torrent_client.kind = v) }>
                    {[("", "None"), ("qbittorrent", "qBittorrent"), ("transmission", "Transmission")].into_iter().map(|(v, l)| view! {
                        <option value=v selected=move || kind.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !kind.get().is_empty()>
                {text_row("Address", "Where the client's web interface listens.", default_url, |s| s.torrent_client.url.clone(), |s, v| s.torrent_client.url = v, false)}
                {text_row("Username", "Leave empty if the client doesn't ask for one.", none, |s| s.torrent_client.username.clone(), |s, v| s.torrent_client.username = v, false)}
                {text_row("Password", "", none, |s| s.torrent_client.password.clone(), |s, v| s.torrent_client.password = v, true)}
                {text_row("Category", "yomimi only shows torrents in this category (label in Transmission).", none, |s| s.torrent_client.category.clone(), |s, v| s.torrent_client.category = v, false)}
                {text_row("Save to", "A folder as the client sees it. Use one of your local library folders to have episodes show up there.", Signal::derive(|| "Client default".to_string()), |s| s.torrent_client.save_path.clone(), |s, v| s.torrent_client.save_path = v, false)}
                <SwitchRow label="Use for auto-downloads" value=setting(|s| s.torrent_client.use_for_auto) set=|s, v| s.torrent_client.use_for_auto = v/>
                <SwitchRow label="Rescan the local library when a download finishes" value=setting(|s| s.torrent_client.rescan_on_finish) set=|s, v| s.torrent_client.rescan_on_finish = v/>
                <div class="flex justify-end">
                    <button class=BTN disabled=move || testing.get() on:click=test>
                        {move || testing.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                        "Test connection"
                    </button>
                </div>
            </Show>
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
    let save_key = move |_| {
        let p = provider.get_untracked();
        let k = key.get_untracked();
        saving.set(true);
        leptos::task::spawn_local(async move {
            match ipc::debrid_set_key(&p, &k).await {
                Ok(a) => {
                    key.set(String::new());
                    toast.info(format!("Connected to {} as {}", a.provider, a.username));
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
                Ok(_) => toast.info("API key removed."),
                Err(e) => toast.error(format!("Couldn't remove the API key: {e}")),
            }
            account.refetch();
        });
    };
    let key_url = move || match provider.get().as_str() {
        "realdebrid" => "real-debrid.com/apitoken",
        "torbox" => "torbox.app/settings",
        _ => "alldebrid.com/apikeys",
    };
    view! {
        <Card title="Debrid" hint="A debrid service downloads torrents on its own servers and gives yomimi a fast direct link, so nothing is shared from your connection. Needs a paid account.">
            <Row label="Service">
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.debrid.provider = v) }>
                    {[("", "None"), ("realdebrid", "Real-Debrid"), ("torbox", "TorBox"), ("alldebrid", "AllDebrid")].into_iter().map(|(v, l)| view! {
                        <option value=v selected=move || provider.get() == v>{l}</option>
                    }).collect_view()}
                </select>
            </Row>
            <Show when=move || !provider.get().is_empty()>
                {move || match account.get() {
                    Some(Ok(Some(a))) => view! {
                        <Row label="Account" hint=format!("{}{}", if a.premium { "Premium" } else { "Not premium: most features won't work" }, a.expires.map(|e| format!(" · until {e}")).unwrap_or_default())>
                            <span class="text-sm text-muted">{a.username}</span>
                            <button class=move || if confirm_forget.get() { "rounded-pill bg-danger/15 px-3 py-1.5 text-sm font-medium text-danger hover:bg-danger/25" } else { BTN_GHOST } on:click=forget>{move || if confirm_forget.get() { "Click again to remove" } else { "Remove key" }}</button>
                        </Row>
                    }.into_any(),
                    Some(Err(e)) => view! {
                        <Row label="Account" hint=e>
                            <button class=move || if confirm_forget.get() { "rounded-pill bg-danger/15 px-3 py-1.5 text-sm font-medium text-danger hover:bg-danger/25" } else { BTN_GHOST } on:click=forget>{move || if confirm_forget.get() { "Click again to remove" } else { "Remove key" }}</button>
                        </Row>
                    }.into_any(),
                    _ => view! {
                        <Row label="API key" hint=format!("Get it from {}. It's kept in your system keychain.", key_url())>
                            <input class=INPUT style="width: 16rem" type="password" placeholder="Paste your key" prop:value=move || key.get() on:input=move |e| key.set(event_target_value(&e))/>
                            <button class=BTN disabled=move || saving.get() || key.get().trim().is_empty() on:click=save_key>
                                {move || saving.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                                "Connect"
                            </button>
                        </Row>
                    }.into_any(),
                }}
                <SwitchRow label="Stream torrents through it" hint="Plays magnet links from the service instead of downloading them peer-to-peer." value=setting(|s| s.debrid.stream) set=|s, v| s.debrid.stream = v/>
                <SwitchRow label="Use for auto-downloads" value=setting(|s| s.debrid.use_for_auto) set=|s, v| s.debrid.use_for_auto = v/>
                <Row label="Wait for uncached torrents" hint="How long to wait before giving up when you press play.">
                    <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(90); update_settings(move |s| s.debrid.wait_seconds = v) }>
                        {[(30u32, "30 seconds"), (90, "1.5 minutes"), (300, "5 minutes"), (900, "15 minutes")].into_iter().map(|(v, l)| view! {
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
        <Card title="Discord" hint="Show what you're watching or reading on your Discord profile. Discord has to be running on this computer.">
            <SwitchRow label="Rich Presence" value=enabled set=|s, v| s.discord.enabled = v/>
            <Show when=move || enabled.get()>
                <SwitchRow label="Show manga too" value=setting(|s| s.discord.show_reading) set=|s, v| s.discord.show_reading = v/>
                <Row label="Application ID" hint="From an application at discord.com/developers. Its name is what your profile shows.">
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
                    toast.info("Password saved. Anyone signed in has to sign in again.");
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
        <Card title="Remote access" hint="Use yomimi from a phone, tablet or another computer on the same network, in any browser. Everything still runs on this computer, which has to stay on.">
            <Row label="Password" hint="Required to sign in from another device.">
                <input class=INPUT style="width: 14rem" type="password" placeholder=move || if status.get().and_then(|r| r.ok()).is_some_and(|s| s.has_password) { "Change password" } else { "Set a password" }
                    prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                <button class=BTN disabled=move || saving.get() || password.get().chars().count() < 6 on:click=save_password>"Save"</button>
            </Row>
            <Row label="Allow remote access">
                <Toggle value=enabled on_change=set_enabled/>
            </Row>
            <Row label="Port" hint="Change it if something else on this computer already uses it.">
                <input class=INPUT style="width: 7rem" type="number" prop:value=move || setting(|s| s.remote.port).get().to_string()
                    on:change=move |e| {
                        match event_target_value(&e).trim().parse::<u16>() {
                            Ok(v) if v >= 1024 => update_settings_then(move |s| s.remote.port = v, move || status.refetch()),
                            _ => reject_input(&e, setting(|s| s.remote.port).get_untracked().to_string(), "Pick a port between 1024 and 65535."),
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
                            <p class="text-sm">"Open one of these on the other device:"</p>
                            <div class="mt-2 flex flex-col gap-1">
                                {s.urls.into_iter().map(|u| view! { <code class="select-all text-sm text-accent-fg">{u}</code> }).collect_view()}
                            </div>
                            <p class="mt-3 text-xs text-faint">"Only devices on your network can reach it. Your firewall may ask whether to allow yomimi."</p>
                        </div>
                        {opds.map(|o| view! {
                            <div class="rounded-xl bg-raised p-4">
                                <p class="text-sm">"OPDS catalog for reading apps"</p>
                                <code class="mt-2 block select-all text-sm text-accent-fg">{o}</code>
                                <p class="mt-3 text-xs text-faint">"Add this address in KOReader, Panels, Chunky, Moon+ Reader or any other OPDS reader. Use any user name and your remote access password. Your local manga, comics, novels and downloaded chapters are listed there."</p>
                            </div>
                        })}
                    }.into_any()
                } else if enabled.get() && !s.has_password {
                    view! { <p class="text-sm text-muted">"Set a password to start remote access."</p> }.into_any()
                } else {
                    ().into_any()
                }
            })}
        </Card>
        <Card title="Watch parties" hint="Start one from the player's menu. Everyone signed in to remote access gets a Join button and stays in sync with your playback. Party guests can't pause or seek for everyone.">
            <p class="text-xs text-faint">"Works with the built-in player only."</p>
        </Card>
    }
}

// ---- reader ------------------------------------------------------------------------------

#[component]
fn ReaderSection() -> impl IntoView {
    let prefs = setting(|s| s.default_reader);
    view! {
        <Card title=t("settings.reader") hint="Defaults for titles you haven't customised. Changes made inside the reader are remembered per title.">
            <Row label="Layout">
                <select class=SELECT on:change=move |e| {
                    let m = match event_target_value(&e).as_str() { "double" => ReaderMode::Double, "strip" => ReaderMode::Strip, _ => ReaderMode::Paged };
                    update_settings(move |s| s.default_reader.mode = m)
                }>
                    <option value="paged" selected=move || prefs.get().mode == ReaderMode::Paged>{t("reader.paged")}</option>
                    <option value="double" selected=move || prefs.get().mode == ReaderMode::Double>{t("reader.double")}</option>
                    <option value="strip" selected=move || prefs.get().mode == ReaderMode::Strip>{t("reader.strip")}</option>
                </select>
            </Row>
            <Row label="Fit">
                <select class=SELECT on:change=move |e| {
                    let f = match event_target_value(&e).as_str() { "width" => ReaderFit::Width, "original" => ReaderFit::Original, _ => ReaderFit::Height };
                    update_settings(move |s| s.default_reader.fit = f)
                }>
                    <option value="height" selected=move || prefs.get().fit == ReaderFit::Height>{t("reader.fit_height")}</option>
                    <option value="width" selected=move || prefs.get().fit == ReaderFit::Width>{t("reader.fit_width")}</option>
                    <option value="original" selected=move || prefs.get().fit == ReaderFit::Original>{t("reader.original")}</option>
                </select>
            </Row>
            <Row label="Reading direction">
                <select class=SELECT on:change=move |e| {
                    let d = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    update_settings(move |s| s.default_reader.direction = d)
                }>
                    <option value="rtl" selected=move || prefs.get().direction == ReadingDirection::Rtl>{t("reader.rtl")}</option>
                    <option value="ltr" selected=move || prefs.get().direction == ReadingDirection::Ltr>{t("reader.ltr")}</option>
                </select>
            </Row>
            <SwitchRow label="Auto-next chapter" hint="At the end of a chapter, open the next one after a 3-second countdown." value=setting(|s| s.default_reader.auto_next) set=|s, v| s.default_reader.auto_next = v/>
            <Row label="Auto-scroll speed" hint="Long strip only. Press P in the reader to start or stop.">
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
                        _ => reject_input(&e, value.get_untracked().to_string(), &format!("Enter a whole number from {min} to {max}.")),
                    }
                }/>
        }
    };
    view! {
        <Card title="Built-in sources" hint="Sources that come with yomimi. Other sites come through extensions.">
            {move || match builtins.get() {
                None => view! { <Spinner/> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) => list.into_iter().map(|e| {
                    let id = e.id.clone();
                    view! {
                        <Row label=e.name.clone() hint="Uses the official MangaDex API. Chapters are credited to their scanlation groups.">
                            <Toggle value=Signal::derive(move || e.enabled) on_change=Callback::new(move |v| toggle(id.clone(), v))/>
                        </Row>
                    }
                }).collect_view().into_any(),
            }}
            <Row label="MangaDex languages" hint="Language codes, comma separated, like en or en, es-la. Leave empty for every language.">
                <input class=format!("{INPUT} w-40") prop:value=move || setting(|s| s.mangadex.languages.clone()).get()
                    on:change=move |e| {
                        let v = event_target_value(&e).trim().to_string();
                        update_settings(move |s| s.mangadex.languages = v)
                    }/>
            </Row>
            <SwitchRow label="MangaDex data saver" hint="Smaller, compressed pages." value=setting(|s| s.mangadex.data_saver) set=|s, v| s.mangadex.data_saver = v/>
        </Card>
        <Card title="Defaults" hint="Used by Download on a title's page and as the starting point on the Downloader page.">
            <Row label="Format">
                <select class=SELECT on:change=move |e| {
                    let f = OutputFormat::parse(&event_target_value(&e));
                    update_settings(move |s| s.downloads.format = f)
                }>
                    {OutputFormat::ALL.into_iter().map(|f| view! { <option value=f.as_str() selected=move || d.get().format == f>{f.label()}</option> }).collect_view()}
                </select>
            </Row>
            <Row label="Files">
                <select class=SELECT on:change=move |e| {
                    let g = Grouping::parse(&event_target_value(&e));
                    update_settings(move |s| s.downloads.grouping = g)
                }>
                    <option value="chapter" selected=move || d.get().grouping == Grouping::Chapter>"One per chapter"</option>
                    <option value="bundle" selected=move || d.get().grouping == Grouping::Bundle>"One bundle"</option>
                    <option value="volume" selected=move || d.get().grouping == Grouping::Volume>"One per volume"</option>
                </select>
            </Row>
            <Row label="Reading direction" hint="Page order in EPUB and PDF files, and the Manga field in ComicInfo.">
                <select class=SELECT on:change=move |e| {
                    let v = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    update_settings(move |s| s.downloads.direction = v)
                }>
                    <option value="rtl" selected=move || d.get().direction == ReadingDirection::Rtl>{t("reader.rtl")}</option>
                    <option value="ltr" selected=move || d.get().direction == ReadingDirection::Ltr>{t("reader.ltr")}</option>
                </select>
            </Row>
            <Row label="Chapter file name">
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().chapter_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.chapter_template = v) }/>
            </Row>
            <Row label="Bundle file name">
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().bundle_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.bundle_template = v) }/>
            </Row>
            <Row label="Volume file name">
                <input class=format!("{INPUT} w-64 font-mono") prop:value=move || d.get().volume_template
                    on:change=move |e| { let v = event_target_value(&e); update_settings(move |s| s.downloads.volume_template = v) }/>
            </Row>
            <p class="text-xs text-faint">"Placeholders: {series} {number} {title} {group} {volume} {range}"</p>
            <SwitchRow label="Skip files that already exist" value=setting(|s| s.downloads.skip_existing) set=|s, v| s.downloads.skip_existing = v/>
            <SwitchRow label="Folder per series" hint="Save into manga/<series>/ instead of straight into manga/." value=setting(|s| s.downloads.series_folder) set=|s, v| s.downloads.series_folder = v/>
        </Card>
        <Card title="Speed" hint="Higher numbers finish sooner but put more load on the site. MangaDex requests are always kept under its rate limits.">
            <Row label="Files at once" hint="1 to 5">{number(Signal::derive(move || d.get().chapter_concurrency), 1, MAX_CHAPTER_CONCURRENCY, |s, v| s.downloads.chapter_concurrency = v)}</Row>
            <Row label="Pages at once" hint="Per file, 1 to 10">{number(Signal::derive(move || d.get().page_concurrency), 1, MAX_PAGE_CONCURRENCY, |s, v| s.downloads.page_concurrency = v)}</Row>
            <Row label="Retries per page" hint="With a growing pause between tries">{number(Signal::derive(move || d.get().retries), 0, MAX_RETRIES, |s, v| s.downloads.retries = v)}</Row>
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
                    toast.info(if v.trim().is_empty() { "No command will run after downloads." } else { "Saved. It runs after the next finished download." });
                }
                Err(e) => toast.error(format!("Couldn't save the command: {e}")),
            }
        });
    };
    view! {
        <Card title="After a download" hint="A command to run each time a manga file finishes downloading, for example to copy it to an e-reader or add it to another library. It runs in your system shell and can only be set from this computer.">
            <input class=format!("{INPUT} font-mono") placeholder="cp \"$YOMIMI_FILE\" ~/Books/" prop:value=move || command.get()
                on:input=move |_| touched.set_value(true)
                on:change=move |e| save(event_target_value(&e))/>
            <p class="text-xs leading-relaxed text-faint">"Variables: YOMIMI_FILE (the file or folder), YOMIMI_FOLDER, YOMIMI_SERIES, YOMIMI_CHAPTERS (like 1,2,3), YOMIMI_FORMAT (cbz, epub, pdf or raw) and YOMIMI_SOURCE. On Windows, write them as %YOMIMI_FILE%. Leave empty to run nothing."</p>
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
        <Card title="Accent colour" hint="Used for buttons, highlights and progress bars.">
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
        <Card title="Background image" hint="Shown softly behind the app. The image is copied into yomimi's data folder.">
            <Row label="Image">
                <Show when=move || appearance.get().background.is_some()>
                    <button class=BTN_GHOST on:click=clear>"Remove"</button>
                </Show>
                <button class=BTN on:click=pick>
                    {move || if appearance.get().background.is_some() { "Change…" } else { "Choose…" }}
                </button>
            </Row>
            <Show when=move || appearance.get().background.is_some()>
                <Row label="Visibility" hint="How strongly the image shows through.">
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
                <SwitchRow label="Blur" value=setting(|s| s.appearance.background_blur) set=|s, v| s.appearance.background_blur = v/>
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
                    toast.info(format!("Installed {}", e.name));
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
                    toast.info(format!("Installed {}", e.name));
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
            "yomimi includes a built-in MangaDex source that uses its official API. Other sites come through extensions: Lua scripts you install yourself. Only install ones you trust, and respect the terms and laws that apply to the sites they use."
        </div>
        <Card title="Installed">
            {move || match installed.get() {
                None => view! { <Spinner/> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <p class="text-sm text-muted">"No extensions installed."</p> }.into_any(),
                Some(Ok(list)) => view! {
                    <div class="-my-2 flex flex-col divide-y divide-border">
                        {list.into_iter().map(|e| view! { <ExtensionRow e=e on_change=Callback::new(move |_| installed.refetch())/> }).collect_view()}
                    </div>
                }.into_any(),
            }}
            <div class="flex flex-wrap gap-2 border-t border-border pt-4">
                <input class=INPUT style="flex:1 1 16rem" placeholder="https://…/source.lua" prop:value=move || url.get() on:input=move |e| url.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { install(url.get_untracked()) }/>
                <button class=BTN_PRIMARY disabled=move || busy.get() || url.get().trim().is_empty() on:click=move |_| install(url.get_untracked())>"Install"</button>
                <button class=BTN on:click=install_file><Icon name="file" class="h-4 w-4"/>"From file"</button>
                <button class=BTN_GHOST title="Reload" on:click=reload><Icon name="refresh" class="h-4 w-4"/></button>
            </div>
        </Card>
        <Card title="Repository" hint="An extension repository is a URL to an index.json listing extensions. See extensions/README.md for the format.">
            <div class="flex gap-2">
                <input class=INPUT placeholder="https://…/index.json" prop:value=move || repo_url.get()
                    on:change=move |e| {
                        let v = event_target_value(&e).trim().to_string();
                        update_settings_then(move |s| s.extension_repo = v, load_index);
                    }/>
                <button class=BTN title="Refresh the list" aria-label="Refresh the list" disabled=move || index_loading.get() on:click=move |_| load_index()><Icon name="refresh" class="h-4 w-4"/></button>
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
                                let label = match &have {
                                    None => "Install",
                                    Some(v) if *v != r.version => "Update",
                                    Some(_) => "Installed",
                                };
                                let disabled = label == "Installed";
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
        MediaKind::Anime => ("Anime", "tv"),
        MediaKind::Manga => ("Manga", "book"),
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
                    <span class="rounded-md bg-raised px-1.5 py-0.5 text-[11px] font-medium text-muted">"Built in"</span>
                </Show>
                <Show when=move || confirm.get() fallback=move || (!builtin).then(|| view! {
                    <button class=BTN_GHOST title="Uninstall" on:click=move |_| confirm.set(true)><Icon name="trash" class="h-4 w-4"/></button>
                })>
                    <button class=BTN_GHOST on:click=move |_| confirm.set(false)>"Cancel"</button>
                    <button class="rounded-pill bg-danger/15 px-3 py-1.5 text-sm text-danger hover:bg-danger/25" on:click=uninstall>"Uninstall"</button>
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
                Ok(Some(p)) => toast.info(format!("Saved to {p}")),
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
                    toast.info(format!("Imported {n} entries"));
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
                    toast.info("Page cache cleared.");
                }
                Err(e) => toast.error(format!("Couldn't clear the page cache: {e}")),
            }
        });
    };

    view! {
        <Card title=t("settings.general")>
            <Row label="Language" hint="The interface reloads to apply it.">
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
            <SwitchRow label="Show adult content" value=setting(|s| s.show_adult) set=|s, v| s.show_adult = v/>
            <SwitchRow label="Offline mode" hint="Only downloaded chapters and local files; no network requests." value=setting(|s| s.offline_mode) set=|s, v| s.offline_mode = v/>
        </Card>
        <Card title=t("settings.data")>
            <Row label="Backup" hint="Your library, progress, source links and settings as JSON. The AniList token is not included.">
                <button class=BTN on:click=export>"Export"</button>
                <button class=BTN on:click=import>"Import"</button>
            </Row>
            <Row label="Page cache" hint="Manga pages kept on disk for faster re-reading.">
                <span class="text-xs tabular-nums text-muted">{move || cache.get().and_then(|r| r.ok()).map(fmt_bytes).unwrap_or_default()}</span>
                <select class=SELECT on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(2048); update_settings(move |s| s.page_cache_mb = v) }>
                    {[512u64, 1024, 2048, 4096, 8192].into_iter().map(|mb| view! {
                        <option value=mb.to_string() selected=move || setting(|s| s.page_cache_mb).get() == mb>{fmt_bytes(mb * 1024 * 1024)}</option>
                    }).collect_view()}
                </select>
                <button class=BTN on:click=clear>"Clear"</button>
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
                    toast.info(format!("Deleted {name}"));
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
                Ok(0) => toast.info("Every download still has its file"),
                Ok(n) => toast.info(format!("Removed {n} missing download(s) from the list")),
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
        <Card title="Storage" hint="What yomimi keeps on this computer. Your library and history live in the database and are never removed here.">
            {move || match usage.get() {
                None => view! { <div class="grid h-16 place-items-center"><Spinner/></div> }.into_any(),
                Some(Err(e)) => view! { <p class="text-sm text-danger">{e}</p> }.into_any(),
                Some(Ok(u)) => {
                    let manga_total: u64 = u.manga.iter().map(|m| m.bytes).sum();
                    let parts = [
                        ("Saved chapters", manga_total, "bg-accent"),
                        ("Page cache", u.page_cache, "bg-sky-400"),
                        ("Other downloads", u.other_downloads, "bg-emerald-400"),
                        ("Database", u.database, "bg-amber-400"),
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
                        <Row label="Page cache" hint="Pages read online, kept to open faster next time.">
                            <button class=BTN on:click=clear_cache>"Clear cache"</button>
                        </Row>
                        <Row label="Download list" hint="Forget finished downloads whose files were moved or deleted.">
                            <button class=BTN on:click=prune>"Clean up"</button>
                        </Row>
                        <div>
                            <p class="mb-2 text-sm">"Saved chapters by series"</p>
                            {if u.manga.is_empty() {
                                view! { <p class="text-xs text-faint">"No downloaded chapters yet."</p> }.into_any()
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
                                                    <span class="text-xs text-faint">{format!("{} file{}", m.files, if m.files == 1 { "" } else { "s" })}</span>
                                                    <span class="w-20 text-right text-xs tabular-nums text-muted">{fmt_bytes(m.bytes)}</span>
                                                    {move || if asking() {
                                                        let n = n2.clone();
                                                        view! {
                                                            <span class="flex items-center gap-1">
                                                                <button class="rounded-pill bg-danger px-2.5 py-1 text-xs font-medium text-white disabled:opacity-50" disabled=move || busy.get() on:click=move |_| delete_series(n.clone())>"Delete"</button>
                                                                <button class="rounded-pill px-2 py-1 text-xs text-muted hover:text-text" on:click=move |_| confirm.set(None)>"Keep"</button>
                                                            </span>
                                                        }.into_any()
                                                    } else {
                                                        let n = n3.clone();
                                                        view! {
                                                            <button class="grid h-7 w-7 place-items-center rounded-full text-faint hover:bg-hover hover:text-danger" title="Delete this series' downloads" on:click=move |_| confirm.set(Some(n.clone()))>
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
        ("system", "System resolver"),
        ("cloudflare", "Cloudflare (1.1.1.1)"),
        ("google", "Google"),
        ("adguard", "AdGuard"),
        ("custom", "Custom"),
    ];
    view! {
        <Card title="Network" hint="DNS-over-HTTPS looks up sources and AniList over an encrypted connection, which gets around DNS blocking by some networks. If it fails, yomimi falls back to the system resolver. Torrents aren't affected.">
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
                <button class=BTN disabled=move || testing.get() on:click=test>{move || if testing.get() { "Testing…" } else { "Test" }}</button>
            </Row>
            <Show when=move || dns.get().provider == "custom">
                <Row label="Server" hint="A JSON DoH endpoint, like https://dns.example/resolve">
                    <input class=format!("{INPUT} w-72") placeholder="https://" prop:value=move || custom.get()
                        on:input=move |e| custom.set(event_target_value(&e))
                        on:change=move |_| {
                            let v = custom.get_untracked().trim().to_string();
                            if !v.is_empty() && !v.starts_with("https://") {
                                toast.error("The address must start with https://");
                                return;
                            }
                            update_settings(move |s| s.dns.custom = v)
                        }/>
                </Row>
            </Show>
            {move || result.get().map(|r| match r {
                Ok(t) => view! {
                    <p class="text-xs text-success">
                        {format!("{} answered in {} ms: {}", if t.via_doh { "DNS-over-HTTPS" } else { "System resolver" }, t.millis, t.addresses.into_iter().take(3).collect::<Vec<_>>().join(", "))}
                    </p>
                }.into_any(),
                Err(e) => view! { <p class="text-xs text-danger">{e}</p> }.into_any(),
            })}
            <Show when=changed>
                <p class="rounded-xl bg-accent-bg px-3 py-2 text-xs text-accent-fg">"Restart yomimi to use the new DNS setting."</p>
            </Show>
        </Card>
    }
}

// ---- about -------------------------------------------------------------------------------

#[component]
fn AboutSection() -> impl IntoView {
    let toast = toasts();
    let info = LocalResource::new(ipc::app_info);
    let update = RwSignal::new(None::<Option<String>>);
    let checking = RwSignal::new(false);
    let installing = RwSignal::new(false);

    let check = move |_| {
        checking.set(true);
        leptos::task::spawn_local(async move {
            match ipc::check_update().await {
                Ok(v) => update.set(Some(v)),
                Err(e) => toast.error(e),
            }
            checking.set(false);
        });
    };
    let install = move |_| {
        installing.set(true);
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::install_update().await {
                toast.error(e);
            }
            installing.set(false);
        });
    };

    view! {
        <section class="mb-5 flex flex-col items-center rounded-2xl bg-surface px-5 py-8 text-center ring-1 ring-border">
            <img src="/mark.svg" alt="" class="h-20 w-20"/>
            <p class="mt-3 text-lg font-semibold">"yomimi"</p>
            <p class="text-sm text-muted">{move || info.get().and_then(|r| r.ok()).map(|i| format!("Version {}", i.version)).unwrap_or_default()}</p>
            <div class="mt-4 flex items-center gap-2">
                {move || match update.get() {
                    Some(Some(v)) => view! {
                        <button class=BTN_PRIMARY disabled=move || installing.get() on:click=install>
                            {move || installing.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                            {format!("Install {v} and restart")}
                        </button>
                    }.into_any(),
                    Some(None) => view! { <p class="text-sm text-success">"You're on the latest version."</p> }.into_any(),
                    None => view! {
                        <button class=BTN disabled=move || checking.get() on:click=check>
                            {move || checking.get().then(|| view! { <Spinner class="h-4 w-4"/> })}
                            "Check for updates"
                        </button>
                    }.into_any(),
                }}
            </div>
        </section>
        <Card title="Paths">
            {move || info.get().and_then(|r| r.ok()).map(|i| view! {
                <dl class="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 text-xs">
                    <dt class="text-muted">"Data"</dt><dd class="break-all font-mono">{i.data_dir}</dd>
                    <dt class="text-muted">"Downloads"</dt><dd class="break-all font-mono">{i.downloads_dir}</dd>
                    <dt class="text-muted">"ffmpeg"</dt><dd class="break-all font-mono">{i.ffmpeg}</dd>
                    <dt class="text-muted">"Encoder"</dt><dd class="font-mono">{i.encoder.unwrap_or_else(|| "not detected yet".into())}</dd>
                </dl>
            })}
        </Card>
        <p class="text-center text-xs leading-relaxed text-faint">
            "Metadata from AniList. Skip times from AniSkip. Playback by ffmpeg. yomimi hosts no content."
        </p>
    }
}
