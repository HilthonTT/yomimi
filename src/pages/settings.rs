use leptos::prelude::*;
use yomimi_core::{ExtensionInfo, MediaKind, ReaderFit, ReaderMode, ReadingDirection, RepoExtension, Settings};

use crate::app::{AppSettings, Auth, refresh_auth};
use crate::components::icons::Icon;
use crate::components::toasts::toasts;
use crate::components::ui::{BTN, BTN_GHOST, BTN_PRIMARY, INPUT, PageHeader, SELECT, Spinner, Tabs, Toggle};
use crate::i18n::{LANGUAGES, t};
use crate::ipc;
use crate::util::fmt_bytes;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Account,
    Playback,
    Reader,
    Extensions,
    Data,
    About,
}

/// Applies a change to the settings and persists it.
fn update_settings(f: impl FnOnce(&mut Settings) + 'static) {
    let ctx = expect_context::<AppSettings>().0;
    let toast = toasts();
    let Some(mut s) = ctx.get_untracked() else { return };
    f(&mut s);
    ctx.set(Some(s.clone()));
    leptos::task::spawn_local(async move {
        match ipc::save_settings(&s).await {
            Ok(saved) => ctx.set(Some(saved)),
            Err(e) => toast.error(e),
        }
    });
}

fn setting<T>(f: impl Fn(&Settings) -> T + Send + Sync + 'static) -> Signal<T>
where
    T: Default + Send + Sync + Clone + 'static,
{
    let ctx = expect_context::<AppSettings>().0;
    Signal::derive(move || ctx.with(|s| s.as_ref().map(&f).unwrap_or_default()))
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let section = RwSignal::new(Section::Account);
    let options = vec![
        (Section::Account, t("settings.account").to_string()),
        (Section::Playback, t("settings.playback").to_string()),
        (Section::Reader, t("settings.reader").to_string()),
        (Section::Extensions, t("settings.extensions").to_string()),
        (Section::Data, t("settings.data").to_string()),
        (Section::About, t("settings.about").to_string()),
    ];
    view! {
        <div class="pb-16">
            <PageHeader title=t("nav.settings")/>
            <div class="max-w-3xl px-10">
                <div class="mb-6 overflow-x-auto"><Tabs options=options value=section/></div>
                {move || match section.get() {
                    Section::Account => view! { <AccountSection/> }.into_any(),
                    Section::Playback => view! { <PlaybackSection/> }.into_any(),
                    Section::Reader => view! { <ReaderSection/> }.into_any(),
                    Section::Extensions => view! { <ExtensionsSection/> }.into_any(),
                    Section::Data => view! { <DataSection/> }.into_any(),
                    Section::About => view! { <AboutSection/> }.into_any(),
                }}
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
        <Row label=label hint=hint.unwrap_or_default()>
            <Toggle value=value on_change=Callback::new(move |v| update_settings(move |s| set(s, v)))/>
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
        leptos::task::spawn_local(async move {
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
        leptos::task::spawn_local(async move {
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
                            <p class="text-xs text-muted">{if pending > 0 { format!("{pending} change(s) waiting to sync") } else { "Everything is synced".to_string() }}</p>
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
    }
}

// ---- playback & torrents -----------------------------------------------------------------

fn limit_input(value: Signal<Option<u32>>, set: fn(&mut Settings, Option<u32>)) -> impl IntoView {
    view! {
        <input class="h-10 w-28 rounded-xl border border-border bg-bg px-3 text-sm focus:border-accent focus:outline-none" type="number" min="0" placeholder="Unlimited"
            prop:value=move || value.get().map(|v| v.to_string()).unwrap_or_default()
            on:change=move |e| {
                let v = event_target_value(&e).trim().parse::<u32>().ok().filter(|v| *v > 0);
                update_settings(move |s| set(s, v));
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
        leptos::task::spawn_local(async move {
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
        leptos::task::spawn_local(async move {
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
        <Card title=t("settings.torrents") hint="Seeding shares finished episodes back with the swarm while yomimi is open.">
            <SwitchRow label="Seed after downloading" value=setting(|s| s.seeding_enabled) set=|s, v| s.seeding_enabled = v/>
            <SwitchRow label="Keep files after watching" hint="Off removes a torrent's files once you finish the episode." value=setting(|s| s.keep_torrents_after_watch) set=|s, v| s.keep_torrents_after_watch = v/>
            <Row label="Download limit">{limit_input(setting(|s| s.download_limit_kbps), |s, v| s.download_limit_kbps = v)}</Row>
            <Row label="Upload limit">{limit_input(setting(|s| s.upload_limit_kbps), |s, v| s.upload_limit_kbps = v)}</Row>
            <Row label="Download folder" hint=Signal::derive(move || setting(|s| s.download_dir.clone()).get().unwrap_or_else(|| "Default (inside the app data folder)".into())).get_untracked()>
                <button class=BTN on:click=choose_dir><Icon name="folder" class="h-4 w-4"/>"Change"</button>
            </Row>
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

    let load_index = move || {
        if repo_url.get_untracked().trim().is_empty() {
            index.set(None);
            return;
        }
        leptos::task::spawn_local(async move {
            index.set(Some(ipc::repo_index(None).await));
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
            "yomimi ships without any sources. Extensions are Lua scripts you install yourself; only install ones you trust, and respect the terms and laws that apply to the sites they use."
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
                        update_settings(move |s| s.extension_repo = v);
                        set_timeout(load_index, std::time::Duration::from_millis(300));
                    }/>
                <button class=BTN on:click=move |_| load_index()><Icon name="refresh" class="h-4 w-4"/></button>
            </div>
            {move || match index.get() {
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
                <Show when=move || confirm.get() fallback=move || view! {
                    <button class=BTN_GHOST title="Uninstall" on:click=move |_| confirm.set(true)><Icon name="trash" class="h-4 w-4"/></button>
                }>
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
                Ok(()) => cache.refetch(),
                Err(e) => toast.error(e),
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
