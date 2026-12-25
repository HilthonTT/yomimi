//! The app lock: a password asked for before the window shows anything. It keeps people using this
//! computer out of the app; it doesn't encrypt the files.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Context;
use tauri::{AppHandle, Emitter, Manager};
use yomimi_core::LockStatus;

use crate::AppState;
use crate::remote::{hash_password, verify_password};

/// The password's hash. A plain file rather than a keychain entry, so that a forgotten password
/// can be cleared by deleting it.
const FILE: &str = "app-lock";
const MIN_LENGTH: usize = 4;

pub struct Lock {
    file: PathBuf,
    locked: AtomicBool,
    /// Held while a password is checked, so guesses can't run side by side.
    checking: tokio::sync::Mutex<()>,
}

impl Lock {
    /// Starts locked when a password is set.
    pub fn new(data: &Path) -> Self {
        let lock = Self {
            file: data.join(FILE),
            locked: AtomicBool::new(false),
            checking: Default::default(),
        };
        lock.lock();
        lock
    }

    /// A file that can't be looked at counts as a password.
    fn enabled(&self) -> bool {
        self.file.try_exists().unwrap_or(true)
    }

    pub fn status(&self) -> LockStatus {
        let enabled = self.enabled();
        LockStatus {
            enabled,
            locked: enabled && self.locked.load(Ordering::SeqCst),
        }
    }

    /// Returns whether it's locked now, which takes a password.
    pub fn lock(&self) -> bool {
        let enabled = self.enabled();
        self.locked.store(enabled, Ordering::SeqCst);
        enabled
    }

    async fn check(&self, password: &str) -> anyhow::Result<()> {
        if !self.enabled() {
            return Ok(());
        }
        let stored = tokio::fs::read_to_string(&self.file)
            .await
            .context("Couldn't read the lock password")?;
        if !verify_password(stored, password.to_string()).await.0 {
            // Slows down guessing.
            tokio::time::sleep(Duration::from_secs(1)).await;
            anyhow::bail!("Wrong password.");
        }
        Ok(())
    }

    pub async fn unlock(&self, password: &str) -> anyhow::Result<()> {
        let _guard = self.checking.lock().await;
        self.check(password).await?;
        self.locked.store(false, Ordering::SeqCst);
        Ok(())
    }

    /// Sets, changes or (with None) removes the password. `current` is ignored when none is set.
    pub async fn set_password(&self, current: &str, new: Option<&str>) -> anyhow::Result<()> {
        let _guard = self.checking.lock().await;
        self.check(current).await?;
        let Some(new) = new else {
            return match tokio::fs::remove_file(&self.file).await {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(e).context("Couldn't remove the lock password")
                }
                _ => Ok(()),
            };
        };
        if new.chars().count() < MIN_LENGTH {
            anyhow::bail!("Use at least {MIN_LENGTH} characters.");
        }
        let hash = hash_password(new.to_string()).await?;
        // A half-written file would lock the owner out.
        let partial = self.file.with_extension("part");
        tokio::fs::write(&partial, hash)
            .await
            .context("Couldn't save the lock password")?;
        tokio::fs::rename(&partial, &self.file)
            .await
            .context("Couldn't save the lock password")
    }
}

/// Locks the app and tells the window, which reloads into the lock screen.
pub fn lock(app: &AppHandle) {
    if app.try_state::<AppState>().is_some_and(|s| s.lock.lock()) {
        let _ = app.emit("app-locked", ());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn asks_for_the_password() {
        let dir = std::env::temp_dir().join(format!("yomimi-lock-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let lock = Lock::new(&dir);
        assert_eq!(lock.status(), LockStatus::default());
        assert!(!lock.lock(), "nothing to lock without a password");

        assert!(
            lock.set_password("", Some("123")).await.is_err(),
            "too short"
        );
        lock.set_password("", Some("1234")).await.unwrap();
        assert!(
            !std::fs::read_to_string(dir.join(FILE))
                .unwrap()
                .contains("1234")
        );
        assert_eq!(
            lock.status(),
            LockStatus {
                enabled: true,
                locked: false
            }
        );

        let lock = Lock::new(&dir);
        assert!(lock.status().locked, "locked after a restart");
        assert!(lock.unlock("4321").await.is_err());
        assert!(
            lock.set_password("4321", None).await.is_err(),
            "removing it takes the password"
        );
        assert!(lock.status().locked);
        lock.unlock("1234").await.unwrap();
        assert!(!lock.status().locked);

        lock.set_password("1234", Some("open sesame"))
            .await
            .unwrap();
        assert!(lock.lock());
        assert!(lock.unlock("1234").await.is_err());
        lock.unlock("open sesame").await.unwrap();
        lock.set_password("open sesame", None).await.unwrap();
        assert_eq!(lock.status(), LockStatus::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn deleting_the_file_clears_a_forgotten_password() {
        let dir = std::env::temp_dir().join(format!("yomimi-lock-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Lock::new(&dir)
            .set_password("", Some("forgotten"))
            .await
            .unwrap();
        let lock = Lock::new(&dir);
        assert!(lock.status().locked);
        std::fs::remove_file(dir.join(FILE)).unwrap();
        assert!(!lock.status().locked);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
