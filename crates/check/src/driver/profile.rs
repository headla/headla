//! A browser with its profile folder (issue #865): the folder is removed only after the browser is dropped. Dropping the browser
//! kills its process (it is started to be killed on drop), and a running browser still writes to its profile, so a folder removed
//! before it would be left behind or half removed. Rust drops the fields of a struct in the order they are declared, so the folder
//! comes after the browser here; one that is still there after its removal (a dying child process wrote again) is tried again in
//! the background for a few seconds.

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `inner` (the browser) and the profile folder it writes to; see the module docs for the order they go in.
pub struct Profiled<T> {
    inner: T,
    /// Kept for its drop, which removes the folder; only the tests read it.
    _folder: Folder,
}

impl<T> Profiled<T> {
    /// `inner`, whose profile is `folder`.
    pub fn new(inner: T, folder: PathBuf) -> Self {
        Self {
            inner,
            _folder: Folder(folder),
        }
    }

    /// The profile folder.
    #[cfg(test)]
    pub fn folder(&self) -> &Path {
        &self._folder.0
    }
}

impl<T> Deref for Profiled<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}

impl<T> DerefMut for Profiled<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

#[cfg(test)]
impl super::Admin {
    /// The browser's profile folder, which goes after the browser.
    pub fn profile(&self) -> &Path {
        self.browser.folder()
    }
}

/// A profile folder, removed when it is dropped.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        if remove(&self.0) {
            return;
        }
        let folder = self.0.clone();
        std::thread::spawn(move || {
            for _ in 0..50 {
                std::thread::sleep(Duration::from_millis(100));
                if remove(&folder) {
                    return;
                }
            }
        });
    }
}

/// Remove `folder`; whether it is gone.
fn remove(folder: &Path) -> bool {
    let _ = std::fs::remove_dir_all(folder);
    !folder.exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A stand-in for the browser: while it runs it keeps a file in the profile, and when it is dropped it notes whether the
    /// profile was still there for it.
    struct Writer {
        folder: PathBuf,
        saw: Arc<Mutex<Option<bool>>>,
    }

    impl Drop for Writer {
        fn drop(&mut self) {
            if let Ok(mut saw) = self.saw.lock() {
                *saw = Some(self.folder.join("Cookies").exists());
            }
        }
    }

    // The closest test is `a_failed_job_returns_its_error_and_leaves_no_browser_running` (`closing.rs`); it cannot be extended,
    // because it needs the test browser and closes it by hand. Here the browser is dropped, as a time limit drops it: it ends while
    // its profile is still whole, and the profile is gone afterwards.
    #[test]
    fn the_profile_is_removed_only_after_the_browser_has_ended() {
        let folder =
            std::env::temp_dir().join(format!("headla-check-profile-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Cookies"), b"kept while the browser runs").unwrap();
        let saw = Arc::new(Mutex::new(None));
        let browser = Profiled::new(
            Writer {
                folder: folder.clone(),
                saw: saw.clone(),
            },
            folder.clone(),
        );
        assert_eq!(browser.folder(), folder.as_path());
        drop(browser);
        assert_eq!(
            *saw.lock().unwrap(),
            Some(true),
            "the browser ended before its profile was removed"
        );
        assert!(!folder.exists(), "the profile is gone after the browser");
    }
}
