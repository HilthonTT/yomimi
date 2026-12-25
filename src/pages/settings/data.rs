use super::*;

#[component]
pub(super) fn DataSection() -> impl IntoView {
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
                        let relabel = ctx.with_untracked(|c| {
                            c.as_ref().is_some_and(|c| c.language != s.language)
                        });
                        settings_loaded(s);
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
                    let chosen = event_target_value(&e);
                    let saved = chosen.clone();
                    update_settings_then(move |s| s.language = chosen, move || {
                        if ctx.with_untracked(|s| s.as_ref().is_some_and(|s| s.language == saved)) {
                            let _ = window().location().reload();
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
            <SwitchRow label=t("settings.incognito") hint=t("settings.incognito_hint") value=setting(|s| s.incognito) set=|s, v| s.incognito = v/>
            {ipc::is_tauri().then(|| view! {
                <SwitchRow label=t("settings.close_to_tray") hint=t("settings.close_to_tray_hint") value=setting(|s| s.close_to_tray) set=|s, v| s.close_to_tray = v/>
            })}
        </Card>
        {ipc::is_tauri().then(|| view! { <LockCard/> })}
        <Card title=t("settings.data")>
            <Row label=t("settings.backup") hint=t("settings.backup_hint")>
                <button class=BTN on:click=export>{t("settings.export")}</button>
                <button class=BTN on:click=import>{t("settings.import")}</button>
            </Row>
            {ipc::is_tauri().then(|| view! { <AutoBackupRows/> })}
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
fn LockCard() -> impl IntoView {
    let toast = toasts();
    let lock = expect_context::<crate::components::lock::AppLock>().0;
    let enabled = Memo::new(move |_| lock.get().enabled);
    let [current, new, again] = [(); 3].map(|()| RwSignal::new(String::new()));
    let busy = RwSignal::new(false);
    let save = move |password: Option<String>| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::set_lock_password(&current.get_untracked(), password.as_deref()).await {
                Ok(status) => {
                    lock.set(status);
                    for field in [current, new, again] {
                        field.set(String::new());
                    }
                    toast.info(t(if status.enabled {
                        "lock.saved"
                    } else {
                        "lock.removed"
                    }));
                }
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };
    let mismatch = move || !again.get().is_empty() && new.get() != again.get();
    let incomplete = move || {
        busy.get()
            || new.get().chars().count() < 4
            || new.get() != again.get()
            || (enabled.get() && current.get().is_empty())
    };
    let field = move |label: &'static str, value: RwSignal<String>| {
        view! {
            <Row label=t(label)>
                <input class=INPUT style="width: 14rem" type="password" autocomplete="off" aria-label=t(label)
                    prop:value=move || value.get() on:input=move |e| value.set(event_target_value(&e))/>
            </Row>
        }
    };
    view! {
        <Card title=t("lock.app_lock") hint=t("lock.hint")>
            <Show when=move || enabled.get()>
                <Row label=t("lock.after") hint=t("lock.after_hint")>
                    <select class=SELECT aria-label=t("lock.after") on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(15); update_settings(move |s| s.lock_after_minutes = v) }>
                        {[0u32, 1, 5, 15, 30, 60].into_iter().map(|n| view! {
                            <option value=n.to_string() selected=move || setting(|s| s.lock_after_minutes).get() == n>
                                {if n == 0 { t("lock.never").to_string() } else { tf("settings.minutes", &[&n.to_string()]) }}
                            </option>
                        }).collect_view()}
                    </select>
                </Row>
                {field("lock.current", current)}
            </Show>
            {field("lock.new", new)}
            {field("lock.again", again)}
            <div class="flex flex-wrap items-center justify-end gap-2">
                <p class="flex-1 text-xs text-danger">{move || mismatch().then(|| t("lock.mismatch"))}</p>
                <Show when=move || enabled.get()>
                    <button class=BTN disabled=move || busy.get() || current.get().is_empty() on:click=move |_| save(None)>{t("lock.turn_off")}</button>
                </Show>
                <button class=BTN disabled=incomplete on:click=move |_| save(Some(new.get_untracked()))>
                    {move || t(if enabled.get() { "settings.change_password" } else { "lock.turn_on" })}
                </button>
            </div>
        </Card>
    }
}

#[component]
fn AutoBackupRows() -> impl IntoView {
    let toast = toasts();
    let status = LocalResource::new(ipc::backup_status);
    let auto = setting(|s| s.auto_backup.clone());
    let busy = RwSignal::new(false);
    let run = move |_| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::backup_now().await {
                Ok(Some(path)) => toast.info(tf("settings.saved_to", &[&path])),
                Ok(None) => toast.info(t("settings.backup_empty")),
                Err(e) => toast.error(e),
            }
            status.refetch();
            busy.set(false);
        });
    };
    let set_folder = move |folder: Option<String>| {
        update_settings_then(
            move |s| s.auto_backup.folder = folder,
            move || status.refetch(),
        )
    };
    let choose = move |_| {
        leptos::task::spawn_local_scoped(async move {
            match ipc::choose_folder().await {
                Ok(Some(folder)) => set_folder(Some(folder)),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let open = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::open_backups_folder().await {
                toast.error(e);
            }
        });
    };
    let known = move || status.get().and_then(|r| r.ok()).unwrap_or_default();
    let every = [
        (12u32, "settings.every_12h"),
        (24, "settings.every_day"),
        (72, "settings.every_3d"),
        (168, "settings.every_week"),
    ];
    view! {
        <SwitchRow label=t("settings.auto_backup") hint=t("settings.auto_backup_hint") value=setting(|s| s.auto_backup.enabled) set=|s, v| s.auto_backup.enabled = v/>
        <Show when=move || auto.get().enabled>
            <Row label=t("settings.backup_schedule")>
                <select class=SELECT aria-label=t("settings.backup_schedule") on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(24); update_settings(move |s| s.auto_backup.every_hours = v) }>
                    {every.into_iter().map(|(hours, label)| view! {
                        <option value=hours.to_string() selected=move || auto.get().every_hours == hours>{t(label)}</option>
                    }).collect_view()}
                </select>
                <select class=SELECT aria-label=t("settings.backup_keep") on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(7); update_settings(move |s| s.auto_backup.keep = v) }>
                    {[3u32, 7, 14, 30].into_iter().map(|n| view! {
                        <option value=n.to_string() selected=move || auto.get().keep == n>{tf("settings.keep_n", &[&n.to_string()])}</option>
                    }).collect_view()}
                </select>
            </Row>
        </Show>
        <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="min-w-0">
                <p class="text-sm">{t("settings.backup_folder")}</p>
                <p class="mt-0.5 break-all text-xs text-faint">{move || known().folder}</p>
                <p class="mt-0.5 text-xs text-faint">{move || known().last.map(|at| tf("settings.last_backup", &[&ago(at)]))}</p>
                {move || known().error.map(|e| view! { <p class="mt-0.5 text-xs text-danger">{e}</p> })}
            </div>
            <div class="flex flex-wrap items-center gap-2">
                <button class=BTN disabled=move || busy.get() on:click=run>{t("settings.backup_now")}</button>
                <button class=BTN on:click=choose>{t("settings.change_ellipsis")}</button>
                <Show when=move || auto.get().folder.is_some()>
                    <button class=BTN_GHOST on:click=move |_| set_folder(None)>{t("settings.use_default")}</button>
                </Show>
                <button class=BTN_GHOST title=t("settings.open_folder") aria-label=t("settings.open_folder") on:click=open><Icon name="folder" class="h-4 w-4"/></button>
            </div>
        </div>
    }
}

#[component]
pub(super) fn StorageCard(
    on_clear_cache: Callback<()>,
    cache_cleared: RwSignal<u32>,
) -> impl IntoView {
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
pub(super) fn DnsCard() -> impl IntoView {
    let toast = toasts();
    let dns = setting(|s| s.dns.clone());
    let saved = StoredValue::new(None::<yomimi_core::Dns>);
    Effect::new(move |_| {
        if saved.get_value().is_none()
            && let Some(d) = expect_context::<AppSettings>()
                .0
                .with(|s| s.as_ref().map(|s| s.dns.clone()))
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
