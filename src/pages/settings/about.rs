use super::*;

#[component]
pub(super) fn AboutSection() -> impl IntoView {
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
