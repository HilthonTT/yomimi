use super::*;

#[component]
pub(super) fn DownloadsSection() -> impl IntoView {
    let toast = toasts();
    let builtins = LocalResource::new(|| async {
        ipc::list_extensions()
            .await
            .map(|v| v.into_iter().filter(|e| e.builtin).collect::<Vec<_>>())
    });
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
        {ipc::is_tauri().then(|| view! { <KindleCard/> <PostCommandCard/> })}
    }
}

#[component]
fn KindleCard() -> impl IntoView {
    let toast = toasts();
    let has_password = LocalResource::new(ipc::kindle_has_password);
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let k = setting(|s| s.kindle.clone());
    let save_password = move |_| {
        let pw = password.get_untracked();
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::kindle_set_password(&pw).await {
                Ok(()) => {
                    password.set(String::new());
                    toast.info(t("settings.password_saved"));
                    has_password.refetch();
                }
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };
    let test = move |_| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match ipc::kindle_test().await {
                Ok(()) => toast.info(t("settings.kindle_works")),
                Err(e) => toast.error(e),
            }
            busy.set(false);
        });
    };
    view! {
        <Card title=t("settings.kindle") hint=t("settings.kindle_hint")>
            <SwitchRow label=t("settings.kindle_enabled") hint=t("settings.kindle_enabled_hint") value=setting(|s| s.kindle.enabled) set=|s, v| s.kindle.enabled = v/>
            <Row label=t("settings.kindle_to")>
                <input class=format!("{INPUT} w-64") type="email" placeholder="name@kindle.com" prop:value=move || k.get().to
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.kindle.to = v) }/>
            </Row>
            <Row label=t("settings.kindle_from") hint=t("settings.kindle_from_hint")>
                <input class=format!("{INPUT} w-64") type="email" prop:value=move || k.get().from
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.kindle.from = v) }/>
            </Row>
            <Row label=t("settings.password") hint=t("settings.kindle_password_hint")>
                <input class=INPUT style="width: 14rem" type="password" placeholder=move || if has_password.get().and_then(|r| r.ok()).unwrap_or(false) { t("settings.change_password") } else { t("settings.set_password") }
                    prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                <button class=BTN disabled=move || busy.get() || password.get().trim().is_empty() on:click=save_password>{t("action.save")}</button>
            </Row>
            <Row label=t("settings.kindle_server")>
                <input class=format!("{INPUT} w-64") prop:value=move || k.get().host
                    on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.kindle.host = v) }/>
                <input class=INPUT style="width: 6rem" type="number" prop:value=move || k.get().port.to_string()
                    on:change=move |e| {
                        match event_target_value(&e).trim().parse::<u16>() {
                            Ok(v) if v > 0 => update_settings(move |s| s.kindle.port = v),
                            _ => reject_input(&e, k.get_untracked().port.to_string(), t("settings.kindle_port_invalid")),
                        }
                    }/>
            </Row>
            <button class=format!("{BTN} self-start") disabled=move || busy.get() on:click=test>{t("settings.kindle_test")}</button>
        </Card>
    }
}

#[component]
pub(super) fn PostCommandCard() -> impl IntoView {
    let toast = toasts();
    let command = RwSignal::new(String::new());
    let touched = StoredValue::new(false);
    leptos::task::spawn_local(async move {
        if let Ok(c) = ipc::post_download_command().await
            && touched.try_get_value() == Some(false)
        {
            command.set(c);
        }
    });
    let save = move |v: String| {
        leptos::task::spawn_local(async move {
            match ipc::set_post_download_command(&v).await {
                Ok(()) => {
                    command.set(v.trim().to_string());
                    toast.info(if v.trim().is_empty() {
                        t("settings.post_cmd_cleared")
                    } else {
                        t("settings.post_cmd_saved")
                    });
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
