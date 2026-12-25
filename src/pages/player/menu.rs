use super::*;

#[component]
pub(super) fn MenuItem(
    label: String,
    active: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            class=move || if active.get() { "flex w-full items-center justify-between gap-3 rounded-lg bg-white/10 px-3 py-2 text-left text-sm text-white" } else { "flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-sm text-white/80 hover:bg-white/5" }
            on:click=move |_| on_click.run(())
        >
            <span class="truncate">{label}</span>
            <Show when=move || active.get()><Icon name="check" class="h-4 w-4 shrink-0"/></Show>
        </button>
    }
}

/// Moves subtitles earlier or later in steps of 0.1 seconds.
#[component]
pub(super) fn DelayRow(
    delay: RwSignal<f64>,
    set: Callback<f64>,
    #[prop(into)] earlier: Signal<String>,
    #[prop(into)] later: Signal<String>,
) -> impl IntoView {
    view! {
        <div class="flex items-center gap-1 px-3 py-1.5 text-sm text-white/80">
            <span class="flex-1 truncate">{t("player.sub_timing")}</span>
            <button class="grid h-7 w-7 place-items-center rounded-full hover:bg-white/10" title=earlier aria-label=t("player.earlier") on:click=move |_| set.run(delay.get_untracked() - 0.1)>
                <Icon name="minus" class="h-3.5 w-3.5"/>
            </button>
            <button class="w-14 rounded-md py-0.5 text-center tabular-nums hover:bg-white/10" title=t("player.reset") on:click=move |_| set.run(0.0)>{move || fmt_delay(delay.get())}</button>
            <button class="grid h-7 w-7 place-items-center rounded-full hover:bg-white/10" title=later aria-label=t("player.later") on:click=move |_| set.run(delay.get_untracked() + 0.1)>
                <Icon name="plus" class="h-3.5 w-3.5"/>
            </button>
        </div>
    }
}
