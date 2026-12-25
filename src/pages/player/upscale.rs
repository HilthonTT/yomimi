//! Sharpens and enlarges the video with Anime4K, on the graphics card.

use super::*;

#[wasm_bindgen(module = "/src/js/upscale.js")]
extern "C" {
    #[wasm_bindgen(js_name = upscaleStart, catch)]
    async fn upscale_start(
        video: &web_sys::HtmlVideoElement,
        files: Vec<String>,
        on_lost: &JsValue,
        on_slow: &JsValue,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = upscaleTooSlow)]
    fn upscale_too_slow(error: &JsValue) -> bool;
    #[wasm_bindgen(js_name = upscaleStop)]
    fn upscale_stop(upscaler: &JsValue);
}

/// How large the neural networks are. Larger ones look better and need a faster graphics card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Upscaling {
    #[default]
    Off,
    Light,
    Medium,
    Strong,
}

impl Upscaling {
    pub(super) const ALL: [Self; 4] = [Self::Off, Self::Light, Self::Medium, Self::Strong];

    pub(super) fn next(self) -> Self {
        let i = Self::ALL.iter().position(|u| *u == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => t("player.upscaling_off"),
            Self::Light => t("player.upscaling_light"),
            Self::Medium => t("player.upscaling_medium"),
            Self::Strong => t("player.upscaling_strong"),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Light => "light",
            Self::Medium => "medium",
            Self::Strong => "strong",
        }
    }

    fn parse(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|u| u.id() == id)
            .unwrap_or_default()
    }

    /// The shader files, in the order they run. The second upscaler only runs when twice the size
    /// is still too small for the screen.
    fn files(self) -> Vec<String> {
        let size = match self {
            Self::Off => return vec![],
            Self::Light => "S",
            Self::Medium => "M",
            Self::Strong => "VL",
        };
        vec![
            "Anime4K_Clamp_Highlights".into(),
            format!("Anime4K_Restore_CNN_{size}"),
            format!("Anime4K_Upscale_CNN_x2_{size}"),
            "Anime4K_Upscale_CNN_x2_S".into(),
        ]
    }
}

/// Kept on this device and not in Settings, which other devices share: it depends on the graphics card.
const SAVED: &str = "yomimi.upscaling";

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

pub(super) fn saved_upscaling() -> Upscaling {
    storage()
        .and_then(|s| s.get_item(SAVED).ok().flatten())
        .map(|v| Upscaling::parse(&v))
        .unwrap_or_default()
}

pub(super) fn save_upscaling(u: Upscaling) {
    if let Some(s) = storage() {
        let _ = s.set_item(SAVED, u.id());
    }
}

/// Runs the chosen upscaling on the video. Turns it off with a message when it can't.
pub(super) fn run_upscaling(video: NodeRef<html::Video>, upscaling: RwSignal<Upscaling>) {
    let toast = toasts();
    let failed = t("player.upscaling_failed");
    let too_slow = t("player.upscaling_slow");
    let running = StoredValue::new_local(None::<JsValue>);
    let started = StoredValue::new(0u32);
    let stop = move || {
        if let Some(u) = running.try_update_value(Option::take).flatten() {
            upscale_stop(&u);
        }
    };
    Effect::new(move |_| {
        let choice = upscaling.get();
        let Some(v) = video.get() else { return };
        stop();
        let n = started.get_value() + 1;
        started.set_value(n);
        if choice == Upscaling::Off {
            return;
        }
        let give_up = move |why: &str, slow: bool| {
            leptos::logging::warn!("upscaling stopped: {why}");
            if started.try_get_value() == Some(n) {
                running.set_value(None);
                upscaling.set(Upscaling::Off);
                // Other problems may be gone by the next episode, so they leave the saved choice alone.
                if slow {
                    save_upscaling(Upscaling::Off);
                }
                toast.error(if slow { too_slow } else { failed });
            }
        };
        let on_lost = Closure::once_into_js(move || give_up("the graphics card was reset", false));
        let on_slow =
            Closure::once_into_js(move || give_up("it can't keep up with the video", true));
        leptos::task::spawn_local(async move {
            match upscale_start(&v, choice.files(), &on_lost, &on_slow).await {
                Ok(u) if started.try_get_value() == Some(n) => running.set_value(Some(u)),
                Ok(u) => upscale_stop(&u),
                Err(e) => give_up(&format!("{e:?}"), upscale_too_slow(&e)),
            }
        });
    });
    on_cleanup(stop);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_saving_and_come_round() {
        for u in Upscaling::ALL {
            assert_eq!(Upscaling::parse(u.id()), u);
        }
        assert_eq!(Upscaling::parse("?"), Upscaling::Off);
        assert_eq!(Upscaling::Off.next(), Upscaling::Light);
        assert_eq!(Upscaling::Strong.next(), Upscaling::Off);
    }

    #[test]
    fn every_shader_file_is_shipped() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("public/anime4k");
        for f in Upscaling::ALL.into_iter().flat_map(Upscaling::files) {
            assert!(dir.join(format!("{f}.glsl")).exists(), "{f}");
        }
    }
}
