use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, header};

use super::{Failures, bind, hash_password, same, session_cookie, verify_password};

#[tokio::test]
async fn waits_for_the_old_server_to_free_its_port() {
    let old = bind("127.0.0.1:0".parse().unwrap(), Duration::ZERO)
        .await
        .unwrap();
    let addr = old.local_addr().unwrap();
    assert_eq!(
        bind(addr, Duration::ZERO).await.unwrap_err().kind(),
        std::io::ErrorKind::AddrInUse
    );
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        drop(old);
    });
    assert_eq!(
        bind(addr, Duration::from_secs(5))
            .await
            .unwrap()
            .local_addr()
            .unwrap(),
        addr
    );
}

#[test]
fn compares_passwords() {
    assert!(same("hunter22", "hunter22"));
    assert!(!same("hunter22", "hunter23"));
    assert!(!same("hunter2", "hunter22"));
    assert!(!same("", "x"));
}

#[tokio::test]
async fn hashes_passwords_and_accepts_old_plain_ones() {
    let stored = hash_password("hunter22".into()).await.unwrap();
    assert!(stored.starts_with("$argon2"));
    assert!(!stored.contains("hunter22"));
    assert_eq!(
        verify_password(stored.clone(), "hunter22".into()).await,
        (true, false)
    );
    assert_eq!(
        verify_password(stored, "hunter23".into()).await,
        (false, false)
    );
    // Made by argon2 0.5, in yomimi 0.8.
    let earlier = "$argon2id$v=19$m=19456,t=2,p=1$At+CVzfixcTaSmCdpKZ7vw$sdhE6/y+YdvC9kIf1IzJdJcWjjbGS0/ANLhCigMKZMY";
    assert_eq!(
        verify_password(earlier.into(), "hunter22".into()).await,
        (true, false)
    );
    // Saved by an older version: still works, and asks to be upgraded.
    assert_eq!(
        verify_password("hunter22".into(), "hunter22".into()).await,
        (true, true)
    );
    assert!(!verify_password(String::new(), String::new()).await.0);
}

#[test]
fn lockout_is_per_address() {
    let (a, b) = (
        "192.168.1.10".parse().unwrap(),
        "192.168.1.20".parse().unwrap(),
    );
    let mut f = Failures::default();
    for _ in 0..5 {
        assert!(!f.locked(a));
        f.failed(a);
    }
    assert!(f.locked(a));
    assert!(!f.locked(b), "another device can still sign in");
    f.succeeded(a);
    assert!(!f.locked(a));
}

#[test]
fn reads_the_session_cookie() {
    let mut h = HeaderMap::new();
    h.append(
        header::COOKIE,
        HeaderValue::from_static("theme=dark; yomimi_remote=abc123; other=1"),
    );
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
    assert!(
        missing.is_empty(),
        "run scripts/gen-remote-dispatch.py; missing: {missing:?}"
    );
}

#[test]
fn sensitive_commands_stay_on_the_computer() {
    let dispatch = include_str!("dispatch.rs");
    for name in [
        "install_update",
        "install_extension_url",
        "uninstall_extension",
        "debrid_set_key",
        "jimaku_set_key",
        "anilist_set_token",
        "kitsu_login",
        "kindle_set_password",
        "kindle_test",
        "mangaupdates_login",
        "shikimori_set_secret",
        "shikimori_login",
        "set_post_download_command",
        "remote_set_password",
        "remote_sign_out_all",
        "open_logs_folder",
        "backup_now",
        "open_backups_folder",
        "lock_status",
        "lock_now",
        "unlock",
        "set_lock_password",
        "choose_cover",
        "clear_cover",
        "cast_devices",
        "cast_start",
        "cast_action",
        "cast_stop",
        "cast_now",
    ] {
        assert!(
            dispatch.contains(&format!("\"{name}\" => Err(HOST_ONLY.into())")),
            "{name} can be called remotely"
        );
    }
    assert!(dispatch.contains("\"set_progress\" => {"));
}
