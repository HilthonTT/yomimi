use std::time::Duration;

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Info,
    Error,
}

#[derive(Clone, Copy)]
pub struct Toasts(RwSignal<Vec<(u64, String, Kind)>>, StoredValue<u64>);

impl Toasts {
    pub fn provide() -> Self {
        let t = Self(RwSignal::new(vec![]), StoredValue::new(0));
        provide_context(t);
        t
    }

    pub fn push(&self, msg: impl Into<String>, kind: Kind) {
        let id = self.1.get_value() + 1;
        self.1.set_value(id);
        let list = self.0;
        list.update(|v| {
            v.push((id, msg.into(), kind));
            if v.len() > 4 {
                v.remove(0);
            }
        });
        let ms = if kind == Kind::Error { 6000 } else { 3500 };
        set_timeout(
            move || list.update(|v| v.retain(|t| t.0 != id)),
            Duration::from_millis(ms),
        );
    }

    pub fn info(&self, msg: impl Into<String>) {
        self.push(msg, Kind::Info)
    }

    pub fn error(&self, msg: impl Into<String>) {
        self.push(msg, Kind::Error)
    }
}

pub fn toasts() -> Toasts {
    expect_context::<Toasts>()
}

#[component]
pub fn ToastHost() -> impl IntoView {
    let t = toasts();
    view! {
        <div class="pointer-events-none fixed right-5 bottom-5 z-[100] flex w-96 max-w-[calc(100vw-2.5rem)] flex-col gap-2" role="status" aria-live="polite">
            <For each=move || t.0.get() key=|x| x.0 let:item>
                <div class=move || {
                    let base = "animate-fade-in pointer-events-auto rounded-xl px-4 py-3 text-sm shadow-2xl backdrop-blur-md";
                    if item.2 == Kind::Error {
                        format!("{base} bg-[#2a1517]/95 text-[#ffd1d3] ring-1 ring-danger/60")
                    } else {
                        format!("{base} bg-raised/95 text-text ring-1 ring-white/5")
                    }
                } title=crate::i18n::t("toasts.dismiss") on:click=move |_| t.0.update(|list| list.retain(|x| x.0 != item.0))>{item.1.clone()}</div>
            </For>
        </div>
    }
}
