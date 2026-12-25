//! Reading a novel aloud: the voice itself is in `js/speech.js`.

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::components::icons::Icon;
use crate::i18n::{t, tf};
use crate::util::fmt_num;

#[wasm_bindgen(module = "/src/js/speech.js")]
extern "C" {
    #[wasm_bindgen(js_name = speechHasVoices)]
    pub fn has_voices() -> bool;
    #[wasm_bindgen(js_name = speechWaitVoices)]
    async fn wait_voices_js() -> JsValue;
    #[wasm_bindgen(js_name = speechVoices)]
    fn voices_js(lang: &str) -> JsValue;
    #[wasm_bindgen(js_name = speechStart)]
    pub fn start(scroller: &web_sys::Element, lang: &str, rate: f64, cb: &Closure<dyn Fn(String)>);
    #[wasm_bindgen(js_name = speechStop)]
    pub fn stop();
    #[wasm_bindgen(js_name = speechPause)]
    pub fn pause();
    #[wasm_bindgen(js_name = speechResume)]
    pub fn resume() -> bool;
    #[wasm_bindgen(js_name = speechSkip)]
    fn skip(forward: bool);
    #[wasm_bindgen(js_name = speechRate)]
    fn set_rate(rate: f64);
    #[wasm_bindgen(js_name = speechVoice)]
    fn set_voice(lang: &str, id: &str);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aloud {
    Off,
    Playing,
    Paused,
}

#[derive(Deserialize)]
struct Voice {
    id: String,
    name: String,
    online: bool,
    chosen: bool,
}

pub async fn wait_voices() -> bool {
    wait_voices_js().await.is_truthy()
}

/// The controls shown at the bottom while a book is read aloud.
#[component]
pub fn AloudBar(
    state: RwSignal<Aloud>,
    lang: String,
    rate: Signal<f64>,
    on_rate: Callback<f64>,
    on_toggle: Callback<()>,
    on_stop: Callback<()>,
    chrome: Signal<String>,
    button: Signal<String>,
) -> impl IntoView {
    let round =
        "grid h-9 w-9 shrink-0 place-items-center rounded-full transition-colors duration-150";
    let select = "h-9 rounded-full border-0 px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-accent";
    let voices: Vec<Voice> = serde_wasm_bindgen::from_value(voices_js(&lang)).unwrap_or_default();
    let playing = move || state.get() == Aloud::Playing;
    let toggle_label = move || {
        if playing() {
            t("novel.aloud_pause")
        } else {
            t("novel.aloud_resume")
        }
    };
    // Options are drawn by the system, which needs solid colours.
    let option = "background:#fff;color:#111;";
    view! {
        <div
            class="absolute bottom-6 left-1/2 z-20 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 items-center gap-2 rounded-full border px-3 py-2 shadow-2xl backdrop-blur animate-fade-in"
            style=chrome
            role="group"
            aria-label=t("novel.aloud")
            data-reading-aloud=move || playing().then_some("true")
        >
            <button class=round style=button title=t("novel.aloud_back") aria-label=t("novel.aloud_back") on:click=move |_| skip(false)><Icon name="left" class="h-4 w-4"/></button>
            <button class=round style=button title=toggle_label aria-label=toggle_label on:click=move |_| on_toggle.run(())>
                {move || if playing() { view! { <Icon name="pause" class="h-4 w-4"/> } } else { view! { <Icon name="play" class="h-4 w-4"/> } }}
            </button>
            <button class=round style=button title=t("novel.aloud_forward") aria-label=t("novel.aloud_forward") on:click=move |_| skip(true)><Icon name="right" class="h-4 w-4"/></button>
            <select
                class=select
                style=button
                aria-label=t("novel.aloud_speed")
                on:change=move |e| {
                    let r = event_target_value(&e).parse().unwrap_or(1.0);
                    on_rate.run(r);
                    set_rate(r);
                }
            >
                {[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0].into_iter().map(|r| view! {
                    <option style=option value=r.to_string() selected=move || rate.get() == r>{format!("{}×", fmt_num(r))}</option>
                }).collect_view()}
            </select>
            {(voices.len() > 1).then(|| view! {
                <select class=format!("{select} w-44 min-w-0") style=button aria-label=t("novel.aloud_voice") on:change=move |e| set_voice(&lang, &event_target_value(&e))>
                    // Nothing is chosen when no voice speaks the book's language.
                    {voices.iter().all(|v| !v.chosen).then(|| view! { <option style=option value="" selected=true>{t("novel.aloud_auto")}</option> })}
                    {voices.into_iter().map(|v| view! {
                        <option style=option value=v.id selected=v.chosen>{if v.online { tf("novel.aloud_online", &[&v.name]) } else { v.name }}</option>
                    }).collect_view()}
                </select>
            })}
            <button class=round style=button title=t("novel.aloud_stop") aria-label=t("novel.aloud_stop") on:click=move |_| on_stop.run(())><Icon name="x" class="h-4 w-4"/></button>
        </div>
    }
}
