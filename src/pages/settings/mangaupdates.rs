use std::future::Future;
use std::pin::Pin;

use yomimi_core::MangaUpdatesState;

use super::accounts::sync_line;
use super::*;

#[component]
pub(super) fn MangaUpdatesCard() -> impl IntoView {
    let toast = toasts();
    let state = RwSignal::new(None::<MangaUpdatesState>);
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<&'static str>);
    let confirm_copy = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(s) = ipc::mangaupdates_state().await {
                state.try_set(Some(s));
            }
        });
    };
    load();
    ipc::on_event_scoped("library-changed", move |_| load());
    ipc::on_event_scoped("sync-changed", move |_| load());
    let run =
        move |key: &'static str,
              done: Option<&'static str>,
              fut: Pin<Box<dyn Future<Output = Result<MangaUpdatesState, String>>>>| {
            busy.set(Some(key));
            leptos::task::spawn_local(async move {
                match fut.await {
                    Ok(s) => {
                        state.try_set(Some(s));
                        if let Some(msg) = done {
                            toast.info(t(msg));
                        }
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
    let login = move || {
        let (u, p) = (username.get_untracked(), password.get_untracked());
        if u.trim().is_empty() || p.is_empty() || busy.get_untracked().is_some() {
            return;
        }
        password.set(String::new());
        run(
            "login",
            None,
            Box::pin(async move { ipc::mangaupdates_login(&u, &p).await }),
        );
    };
    let logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = ipc::mangaupdates_logout().await;
            load();
        });
    };
    let link = Callback::new(move |(id, url): (i64, String)| {
        run(
            "link",
            Some("settings.mu_sent"),
            Box::pin(async move { ipc::mangaupdates_link(id, &url).await }),
        )
    });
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
                <Card title="MangaUpdates" hint=t("settings.mu_connected_hint")>
                    <div class="flex items-center gap-4">
                        {s.avatar.clone().map(|p| view! { <img src=p alt="" class="h-12 w-12 rounded-full object-cover" referrerpolicy="no-referrer"/> })}
                        <div class="min-w-0 flex-1">
                            <p class="font-medium">{name}</p>
                            <p class="text-xs text-muted">{match s.pending { 0 => t("settings.all_sent").to_string(), 1 => t("settings.one_pending_send").to_string(), n => tf("settings.n_pending_send", &[&n.to_string()]) }}</p>
                            {sync_line(s.sync.clone())}
                        </div>
                        <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| run("sync", Some("settings.mu_sent"), Box::pin(ipc::mangaupdates_sync_now()))>{spinner_or("sync", "refresh")}{t("settings.sync_now")}</button>
                        <button class=BTN_GHOST on:click=logout>{t("settings.log_out")}</button>
                    </div>
                    <Row label=t("settings.mu_copy") hint=t("settings.mu_copy_hint")>
                        {move || if confirm_copy.get() {
                            view! {
                                <button class=BTN_GHOST on:click=move |_| confirm_copy.set(false)>{t("action.cancel")}</button>
                                <button class=BTN_PRIMARY on:click=move |_| { confirm_copy.set(false); run("copy", Some("settings.mu_copied"), Box::pin(ipc::mangaupdates_copy_library())) }>{t("settings.copy_everything")}</button>
                            }.into_any()
                        } else {
                            view! { <button class=BTN disabled=move || busy.get().is_some() on:click=move |_| confirm_copy.set(true)>{spinner_or("copy", "upload")}{t("settings.copy")}</button> }.into_any()
                        }}
                    </Row>
                    {(!s.missing.is_empty()).then(|| view! {
                        <details class="border-t border-border pt-4">
                            <summary class="cursor-pointer text-sm font-medium">{tf("settings.mu_missing", &[&s.missing.len().to_string()])}</summary>
                            <p class="mt-1 mb-3 text-xs text-muted">{t("settings.mu_missing_hint")}</p>
                            <div class="flex max-h-80 flex-col gap-2 overflow-y-auto">
                                {s.missing.into_iter().map(|(id, title)| view! { <Missing id title busy link/> }).collect_view()}
                            </div>
                        </details>
                    })}
                </Card>
            }.into_any(),
            None => view! {
                <Card title="MangaUpdates" hint=t("settings.mu_hint")>
                    <form class="flex flex-wrap gap-2" on:submit=move |ev| { ev.prevent_default(); login() }>
                        <input class=INPUT style="width: 15rem" autocomplete="username" placeholder=t("settings.mu_username") prop:value=move || username.get() on:input=move |e| username.set(event_target_value(&e))/>
                        <input class=INPUT style="width: 12rem" type="password" autocomplete="current-password" placeholder=t("settings.password") prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                        <button type="submit" class=BTN_PRIMARY disabled=move || busy.get().is_some() || username.get().trim().is_empty() || password.get().is_empty()>
                            {move || (busy.get() == Some("login")).then(|| view! { <Spinner class="h-4 w-4"/> })}
                            {tf("settings.login_with", &["MangaUpdates"])}
                        </button>
                    </form>
                    <p class="text-xs text-faint">{t("settings.mu_password_note")}</p>
                </Card>
            }.into_any(),
        }}
    }
}

/// A manga that wasn't found, with a field for the address of its page.
#[component]
fn Missing(
    id: i64,
    title: String,
    busy: RwSignal<Option<&'static str>>,
    link: Callback<(i64, String)>,
) -> impl IntoView {
    let url = RwSignal::new(String::new());
    let search = format!(
        "https://www.mangaupdates.com/site/search/result?search={}",
        js_sys::encode_uri_component(&title)
    );
    let label = title.clone();
    view! {
        <form
            class="flex items-center gap-2"
            on:submit=move |e| {
                e.prevent_default();
                let u = url.get_untracked();
                if !u.trim().is_empty() && busy.get_untracked().is_none() {
                    link.run((id, u));
                }
            }
        >
            <span class="min-w-0 flex-1 truncate text-sm">{title}</span>
            <button type="button" class=BTN_GHOST on:click=move |_| { let _ = window().open_with_url_and_target(&search, "_blank"); }>{t("settings.mu_search")}</button>
            <input class=INPUT style="width: 18rem" aria-label=label placeholder="https://www.mangaupdates.com/series/…" prop:value=move || url.get() on:input=move |e| url.set(event_target_value(&e))/>
            <button type="submit" class=BTN disabled=move || busy.get().is_some() || url.get().trim().is_empty()>{t("settings.mu_match")}</button>
        </form>
    }
}
