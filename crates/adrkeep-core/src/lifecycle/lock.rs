//! Advisory lock that serializes ADR ID allocation across concurrent adrkeep processes.
//!
//! `accept`, `reject`, sequential `propose`, `supersede` and `sync` compute the next free
//! number from the files on disk, then write. Without a lock, parallel agents or scripts
//! can pick the same number. The lock is a `.adrkeep.lock` file created with `create_new`
//! inside `records_dir` and removed when the guard drops.
//!
//! A process killed while holding the lock cannot remove it. Lifecycle commands hold the
//! lock for milliseconds, so a lock file older than [`STALE_AFTER`] is treated as left
//! behind by a dead process: it is moved aside and the lock is taken again.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::LifecycleError;

/// File name of the advisory lock inside `records_dir`.
pub const LOCK_FILE_NAME: &str = ".adrkeep.lock";

const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(15);
/// Age after which a lock file is taken to be left behind by a process that died.
pub const STALE_AFTER: Duration = Duration::from_secs(60);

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
            let err = match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(err) => err,
            };
            // On Windows, creating a file that another process is still deleting fails with
            // "Access is denied" for a moment; that is a busy lock, not a fault.
            let busy = err.kind() == ErrorKind::AlreadyExists;
            if !busy && !is_delete_pending(&err) {
                return Err(io_error(&path, err));
            }
            if busy && break_stale_lock(&path) && started.elapsed() < wait {
                continue;
            }
            if started.elapsed() >= wait {
                if !busy {
                    // Still denied after the whole wait: a real access problem, so say so.
                    return Err(io_error(&path, err));
                }
                return Err(LifecycleError::InvalidInput {
                    message: format!("another adrkeep command holds '{}'", path.display()),
                    hint: "Wait for it to finish. A lock left by a process that died is cleared after 60 seconds.".to_string(),
                });
            }
            thread::sleep(POLL);
        }
    }
}

fn io_error(path: &Path, source: std::io::Error) -> LifecycleError {
    LifecycleError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn is_delete_pending(err: &std::io::Error) -> bool {
    cfg!(windows) && err.kind() == ErrorKind::PermissionDenied
}

/// Age of the file at `path`, or `None` when it is gone or its time is unreadable.
fn age(path: &Path) -> Option<Duration> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(modified).ok()
}

/// Moves a lock file older than [`STALE_AFTER`] aside and removes it. Returns `true` when
/// the caller should retry at once. The rename is atomic, so of several waiters only one
/// claims the stale file; if what it claimed turns out to be fresh (another waiter already
/// replaced the stale lock), it is put back without overwriting anything.
fn break_stale_lock(path: &Path) -> bool {
    if !age(path).is_some_and(|age| age >= STALE_AFTER) {
        return false;
    }
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let claimed = path.with_file_name(format!(
        "{LOCK_FILE_NAME}.stale-{}-{nanos}",
        std::process::id()
    ));
    if fs::rename(path, &claimed).is_err() {
        return true;
    }
    if age(&claimed).is_some_and(|age| age < STALE_AFTER) {
        let _ = fs::hard_link(&claimed, path);
    }
    let _ = fs::remove_file(&claimed);
    true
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
    fn missing_records_dir_fails_at_once_with_the_io_error() {
        let dir = tempfile::TempDir::new().expect("tmp");
        let started = Instant::now();
        let err = RecordsLock::acquire_within(&dir.path().join("absent"), Duration::from_secs(5))
            .expect_err("no directory");
        assert!(matches!(err, LifecycleError::Io { .. }), "{err:?}");
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!is_delete_pending(&std::io::Error::from(
            ErrorKind::NotFound
        )));
    }

    #[test]
    fn held_lock_times_out_even_when_the_wait_is_zero() {
        let dir = tempfile::TempDir::new().expect("tmp");
        let _held = RecordsLock::acquire(dir.path()).expect("first");
        let err = RecordsLock::acquire_within(dir.path(), Duration::ZERO).expect_err("busy");
        assert!(err.to_string().contains("holds"), "{err}");
    }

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

    #[test]
    fn lock_left_by_a_dead_process_is_recovered() {
        let dir = tempfile::TempDir::new().expect("tmp");
        let path = dir.path().join(LOCK_FILE_NAME);
        let file = fs::File::create(&path).expect("stale lock");
        file.set_modified(SystemTime::now() - STALE_AFTER - Duration::from_secs(1))
            .expect("age it");
        drop(file);
        let held =
            RecordsLock::acquire_within(dir.path(), Duration::from_millis(30)).expect("recovered");
        drop(held);
        let leftovers: Vec<_> = fs::read_dir(dir.path()).expect("ls").collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn fresh_lock_is_not_broken() {
        let dir = tempfile::TempDir::new().expect("tmp");
        fs::File::create(dir.path().join(LOCK_FILE_NAME)).expect("live lock");
        RecordsLock::acquire_within(dir.path(), Duration::from_millis(30)).expect_err("busy");
        assert!(dir.path().join(LOCK_FILE_NAME).exists());
    }
}
