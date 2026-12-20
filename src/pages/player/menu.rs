use super::*;

#[component]
pub(super) fn MenuItem(label: String, active: Signal<bool>, on_click: Callback<()>) -> impl IntoView {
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
