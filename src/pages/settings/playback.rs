use super::*;

pub(super) fn ratio_input() -> impl IntoView {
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

pub(super) fn limit_input(
    value: Signal<Option<u32>>,
    set: fn(&mut Settings, Option<u32>),
) -> impl IntoView {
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
pub(super) fn PlaybackSection() -> impl IntoView {
    let toast = toasts();
    let detecting = RwSignal::new(false);
    let encoder = setting(|s| s.hw_encoder.clone());
    let detect = move |_| {
        detecting.set(true);
        leptos::task::spawn_local_scoped(async move {
            match ipc::detect_encoder().await {
                Ok(e) => {
                    let label = e
                        .clone()
                        .unwrap_or_else(|| t("settings.encoder_software").into());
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
pub(super) fn TorrentSitesCard() -> impl IntoView {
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
        let site = TorrentSite {
            kind: new_kind.get_untracked(),
            url,
            enabled: true,
        };
        if sites
            .get_untracked()
            .iter()
            .any(|s| s.host() == site.host())
        {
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
pub(super) fn ExternalPlayerCard() -> impl IntoView {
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
pub(super) fn TorrentClientCard() -> impl IntoView {
    let toast = toasts();
    let kind = setting(|s| s.torrent_client.kind.clone());
    let ctx = expect_context::<AppSettings>().0;
    let testing = RwSignal::new(false);
    let text_row = |label: &'static str,
                    hint: &'static str,
                    placeholder: Signal<String>,
                    get: fn(&Settings) -> String,
                    set: fn(&mut Settings, String),
                    password: bool| {
        view! {
            <Row label=label hint=hint>
                <input class=INPUT style="width: 16rem" type=if password { "password" } else { "text" } placeholder=move || placeholder.get()
                    prop:value=move || setting(get).get()
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| set(s, v)) }/>
            </Row>
        }
    };
    let test = move |_| {
        let Some(cfg) = ctx.get_untracked().map(|s| s.torrent_client) else {
            return;
        };
        testing.set(true);
        leptos::task::spawn_local(async move {
            match ipc::test_torrent_client(&cfg).await {
                Ok(v) => toast.info(tf("settings.connected_to", &[&v])),
                Err(e) => toast.error(e),
            }
            testing.set(false);
        });
    };
    let default_url =
        Signal::derive(move || yomimi_core::TorrentClient::default_url(&kind.get()).to_string());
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
pub(super) fn JimakuCard() -> impl IntoView {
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
pub(super) fn DebridCard() -> impl IntoView {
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
    let remove_button = move || {
        view! {
            <button class=move || if confirm_forget.get() { BTN_DANGER } else { BTN_GHOST } on:click=forget>{move || if confirm_forget.get() { t("settings.click_again_remove") } else { t("settings.remove_key") }}</button>
        }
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
pub(super) fn DiscordCard() -> impl IntoView {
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
