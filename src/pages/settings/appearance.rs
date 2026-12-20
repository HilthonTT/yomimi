use super::*;

#[component]
pub(super) fn AppearanceSection() -> impl IntoView {
    let toast = toasts();
    let ctx = expect_context::<AppSettings>().0;
    let appearance = setting(|s| s.appearance.clone());
    let pick = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::choose_background().await {
                Ok(Some(s)) => ctx.set(Some(s)),
                Ok(None) => {}
                Err(e) => toast.error(e),
            }
        });
    };
    let clear = move |_| {
        leptos::task::spawn_local(async move {
            match ipc::clear_background().await {
                Ok(s) => ctx.set(Some(s)),
                Err(e) => toast.error(e),
            }
        });
    };
    view! {
        <Card title=t("settings.accent") hint=t("settings.accent_hint")>
            <div class="flex flex-wrap gap-3">
                {ACCENTS.iter().map(|(id, c9, _, _)| {
                    let id = id.to_string();
                    let selected = { let id = id.clone(); move || appearance.get().accent == id };
                    let title = { let mut c = id.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() };
                    view! {
                        <button
                            title=title
                            class=move || if selected() {
                                "h-9 w-9 rounded-full ring-2 ring-text ring-offset-2 ring-offset-surface"
                            } else {
                                "h-9 w-9 rounded-full ring-1 ring-black/30 transition-transform duration-150 hover:scale-110"
                            }
                            style=format!("background:{c9}")
                            on:click=move |_| { let id = id.clone(); update_settings(move |s| s.appearance.accent = id) }
                        ></button>
                    }
                }).collect_view()}
            </div>
        </Card>
        <Card title=t("settings.background") hint=t("settings.background_hint")>
            <Row label=t("settings.image")>
                <Show when=move || appearance.get().background.is_some()>
                    <button class=BTN_GHOST on:click=clear>{t("action.remove")}</button>
                </Show>
                <button class=BTN on:click=pick>
                    {move || if appearance.get().background.is_some() { t("settings.change_ellipsis") } else { t("settings.choose_ellipsis") }}
                </button>
            </Row>
            <Show when=move || appearance.get().background.is_some()>
                <Row label=t("settings.visibility") hint=t("settings.visibility_hint")>
                    <input
                        type="range" min="5" max="80" step="5" class="w-40 accent-[var(--accent-9)]"
                        prop:value=move || appearance.get().background_opacity.to_string()
                        on:change=move |e| {
                            let v = event_target_value(&e).parse().unwrap_or(25);
                            update_settings(move |s| s.appearance.background_opacity = v)
                        }
                    />
                    <span class="w-10 text-right text-xs tabular-nums text-faint">{move || format!("{}%", appearance.get().background_opacity)}</span>
                </Row>
                <SwitchRow label=t("settings.blur") value=setting(|s| s.appearance.background_blur) set=|s, v| s.appearance.background_blur = v/>
            </Show>
        </Card>
    }
}

// ---- extensions --------------------------------------------------------------------------
