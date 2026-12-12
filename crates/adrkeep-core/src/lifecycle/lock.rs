//! Advisory lock that serializes ADR ID allocation across concurrent adrkeep processes.
//!
//! `accept`, `reject`, sequential `propose`, `supersede` and `sync` compute the next free
//! number from the files on disk, then write. Without a lock, parallel agents or scripts
//! can pick the same number. The lock is a `.adrkeep.lock` file created with `create_new`
//! inside `records_dir` and removed when the guard drops.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::LifecycleError;

/// File name of the advisory lock inside `records_dir`.
pub const LOCK_FILE_NAME: &str = ".adrkeep.lock";

const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(15);

/// Held lock; removes the lock file on drop.
#[derive(Debug)]
pub struct RecordsLock {
    path: PathBuf,
}

impl RecordsLock {
    /// Waits up to 10 s for the lock on `records_dir`, which must already exist.
    pub fn acquire(records_dir: &Path) -> Result<Self, LifecycleError> {
        Self::acquire_within(records_dir, WAIT)
    }

    pub(crate) fn acquire_within(
        records_dir: &Path,
        wait: Duration,
    ) -> Result<Self, LifecycleError> {
        let path = records_dir.join(LOCK_FILE_NAME);
        let started = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                    if started.elapsed() >= wait {
                        return Err(LifecycleError::InvalidInput {
                            message: format!(
                                "another adrkeep command holds '{}'",
                                path.display()
                            ),
                            hint: "Wait for it to finish; if no adrkeep process is running, delete the stale lock file.".to_string(),
                        });
                    }
                    thread::sleep(POLL);
                }
                Err(source) => {
                    return Err(LifecycleError::Io {
                        path: path.display().to_string(),
                        source,
                    })
                }
            }
        }
    }
}

impl Drop for RecordsLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_waits_then_fails_and_release_frees_it() {
        let dir = tempfile::TempDir::new().expect("tmp");
        let held = RecordsLock::acquire(dir.path()).expect("first");
        let err =
            RecordsLock::acquire_within(dir.path(), Duration::from_millis(30)).expect_err("busy");
        assert_eq!(err.exit_code(), 2);
        drop(held);
        assert!(!dir.path().join(LOCK_FILE_NAME).exists());
        RecordsLock::acquire(dir.path()).expect("after release");
    }
}
