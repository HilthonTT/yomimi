use axum::http::{HeaderMap, HeaderValue, header};

use super::{same, session_cookie};

#[test]
fn compares_passwords() {
    assert!(same("hunter22", "hunter22"));
    assert!(!same("hunter22", "hunter23"));
    assert!(!same("hunter2", "hunter22"));
}

#[test]
fn reads_the_session_cookie() {
    let mut h = HeaderMap::new();
    h.append(header::COOKIE, HeaderValue::from_static("theme=dark; yomimi_remote=abc123; other=1"));
    assert_eq!(session_cookie(&h).as_deref(), Some("abc123"));
    assert_eq!(session_cookie(&HeaderMap::new()), None);
}

#[test]
fn dispatcher_covers_every_command() {
    let lib = include_str!("../lib.rs");
    let dispatch = include_str!("dispatch.rs");
    let handler = &lib[lib.find("generate_handler![").unwrap()..];
    let handler = &handler[..handler.find(']').unwrap()];
    let missing: Vec<&str> = handler
        .split("commands::")
        .skip(1)
        .filter_map(|s| s.split("::").nth(1))
        .map(|s| s.trim_end_matches([',', '\n', ' ']).trim())
        .filter(|name| !dispatch.contains(&format!("\"{name}\" =>")))
        .collect();
    assert!(missing.is_empty(), "run scripts/gen-remote-dispatch.py; missing: {missing:?}");
}
