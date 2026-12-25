use leptos::prelude::*;

fn paths(name: &str) -> &'static str {
    match name {
        "list" => {
            r#"<path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><circle cx="3.5" cy="6" r="1"/><circle cx="3.5" cy="12" r="1"/><circle cx="3.5" cy="18" r="1"/>"#
        }
        "chart" => {
            r#"<path d="M4 20V10"/><path d="M10 20V4"/><path d="M16 20v-7"/><path d="M22 20H2"/>"#
        }
        "history" => {
            r#"<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l3.5 2"/>"#
        }
        "zoom" => {
            r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/><path d="M11 8v6"/><path d="M8 11h6"/>"#
        }
        "scroll" => r#"<path d="M12 3v18"/><path d="m6 15 6 6 6-6"/><path d="M6 3h12"/>"#,
        "home" => {
            r#"<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M10 21v-6h4v6"/>"#
        }
        "tv" => {
            r#"<rect x="2.5" y="6" width="19" height="14" rx="2.5"/><path d="m8 2.5 4 3.5 4-3.5"/>"#
        }
        "book" => {
            r#"<path d="M12 6.5C10 5 7 4.5 3 4.5v14c4 0 7 .5 9 2 2-1.5 5-2 9-2v-14c-4 0-7 .5-9 2z"/><path d="M12 6.5v14"/>"#
        }
        "library" => {
            r#"<rect x="3" y="3.5" width="4.5" height="17" rx="1"/><rect x="9.5" y="3.5" width="4.5" height="17" rx="1"/><path d="m16.2 5.2 4.3-1.1 3 16.3-4.3 1.1z" transform="translate(-2.5 0)"/>"#
        }
        "download" => r#"<path d="M12 3v12"/><path d="m7 10.5 5 5 5-5"/><path d="M4 20.5h16"/>"#,
        "settings" => {
            r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#
        }
        "search" => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#,
        "play" => r#"<path d="M7 4.5v15l12.5-7.5z" fill="currentColor"/>"#,
        "pause" => {
            r#"<rect x="6" y="4.5" width="4" height="15" rx="1" fill="currentColor"/><rect x="14" y="4.5" width="4" height="15" rx="1" fill="currentColor"/>"#
        }
        "volume" => {
            r#"<path d="M4 9.5h4l5-4.5v14l-5-4.5H4z"/><path d="M16.5 8.5a5 5 0 0 1 0 7"/><path d="M19 6a8.5 8.5 0 0 1 0 12"/>"#
        }
        "mute" => {
            r#"<path d="M4 9.5h4l5-4.5v14l-5-4.5H4z"/><path d="m17 9.5 5 5"/><path d="m22 9.5-5 5"/>"#
        }
        "fullscreen" => {
            r#"<path d="M4 9V4h5"/><path d="M20 9V4h-5"/><path d="M4 15v5h5"/><path d="M20 15v5h-5"/>"#
        }
        "minimize" => {
            r#"<path d="M9 4v5H4"/><path d="M15 4v5h5"/><path d="M9 20v-5H4"/><path d="M15 20v-5h5"/>"#
        }
        "captions" => {
            r#"<rect x="2.5" y="5" width="19" height="14" rx="2.5"/><path d="M10 10.5a2 2 0 1 0 0 3"/><path d="M17 10.5a2 2 0 1 0 0 3"/>"#
        }
        "sparkles" => {
            r#"<path d="M10 4.5 11.8 10l5.7 2-5.7 2L10 19.5 8.2 14l-5.7-2 5.7-2z"/><path d="M19 3v4"/><path d="M17 5h4"/><path d="M19 17v4"/><path d="M17 19h4"/>"#
        }
        "cast" => {
            r#"<path d="M3 8.5V7a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-5"/><path d="M3 12a7 7 0 0 1 7 7"/><path d="M3 15.5A3.5 3.5 0 0 1 6.5 19"/><circle cx="3.6" cy="18.6" r=".6" fill="currentColor"/>"#
        }
        "moon" => r#"<path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z"/>"#,
        "keyboard" => {
            r#"<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6.5 10h1"/><path d="M10.5 10h1"/><path d="M14.5 10h1"/><path d="M18 10h-.5"/><path d="M7.5 14h9"/>"#
        }
        "camera" => {
            r#"<path d="M4 8h3l1.5-2.5h7L17 8h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z"/><circle cx="12" cy="13.5" r="3.5"/>"#
        }
        "pip" => {
            r#"<rect x="2.5" y="4.5" width="19" height="15" rx="2.5"/><rect x="12" y="11.5" width="7" height="5.5" rx="1" fill="currentColor"/>"#
        }
        "audio" => {
            r#"<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>"#
        }
        "next" => r#"<path d="M5 4.5v15l11-7.5z" fill="currentColor"/><path d="M19 5v14"/>"#,
        "skip" => r#"<path d="m5 5 7 7-7 7"/><path d="m13 5 7 7-7 7"/>"#,
        "back" => r#"<path d="M19 12H5"/><path d="m11 18-6-6 6-6"/>"#,
        "left" => r#"<path d="m15 18-6-6 6-6"/>"#,
        "right" => r#"<path d="m9 18 6-6-6-6"/>"#,
        "down" => r#"<path d="m6 9 6 6 6-6"/>"#,
        "check" => r#"<path d="m4.5 12.5 5 5 10-11"/>"#,
        "x" => r#"<path d="M6 6l12 12"/><path d="M18 6 6 18"/>"#,
        "chevron-right" => r#"<path d="m9 5.5 6.5 6.5L9 18.5"/>"#,
        "plus" => r#"<path d="M12 5v14"/><path d="M5 12h14"/>"#,
        "minus" => r#"<path d="M5 12h14"/>"#,
        "trash" => r#"<path d="M4 7h16"/><path d="M9 7V4.5h6V7"/><path d="M6 7l1 13h10l1-13"/>"#,
        "calendar" => {
            r#"<rect x="3.5" y="5" width="17" height="15.5" rx="2"/><path d="M3.5 10h17"/><path d="M8 3v4"/><path d="M16 3v4"/>"#
        }
        "folder" => {
            r#"<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h8.5A1.5 1.5 0 0 1 21 9v9.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/>"#
        }
        "refresh" => {
            r#"<path d="M20 11a8 8 0 0 0-14.5-4.5L3 9"/><path d="M3 4v5h5"/><path d="M4 13a8 8 0 0 0 14.5 4.5L21 15"/><path d="M21 20v-5h-5"/>"#
        }
        "star" => {
            r#"<path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1.1 6.2L12 17.3 6.4 20.2l1.1-6.2L3 9.6l6.2-.9z" fill="currentColor"/>"#
        }
        "file" => {
            r#"<path d="M14 3H6.5A1.5 1.5 0 0 0 5 4.5v15A1.5 1.5 0 0 0 6.5 21h11a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3v5h5"/>"#
        }
        "link" => {
            r#"<path d="M10 13.5a4.5 4.5 0 0 0 6.4.4l3-3a4.5 4.5 0 0 0-6.4-6.4l-1.2 1.2"/><path d="M14 10.5a4.5 4.5 0 0 0-6.4-.4l-3 3a4.5 4.5 0 0 0 6.4 6.4l1.2-1.2"/>"#
        }
        "layers" => r#"<path d="m12 3 9 5-9 5-9-5z"/><path d="m3 13 9 5 9-5"/>"#,
        "upload" => r#"<path d="M12 21V9"/><path d="m7 13.5 5-5 5 5"/><path d="M4 3.5h16"/>"#,
        "user" => r#"<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>"#,
        "puzzle" => {
            r#"<path d="M9 3.5h6v3a2 2 0 1 0 4 0h0V9.5h-3a2 2 0 1 0 0 4h3v7H9v-3a2 2 0 1 0-4 0v3H3.5V13.5h3a2 2 0 1 0 0-4h-3V3.5z"/>"#
        }
        "lock" => {
            r#"<rect x="5" y="10.5" width="14" height="10" rx="1.5"/><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3"/>"#
        }
        "eye_off" => {
            r#"<path d="m3 3 18 18"/><path d="M10 5.7A9.6 9.6 0 0 1 12 5.5c5 0 8.5 4 9.5 6.5a12 12 0 0 1-2.6 3.7"/><path d="M6.5 7.3A12.5 12.5 0 0 0 2.5 12c1 2.5 4.5 6.5 9.5 6.5a9.6 9.6 0 0 0 4.7-1.2"/><path d="M9.9 9.9a3 3 0 0 0 4.2 4.2"/>"#
        }
        "wifi_off" => {
            r#"<path d="m3 3 18 18"/><path d="M8.5 16.5a5 5 0 0 1 7 0"/><path d="M5 12.5a10 10 0 0 1 5-2.7"/><path d="M14.5 9.8a10 10 0 0 1 4.5 2.7"/><path d="M2 8.8a15 15 0 0 1 4.4-2.7"/><path d="M10.5 5.1A15 15 0 0 1 22 8.8"/><circle cx="12" cy="20" r=".8" fill="currentColor"/>"#
        }
        _ => "",
    }
}

#[component]
pub fn Icon(name: &'static str, #[prop(default = "h-5 w-5")] class: &'static str) -> impl IntoView {
    view! {
        <svg
            class=class
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            inner_html=paths(name)
        ></svg>
    }
}
