use std::future::Future;
use std::pin::Pin;

use yomimi_core::ShikimoriState;

use super::accounts::sync_line;
use super::*;

#[component]
pub(super) fn ShikimoriCard() -> impl IntoView {
    let toast = toasts();
    let state = RwSignal::new(None::<ShikimoriState>);
    let client_id = setting(|s| s.shikimori_client_id.clone());
    let secret = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<&'static str>);
    let confirm_copy = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(s) = ipc::shikimori_state().await {
                state.try_set(Some(s));
            }
        });
    };
    load();
    ipc::on_event_scoped("auth-changed", move |_| load());
    ipc::on_event_scoped("library-changed", move |_| load());
    ipc::on_event_scoped("sync-changed", move |_| load());
    let run =
        move |key: &'static str,
              done: &'static str,
              fut: Pin<Box<dyn Future<Output = Result<ShikimoriState, String>>>>| {
            busy.set(Some(key));
            leptos::task::spawn_local(async move {
                match fut.await {
                    Ok(s) => {
                        state.try_set(Some(s));
                        toast.info(t(done));
                    }
                    Err(e) => {
                        toast.error(e);
                        // Part of it may have worked.
                        load();
                    }
                }
                busy.try_set(None);
            });
        };
    let login = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(e) = ipc::shikimori_login().await {
                toast.error(e);
            }
        });
    };
    let finish = move || {
        let input = code.get_untracked();
        if input.trim().is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            match ipc::shikimori_finish_login(&input).await {
                Ok(()) => {
                    code.try_set(String::new());
                    load();
                }
                Err(e) => toast.error(e),
            }
        });
    };
    let save_secret = move |value: String| {
        secret.set(String::new());
        run(
            "secret",
            if value.is_empty() {
                "settings.shiki_secret_removed"
            } else {
                "settings.shiki_secret_saved"
            },
            Box::pin(async move { ipc::shikimori_set_secret(&value).await }),
        );
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::shikimori_logout().await;
            load();
        });
    };
    let open_apps = move |_| {
        let _ =
            window().open_with_url_and_target("https://shikimori.io/oauth/applications", "_blank");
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
    let connected =
        Memo::new(move |_| state.with(|s| s.as_ref().is_some_and(|s| s.name.is_some())));
    let secret_set = Memo::new(move |_| state.with(|s| s.as_ref().is_some_and(|s| s.secret_set)));
    view! {
        {move || if connected.get() {
            view! {
                <Card title="Shikimori" hint=t("settings.shiki_connected_hint")>
                    {move || state.get().map(|s| view! {
                        <div class="flex items-center gap-4">
                            {s.avatar.clone().map(|p| view! { <img src=p alt="" class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                            <div class="min-w-0 flex-1">
                                <p class="font-medium">{s.name.clone()}</p>
                                <p class="text-xs text-muted">{match s.pending { 0 => t("settings.all_sent").to_string(), 1 => t("settings.one_pending_send").to_string(), n => tf("settings.n_pending_send", &[&n.to_string()]) }}</p>
                                {sync_line(s.sync.clone())}
                            </div>
                            <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| run("sync", "settings.shiki_sent", Box::pin(ipc::shikimori_sync_now()))>{spinner_or("sync", "refresh")}{t("settings.sync_now")}</button>
                            <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                        </div>
                    })}
                    <Row label=t("settings.shiki_copy") hint=t("settings.shiki_copy_hint")>
                        {move || if confirm_copy.get() {
                            view! {
                                <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                <button class=BTN_PRIMARY on:click=move |_| { confirm_copy.set(false); run("copy", "settings.shiki_copied", Box::pin(ipc::shikimori_copy_library())) }>{t("settings.copy_everything")}</button>
                            }.into_any()
                        } else {
                            view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}{t("settings.copy")}</button> }.into_any()
                        }}
                    </Row>
                </Card>
            }.into_any()
        } else {
            view! {
                <Card title="Shikimori" hint=t("settings.shiki_hint")>
                    <div class="flex flex-wrap items-center gap-3">
                        <button class=BTN_PRIMARY disabled=move || client_id.get().trim().is_empty() on:click=login>{tf("settings.login_with", &["Shikimori"])}</button>
                        <Show when=move || client_id.get().trim().is_empty()>
                            <span class="text-xs text-muted">{t("settings.client_id_first")}</span>
                        </Show>
                    </div>
                    <div class="border-t border-border pt-4">
                        <p class="mb-2 text-xs text-muted">{t("settings.shiki_code_hint")}</p>
                        <form class="flex gap-2" on:submit=move |e| { e.prevent_default(); finish() }>
                            <input class=INPUT placeholder="yomimi://shikimori?code=…" prop:value=move || code.get() on:input=move |e| code.set(event_target_value(&e))/>
                            <button type="submit" class=BTN>{t("settings.connect")}</button>
                        </form>
                    </div>
                    <div class="flex flex-col gap-2 border-t border-border pt-4">
                        <p class="text-xs text-muted">{t("settings.shiki_client_hint")}</p>
                        <div class="flex gap-2">
                            <input class=INPUT placeholder=t("settings.client_id") prop:value=move || client_id.get()
                                on:change=move |e| { let v = event_target_value(&e).trim().to_string(); update_settings(move |s| s.shikimori_client_id = v); }/>
                            <button class=BTN on:click=open_apps>{tf("settings.open", &["Shikimori"])}</button>
                        </div>
                        <form class="flex gap-2" on:submit=move |e| { e.prevent_default(); let v = secret.get_untracked().trim().to_string(); if !v.is_empty() { save_secret(v) } }>
                            <input class=INPUT type="password" autocomplete="off"
                                placeholder=move || if secret_set.get() { t("settings.shiki_secret_set") } else { t("settings.shiki_secret") }
                                prop:value=move || secret.get() on:input=move |e| secret.set(event_target_value(&e))/>
                            <button type="submit" class=BTN disabled=move || secret.get().trim().is_empty()>{t("action.save")}</button>
                            <Show when=move || secret_set.get()>
                                <button type="button" class=BTN_GHOST on:click=move |_| save_secret(String::new())>{t("action.remove")}</button>
                            </Show>
                        </form>
                    </div>
                </Card>
            }.into_any()
        }}
    }
}
