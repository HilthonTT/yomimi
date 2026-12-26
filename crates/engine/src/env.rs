//! Settings from the environment, for containers and servers.

use yomimi_core::Settings;

pub const REMOTE_PASSWORD: &str = "YOMIMI_REMOTE_PASSWORD";

fn var(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// Applies the `YOMIMI_*` variables that are set. The library folders only fill in for ones that
/// weren't chosen yet; the others win over what's saved.
pub fn apply(settings: &mut Settings) {
    apply_from(settings, var);
}

fn apply_from(settings: &mut Settings, var: impl Fn(&str) -> Option<String>) {
    let var = |key: &str| var(key).filter(|v| !v.trim().is_empty());
    if let Some(dir) = var("YOMIMI_DOWNLOAD_DIR") {
        settings.download_dir = Some(dir);
    }
    for (key, dirs) in [
        ("YOMIMI_ANIME_DIR", &mut settings.local.anime_dirs),
        ("YOMIMI_MANGA_DIR", &mut settings.local.manga_dirs),
    ] {
        if dirs.is_empty() {
            dirs.extend(var(key));
        }
    }
    if let Some(port) = var("YOMIMI_REMOTE_PORT") {
        match port.trim().parse() {
            Ok(p) => settings.remote.port = p,
            Err(_) => tracing::warn!("YOMIMI_REMOTE_PORT isn't a port number: {port}"),
        }
    }
    if var(REMOTE_PASSWORD).is_some() {
        settings.remote.enabled = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_what_is_set() {
        let mut s = Settings::default();
        s.local.manga_dirs = vec!["/mine".into()];
        apply_from(&mut s, |_| None);
        assert!(!s.remote.enabled && s.download_dir.is_none());
        apply_from(&mut s, |key| {
            Some(match key {
                "YOMIMI_REMOTE_PORT" => "8080".into(),
                "YOMIMI_REMOTE_PASSWORD" => "hunter22".into(),
                _ => format!("/{key}"),
            })
        });
        assert_eq!(s.local.manga_dirs, ["/mine"]);
        assert_eq!(s.local.anime_dirs, ["/YOMIMI_ANIME_DIR"]);
        assert_eq!(s.download_dir.as_deref(), Some("/YOMIMI_DOWNLOAD_DIR"));
        assert!(s.remote.enabled && s.remote.port == 8080);
        apply_from(&mut s, |_| Some("  ".into()));
        assert_eq!(s.remote.port, 8080, "blank means not set");
    }
}
