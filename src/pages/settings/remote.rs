use super::*;

#[component]
pub(super) fn RemoteSection() -> impl IntoView {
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
    let https = setting(|s| s.remote.https);
    let set_https = Callback::new(move |v: bool| {
        update_settings_then(move |s| s.remote.https = v, move || status.refetch());
    });
    let signing_out = RwSignal::new(false);
    let sign_out_all = move |_| {
        signing_out.set(true);
        leptos::task::spawn_local(async move {
            match ipc::remote_sign_out_all().await {
                Ok(_) => {
                    toast.info(t("settings.remote_signed_out"));
                    status.refetch();
                }
                Err(e) => toast.error(e),
            }
            signing_out.set(false);
        });
    };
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
            <Row label=t("settings.remote_https") hint=t("settings.remote_https_hint")>
                <Toggle value=https on_change=set_https/>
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
                            {(!s.https).then(|| view! { <p class="mt-1 text-xs text-faint">{t("settings.remote_unencrypted")}</p> })}
                            {s.fingerprint.map(|f| view! {
                                <p class="mt-3 text-xs text-muted">{t("settings.remote_fingerprint")}</p>
                                <code class="mt-1 block select-all break-all text-xs text-accent-fg">{f}</code>
                            })}
                        </div>
                        <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-raised p-4">
                            <div>
                                <p class="text-sm">{tf("settings.remote_devices", &[&s.devices.to_string()])}</p>
                                <p class="mt-1 text-xs text-faint">{t("settings.remote_sign_out_hint")}</p>
                            </div>
                            <button class=BTN disabled=move || signing_out.get() on:click=sign_out_all>{t("settings.remote_sign_out_all")}</button>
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
