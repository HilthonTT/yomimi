use leptos::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn Spinner(#[prop(default = "h-6 w-6")] class: &'static str) -> impl IntoView {
    view! {
        <svg class=format!("{class} animate-spin text-accent-fg") viewBox="0 0 24 24" fill="none">
            <circle cx="12" cy="12" r="9.5" stroke="currentColor" stroke-opacity="0.2" stroke-width="2.5"></circle>
            <path d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"></path>
        </svg>
    }
}

#[component]
pub fn Loading() -> impl IntoView {
    view! { <div class="grid place-items-center py-20"><Spinner/></div> }
}

#[component]
pub fn ErrorBox(
    #[prop(into)] message: String,
    #[prop(optional)] retry: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <div class="mx-auto my-12 max-w-lg rounded-card bg-surface p-6 text-center">
            <p class="text-sm text-muted">{message}</p>
            {retry.map(|r| view! {
                <button class="mt-4 inline-flex items-center gap-2 rounded-pill bg-raised px-4 py-2 text-sm hover:bg-hover" on:click=move |_| r.run(())>
                    <Icon name="refresh" class="h-4 w-4"/>
                    {crate::i18n::t("action.retry")}
                </button>
            })}
        </div>
    }
}

#[component]
pub fn Empty(#[prop(into)] message: String) -> impl IntoView {
    view! { <p class="mx-auto max-w-md py-16 text-center text-sm text-faint">{message}</p> }
}

#[component]
pub fn SkeletonGrid(#[prop(default = 12)] count: usize) -> impl IntoView {
    view! {
        <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-7">
            {(0..count).map(|_| view! {
                <div class="flex flex-col gap-2">
                    <div class="skeleton aspect-[2/3] rounded-card"></div>
                    <div class="skeleton h-3 w-3/4 rounded"></div>
                </div>
            }).collect_view()}
        </div>
    }
}

/// Pill-style segmented control.
#[component]
pub fn Tabs<T>(options: Vec<(T, String)>, value: RwSignal<T>) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    view! {
        <div class="inline-flex gap-1 rounded-pill bg-surface p-1">
            {options
                .into_iter()
                .map(|(v, label)| {
                    let v2 = v.clone();
                    view! {
                        <button
                            class=move || if value.get() == v {
                                "rounded-pill bg-raised px-4 py-1.5 text-sm font-medium text-text"
                            } else {
                                "rounded-pill px-4 py-1.5 text-sm text-muted transition-colors duration-150 hover:text-text"
                            }
                            on:click=move |_| value.set(v2.clone())
                        >{label}</button>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn PageHeader(
    #[prop(into)] title: String,
    #[prop(optional)] width: Option<&'static str>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <header class=format!("flex flex-wrap items-center justify-between gap-4 px-10 pt-9 pb-6 {}", width.unwrap_or(""))>
            <h1 class="text-2xl font-semibold tracking-tight">{title}</h1>
            {children.map(|c| view! { <div class="flex items-center gap-3">{c()}</div> })}
        </header>
    }
}

#[component]
pub fn Toggle(
    value: Signal<bool>,
    on_change: Callback<bool>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    view! {
        <button
            role="switch"
            aria-label=label
            aria-checked=move || value.get().to_string()
            class=move || if value.get() {
                "relative h-6 w-11 shrink-0 rounded-pill bg-accent transition-colors duration-150"
            } else {
                "relative h-6 w-11 shrink-0 rounded-pill bg-active transition-colors duration-150"
            }
            on:click=move |_| on_change.run(!value.get_untracked())
        >
            <span class=move || if value.get() {
                "absolute top-0.5 left-[22px] h-5 w-5 rounded-full bg-white transition-all duration-150 ease-out"
            } else {
                "absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-gray-300 transition-all duration-150 ease-out"
            }></span>
        </button>
    }
}

pub const BTN: &str = "inline-flex shrink-0 items-center whitespace-nowrap justify-center gap-2 rounded-pill bg-raised px-4 py-2 text-sm font-medium text-text transition-colors duration-150 hover:bg-hover disabled:opacity-50";
pub const BTN_PRIMARY: &str = "inline-flex shrink-0 items-center whitespace-nowrap justify-center gap-2 rounded-pill bg-accent px-5 py-2 text-sm font-semibold text-white transition-colors duration-150 hover:bg-accent-hi disabled:opacity-50";
pub const BTN_DANGER: &str = "inline-flex shrink-0 items-center whitespace-nowrap justify-center gap-2 rounded-pill bg-danger/15 px-4 py-2 text-sm font-medium text-danger transition-colors duration-150 hover:bg-danger/25 disabled:opacity-50";
pub const BTN_GHOST: &str = "inline-flex items-center justify-center gap-2 rounded-pill px-3 py-1.5 text-sm text-muted transition-colors duration-150 hover:bg-hover hover:text-text disabled:opacity-50";
pub const INPUT: &str = "h-10 w-full rounded-xl border border-border bg-surface px-3.5 text-sm text-text placeholder:text-faint focus:border-accent focus:outline-none";
pub const SELECT: &str = "h-10 rounded-xl border border-border bg-surface px-3 text-sm text-text focus:border-accent focus:outline-none";
