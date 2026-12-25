pub fn fmt_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".into();
    }
    let s = secs as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn fmt_bytes(b: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", units[i])
    }
}

pub fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn pretty_enum(s: &str) -> String {
    let lower = s.replace('_', " ").to_lowercase();
    let mut c = lower.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// AniList media format as people write it ("TV", "ONA", "One shot").
pub fn fmt_format(s: &str) -> String {
    match s {
        "TV" | "OVA" | "ONA" => s.to_string(),
        "TV_SHORT" => "TV short".into(),
        other => pretty_enum(other),
    }
}

pub fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        if tag.starts_with("br") || tag == "/p" {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let decoded = [
        ("&amp;", "&"),
        ("&quot;", "\""),
        ("&#039;", "'"),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&mdash;", "—"),
        ("&ndash;", "–"),
        ("&hellip;", "…"),
    ]
    .iter()
    .fold(out, |s, (from, to)| s.replace(from, to));
    let mut text = String::new();
    let mut blank = 0;
    for line in decoded.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 || text.is_empty() {
                continue;
            }
        } else {
            blank = 0;
        }
        text.push_str(line);
        text.push('\n');
    }
    text.trim().to_string()
}

pub fn track_fullscreen(fullscreen: leptos::prelude::RwSignal<bool>) {
    use leptos::prelude::*;
    use wasm_bindgen::JsCast;
    if crate::ipc::is_tauri() {
        return;
    }
    let doc = document();
    let handler = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
        let on = document().fullscreen_element().is_some();
        if fullscreen.try_get_untracked().is_some_and(|v| v != on) {
            fullscreen.set(on);
        }
    });
    let f: js_sys::Function = handler.as_ref().unchecked_ref::<js_sys::Function>().clone();
    let _ = doc.add_event_listener_with_callback("fullscreenchange", &f);
    let handler = send_wrapper::SendWrapper::new(handler);
    on_cleanup(move || {
        let _ = document().remove_event_listener_with_callback("fullscreenchange", &f);
        drop(handler);
    });
}

/// "5 min ago" for a Unix time.
pub fn ago(ts: i64) -> String {
    let now = (js_sys::Date::now() / 1000.0) as i64;
    let s = now - ts;
    match s {
        ..60 => crate::i18n::t("schedule.just_now").into(),
        60..3600 => crate::i18n::tf("schedule.min_ago", &[&(s / 60).to_string()]),
        3600..86400 => crate::i18n::tf("schedule.h_ago", &[&(s / 3600).to_string()]),
        _ => crate::i18n::tf("schedule.d_ago", &[&(s / 86400).to_string()]),
    }
}

/// Source cover URL for an `<img>`. MangaDex answers the webview's cover
/// requests with a bot challenge, so those go through the local media server.
pub fn cover_src(base: &str, url: &str) -> String {
    if base.is_empty() || !url.starts_with("https://uploads.mangadex.org/") {
        return url.to_string();
    }
    format!("{base}/cover?u={}", js_sys::encode_uri_component(url))
}

/// The title's cover for an `<img>`: the one the person picked, or AniList's. Empty when it has none.
pub fn cover_of(
    media: &yomimi_core::MediaSummary,
) -> impl Fn() -> String + Clone + Send + Sync + use<> {
    use leptos::prelude::*;
    let custom = expect_context::<crate::app::CustomCovers>().0;
    let base = expect_context::<crate::app::MediaBase>().0;
    let (id, cover) = (media.id, media.cover.clone().unwrap_or_default());
    move || {
        custom
            .with(|c| c.get(&id).cloned())
            .and_then(|name| {
                base.with(|b| (!b.is_empty()).then(|| format!("{b}/custom-cover/{name}")))
            })
            .unwrap_or_else(|| cover.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn strips_anilist_markup() {
        assert_eq!(
            plain_text("One.<br><br>Two &amp; <i>three</i>.<br>\n<br>\n(Source: X)"),
            "One.\n\nTwo & three.\n\n(Source: X)"
        );
        assert_eq!(
            plain_text("A &quot;quote&quot; &#039;here&#039;"),
            "A \"quote\" 'here'"
        );
        assert_eq!(plain_text("no tags"), "no tags");
        assert_eq!(plain_text("broken <b"), "broken <b");
    }
}
