//! What the desktop app and the command line share: sources, the download queue, checking for new
//! chapters, sending to a Kindle, and where secrets are kept.

pub mod dns;
pub mod download;
pub mod env;
pub mod follow;
pub mod kindle;
pub mod sources;
pub mod spool;
pub mod token;

use std::fs::{File, TryLockError};
use std::path::Path;

/// Takes the lock that says who runs the download queue. `None` when another yomimi has it. It's
/// given back when the file is dropped, or when the program ends in any way.
pub fn lock_queue(data: &Path) -> std::io::Result<Option<File>> {
    let file = lock_file(data)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Waits for the lock in the background, then keeps it until the program ends.
pub fn lock_queue_when_free(data: &Path) {
    match lock_file(data) {
        Ok(file) => {
            std::thread::spawn(move || {
                if file.lock().is_ok() {
                    std::mem::forget(file);
                }
            });
        }
        Err(e) => tracing::warn!("couldn't open the lock file: {e}"),
    }
}

fn lock_file(data: &Path) -> std::io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("queue.lock"))
}
