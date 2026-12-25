use super::*;

/// When a list service last synced, or why it can't.
pub(super) fn sync_line(sync: yomimi_core::SyncStatus) -> impl IntoView {
    let last = sync
        .last_ok
        .map(|at| tf("settings.last_synced", &[&ago(at)]));
    let error = sync.error.map(|e| tf("settings.sync_failed", &[&e]));
    view! {
        {error.map(|e| view! { <p class="mt-1 text-xs text-danger" role="status">{e}</p> })}
        {last.map(|l| view! { <p class="mt-0.5 text-xs text-faint">{l}</p> })}
    }
}

// ---- account --------------------------------------------------------------------------

#[component]
pub(super) fn AccountSection() -> impl IntoView {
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
        let _ =
            window().open_with_url_and_target("https://anilist.co/settings/developer", "_blank");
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
        <super::mangaupdates::MangaUpdatesCard/>
        <super::shikimori::ShikimoriCard/>
    }
}

#[component]
pub(super) fn KitsuCard() -> impl IntoView {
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
    let run = move |key: &'static str,
                    done: Option<&'static str>,
                    fut: std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<yomimi_core::KitsuState, String>>>,
    >| {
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
        run(
            "login",
            None,
            Box::pin(async move { ipc::kitsu_login(&e, &p).await }),
        );
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::kitsu_logout().await;
            load();
        });
    };
    let spinner_or = move |key: &'static str, icon: &'static str| {
        move || {
            if busy.get() == Some(key) {
                view! { <Spinner class="h-4 w-4"/> }.into_any()
            } else {
                view! { <Icon name=icon class="h-4 w-4"/> }.into_any()
            }
        }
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
pub(super) fn SimklCard() -> impl IntoView {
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
    let run = move |key: &'static str,
                    done: Option<&'static str>,
                    fut: std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<yomimi_core::SimklState, String>>>,
    >| {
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
        move || {
            if busy.get() == Some(key) {
                view! { <Spinner class="h-4 w-4"/> }.into_any()
            } else {
                view! { <Icon name=icon class="h-4 w-4"/> }.into_any()
            }
        }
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
pub(super) fn MalCard() -> impl IntoView {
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
        move || {
            if busy.get() == Some(key) {
                view! { <Spinner class="h-4 w-4"/> }.into_any()
            } else {
                view! { <Icon name=icon class="h-4 w-4"/> }.into_any()
            }
        }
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
