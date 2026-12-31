use super::*;

pub(super) fn shortcut_label(action: &str) -> &'static str {
    match action {
        "play_pause" => "shortcut.play_pause",
        "back" => "shortcut.back",
        "forward" => "shortcut.forward",
        "volume_up" => "shortcut.volume_up",
        "volume_down" => "shortcut.volume_down",
        "mute" => "shortcut.mute",
        "fullscreen" => "shortcut.fullscreen",
        "subtitles" => "shortcut.subtitles",
        "next_episode" => "shortcut.next_episode",
        "slower" => "shortcut.slower",
        "faster" => "shortcut.faster",
        "sub_earlier" => "shortcut.sub_earlier",
        "sub_later" => "shortcut.sub_later",
        "screenshot" => "shortcut.screenshot",
        "pip" => "shortcut.pip",
        "sleep_timer" => "shortcut.sleep_timer",
        "upscaling" => "shortcut.upscaling",
        "prev_frame" => "shortcut.prev_frame",
        "next_frame" => "shortcut.next_frame",
        "repeat" => "shortcut.repeat",
        "left" => "shortcut.left",
        "right" => "shortcut.right",
        "next_page" => "shortcut.next_page",
        "prev_page" => "shortcut.prev_page",
        "scroll_down" => "shortcut.scroll_down",
        "scroll_up" => "shortcut.scroll_up",
        "first_page" => "shortcut.first_page",
        "last_page" => "shortcut.last_page",
        "zoom_in" => "shortcut.zoom_in",
        "zoom_out" => "shortcut.zoom_out",
        "reset_zoom" => "shortcut.reset_zoom",
        "autoscroll" => "shortcut.autoscroll",
        "chapters" => "shortcut.chapters",
        "prev_chapter" => "shortcut.prev_chapter",
        "next_chapter" => "shortcut.next_chapter",
        "toggle_bar" => "shortcut.toggle_bar",
        "shift_pairs" => "shortcut.shift_pairs",
        "reading_mode" => "shortcut.reading_mode",
        _ => "shortcut.unknown",
    }
}

#[component]
pub(super) fn ShortcutsSection() -> impl IntoView {
    view! {
        <ShortcutCard group=ShortcutGroup::Player title=t("settings.shortcuts_player")/>
        <ShortcutCard group=ShortcutGroup::Reader title=t("settings.shortcuts_reader")/>
        <p class="px-1 text-xs leading-relaxed text-faint">{t("settings.shortcuts_fixed")}</p>
    }
}

#[component]
pub(super) fn ShortcutCard(group: ShortcutGroup, title: &'static str) -> impl IntoView {
    let toast = toasts();
    let capturing = RwSignal::new(None::<&'static str>);
    let changed = setting(move |s| match group {
        ShortcutGroup::Player => !s.shortcuts.player.is_empty(),
        ShortcutGroup::Reader => !s.shortcuts.reader.is_empty(),
    });
    let rows = group.actions().iter().map(|(id, _)| {
        let id: &'static str = id;
        let keys = setting(move |s| s.shortcuts.keys(group, id));
        let label = t(shortcut_label(id));
        let capture = move |e: web_sys::KeyboardEvent| {
            if capturing.get_untracked() != Some(id) {
                return;
            }
            let key = e.key();
            e.prevent_default();
            e.stop_propagation();
            if key == "Escape" {
                capturing.set(None);
                return;
            }
            // Shortcuts are single keys: wait for one that isn't a modifier.
            if !bindable(&key) || e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            capturing.set(None);
            update_settings(move |s| {
                if let Some(prev) = s.shortcuts.bind(group, id, &key) {
                    toast.info(tf("settings.shortcut_moved", &[&key_label(&normalize_key(&key)), t(shortcut_label(prev))]));
                }
            });
        };
        view! {
            <Row label=label>
                <div class="flex flex-wrap items-center justify-end gap-1.5">
                    {move || keys.get().into_iter().map(|k| {
                        let shown = key_label(&k);
                        let remove = tf("settings.shortcut_remove", &[&shown]);
                        view! {
                            <span class="inline-flex items-center gap-1 rounded-md bg-raised py-0.5 pr-0.5 pl-2 font-mono text-xs ring-1 ring-border">
                                {shown.clone()}
                                <button class="grid h-5 w-5 place-items-center rounded text-faint hover:bg-hover hover:text-text" title=remove.clone() aria-label=remove
                                    on:click=move |_| { let k = k.clone(); update_settings(move |s| s.shortcuts.unbind(group, id, &k)) }>
                                    <Icon name="x" class="h-3 w-3"/>
                                </button>
                            </span>
                        }
                    }).collect_view()}
                    <button
                        class=move || if capturing.get() == Some(id) { "rounded-md bg-accent-bg px-2 py-1 text-xs text-accent-fg ring-1 ring-accent" } else { "rounded-md px-2 py-1 text-xs text-muted hover:bg-hover hover:text-text" }
                        aria-label=tf("settings.shortcut_add_for", &[label])
                        on:click=move |_| capturing.set(Some(id))
                        on:keydown=capture
                        on:blur=move |_| if capturing.get_untracked() == Some(id) { capturing.set(None) }
                    >
                        {move || if capturing.get() == Some(id) { t("settings.shortcut_press") } else { t("settings.shortcut_add") }}
                    </button>
                </div>
            </Row>
        }
    }).collect_view();
    view! {
        <Card title=title hint=t("settings.shortcuts_hint")>
            {rows}
            <div class="flex justify-end">
                <button class=BTN_GHOST disabled=move || !changed.get() on:click=move |_| update_settings(move |s| s.shortcuts.reset(group))>
                    <Icon name="refresh" class="h-4 w-4"/>{t("settings.shortcuts_reset")}
                </button>
            </div>
        </Card>
    }
}

// ---- about -------------------------------------------------------------------------------
