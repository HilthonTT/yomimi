use super::*;

#[component]
pub(super) fn ExtensionsSection() -> impl IntoView {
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
            if index_request.try_get_value() == Some(request) {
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
        <super::moving::MoveCard installed=installed/>
    }
}

pub(super) fn resolve(index_url: &str, file: &str) -> String {
    if file.starts_with("http://") || file.starts_with("https://") {
        file.to_string()
    } else {
        let base = index_url
            .rsplit_once('/')
            .map(|(b, _)| b)
            .unwrap_or(index_url);
        format!("{base}/{}", file.trim_start_matches("./"))
    }
}

#[component]
pub(super) fn KindBadge(kind: MediaKind) -> impl IntoView {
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
pub(super) fn ExtensionRow(e: ExtensionInfo, on_change: Callback<()>) -> impl IntoView {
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
