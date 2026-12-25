//! The AniList token lives in the OS keychain. If no keychain is available (e.g. a
//! Linux session without a secret service), it falls back to a user-only file.

use std::path::Path;

const SERVICE: &str = "yomimi";
const USER: &str = "anilist";

fn entry(user: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, user)
}

fn fallback(dir: &Path, user: &str) -> std::path::PathBuf {
    if user == USER {
        dir.join(".anilist-token")
    } else {
        dir.join(format!(".{user}-secret"))
    }
}

pub async fn load(dir: &Path) -> Option<String> {
    load_secret(dir, USER).await
}

pub async fn save(dir: &Path, token: &str) -> anyhow::Result<()> {
    save_secret(dir, USER, token).await
}

pub async fn clear(dir: &Path) {
    clear_secret(dir, USER).await
}

pub async fn load_secret(dir: &Path, user: &'static str) -> Option<String> {
    let from_keyring =
        tokio::task::spawn_blocking(move || entry(user).and_then(|e| e.get_password()))
            .await
            .ok();
    match from_keyring {
        Some(Ok(t)) if !t.is_empty() => Some(t),
        _ => std::fs::read_to_string(fallback(dir, user))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    }
}

pub async fn save_secret(dir: &Path, user: &'static str, secret: &str) -> anyhow::Result<()> {
    let t = secret.to_string();
    let res =
        tokio::task::spawn_blocking(move || entry(user).and_then(|e| e.set_password(&t))).await?;
    match res {
        Ok(()) => {
            let _ = std::fs::remove_file(fallback(dir, user));
            Ok(())
        }
        Err(e) => {
            tracing::warn!("keychain unavailable ({e}); storing {user} secret in a private file");
            write_private(&fallback(dir, user), secret)
        }
    }
}

pub async fn clear_secret(dir: &Path, user: &'static str) {
    let _ =
        tokio::task::spawn_blocking(move || entry(user).and_then(|e| e.delete_credential())).await;
    let _ = std::fs::remove_file(fallback(dir, user));
}

pub(crate) fn write_private(path: &Path, contents: &str) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(contents.as_bytes())?;
    }
    #[cfg(not(unix))]
    std::fs::write(path, contents)?;
    Ok(())
}
