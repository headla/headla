//! Where the test browser is when `HEADLA_CHROMIUM` is not set (issue #378): the newest Playwright build in the cache of the person
//! who runs the check (the home folder is read at run time), else a `chromium` on the `PATH`. No folder of one person is written into
//! the code. The personal Google Chrome app is refused whatever way it was found.

use crate::program::accepted;
use std::fs;
use std::path::{Path, PathBuf};

/// The Playwright caches, relative to the home folder: macOS, then Linux.
const CACHES: [&str; 2] = ["Library/Caches/ms-playwright", ".cache/ms-playwright"];
/// The browser inside one `chromium-<build>` folder of a cache, for each system.
const EXECUTABLES: [&str; 2] = [
    "chrome-mac/Chromium.app/Contents/MacOS/Chromium",
    "chrome-linux/chrome",
];
/// The names looked up on the `PATH`, in order.
const PATH_NAMES: [&str; 2] = ["chromium", "chromium-browser"];

/// The test browser named by `HEADLA_CHROMIUM` (`env`), else the one [`find`] finds. An error when there is none or when the
/// browser is the personal Google Chrome app.
pub fn chromium_path(env: impl Fn(&str) -> Option<String>) -> Result<PathBuf, String> {
    let path = match env("HEADLA_CHROMIUM") {
        Some(set) => PathBuf::from(set),
        None => find(
            env("HOME").as_deref().map(Path::new),
            env("PATH").as_deref(),
        )
        .ok_or("no Chromium found: set HEADLA_CHROMIUM to a test Chromium")?,
    };
    accepted(
        "Chromium",
        path,
        |p| fs::canonicalize(p),
        refuse_personal_chrome,
    )
}

/// The parts of a path that mark the personal Google Chrome: the macOS app, the Linux install folder and its launcher, in lowercase.
const PERSONAL_CHROME: [&str; 4] = [
    "google chrome.app",
    "google/chrome",
    "google\\chrome",
    "google-chrome",
];

/// An error when `path` is the personal Google Chrome. Called on the path as written and again once links are resolved, so a
/// `chromium` that is a link to the personal Chrome is refused too.
fn refuse_personal_chrome(path: &Path) -> Result<(), String> {
    let lower = path.to_string_lossy().to_lowercase();
    if PERSONAL_CHROME.iter().any(|part| lower.contains(part)) {
        return Err("refusing to drive the personal Google Chrome; point HEADLA_CHROMIUM at a test Chromium".into());
    }
    Ok(())
}

/// The newest Playwright build under the caches of `home`, else the first `chromium` of the `path` folders that exists.
pub fn find(home: Option<&Path>, path: Option<&str>) -> Option<PathBuf> {
    home.and_then(newest_cached)
        .or_else(|| path.and_then(on_path))
}

/// The browser of the newest `chromium-<build>` folder of a cache (the build number is compared as a number).
fn newest_cached(home: &Path) -> Option<PathBuf> {
    CACHES.iter().find_map(|cache| {
        let mut builds: Vec<(u32, PathBuf)> = fs::read_dir(home.join(cache))
            .ok()?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let build = name.strip_prefix("chromium-")?.parse().ok()?;
                Some((build, entry.path()))
            })
            .collect();
        builds.sort();
        builds
            .iter()
            .rev()
            .flat_map(|(_, dir)| EXECUTABLES.iter().map(move |exe| dir.join(exe)))
            .find(|exe| exe.is_file())
    })
}

/// The first `PATH_NAMES` entry found in the folders of `path`.
fn on_path(path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .flat_map(|dir| PATH_NAMES.iter().map(move |name| dir.join(name)))
        .find(|exe| exe.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the temp folder, made from `name` and the process id, removed again when the test drops it.
    struct Scratch(PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("headla-find-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }

    // Issue #444. The closest test is `the_newest_playwright_build_of_the_home_cache_is_found`; it cannot hold this one, because
    // there the folder must live until its last assertion, and here the point is what is left after the folder is dropped.
    #[test]
    fn a_scratch_folder_is_removed_when_the_test_drops_it() {
        let dir = scratch("dropped");
        touch(&dir.join("a/b"));
        let path = dir.to_path_buf();
        assert!(path.is_dir());
        drop(dir);
        assert!(!path.exists(), "{} was left behind", path.display());
    }

    /// A link at `<dir>/bin/chromium` that leads to an empty file at `<dir>/<target>`, the way a `chromium` on the `PATH` may lead
    /// to the personal Chrome.
    #[cfg(unix)]
    fn linked(dir: &Path, target: &str) -> PathBuf {
        let real = dir.join(target);
        touch(&real);
        let link = dir.join("bin/chromium");
        fs::create_dir_all(dir.join("bin")).expect("a folder");
        std::os::unix::fs::symlink(&real, &link).expect("a link");
        link
    }

    // Issue #444. The closest test is `the_variable_names_the_browser_and_the_personal_chrome_app_is_refused`; it checks the path as
    // written, while this one needs real files and links in a scratch folder for each form of the personal Chrome.
    #[cfg(unix)]
    #[test]
    fn a_link_to_the_personal_chrome_is_refused_after_it_is_resolved() {
        for target in [
            "Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "opt/google/chrome/chrome",
            "usr/bin/google-chrome-stable",
        ] {
            let dir = scratch("link");
            let link = linked(&dir, target);
            let to = link.display().to_string();
            let err =
                chromium_path(move |name: &str| (name == "HEADLA_CHROMIUM").then(|| to.clone()))
                    .expect_err(target);
            assert!(err.contains("refusing"), "{target}: {err}");
            let path = format!("{}", dir.join("bin").display());
            assert_eq!(find(None, Some(&path)), Some(link.clone()), "{target}");
        }
        let dir = scratch("test-browser");
        let link = linked(&dir, "ms-playwright/chromium-1140/chrome-linux/chrome");
        let to = link.display().to_string();
        let found =
            chromium_path(move |name: &str| (name == "HEADLA_CHROMIUM").then(|| to.clone()));
        assert_eq!(found, Ok(link), "a link to a test Chromium is kept");
    }

    /// `chromium_path` with `HEADLA_CHROMIUM` set to `path`.
    fn named(path: &Path) -> Result<PathBuf, String> {
        let to = path.display().to_string();
        chromium_path(move |name: &str| (name == "HEADLA_CHROMIUM").then(|| to.clone()))
    }

    // Issue #444. The closest test is `a_link_to_the_personal_chrome_is_refused_after_it_is_resolved`; it checks links that resolve,
    // while this one needs a link whose target is gone, and the error must name the link, not a missing browser.
    #[cfg(unix)]
    #[test]
    fn a_broken_link_is_reported_as_a_broken_link() {
        let dir = scratch("broken");
        let link = linked(&dir, "gone/chrome");
        fs::remove_file(dir.join("gone/chrome")).expect("the target removed");
        let err = named(&link).expect_err("a broken link");
        assert!(err.contains("broken link"), "{err}");
        assert!(named(&dir.join("none"))
            .expect_err("missing")
            .contains("not found"));
    }

    // Issue #444. The closest test is `a_broken_link_is_reported_as_a_broken_link`; it cannot hold this one, because here the folder
    // must be closed to its owner, and that is undone before the scratch folder is dropped.
    #[cfg(unix)]
    #[test]
    fn a_browser_in_a_closed_folder_is_reported_as_a_permission_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("closed");
        let exe = dir.join("shut/chrome");
        touch(&exe);
        let shut = dir.join("shut");
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).expect("closed");
        let result = named(&exe);
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).expect("opened");
        let err = result.expect_err("a closed folder");
        assert!(err.contains("permission"), "{err}");
    }

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, "").expect("a file");
    }

    #[test]
    fn the_newest_playwright_build_of_the_home_cache_is_found() {
        let home = scratch("cache");
        let old = home.join(".cache/ms-playwright/chromium-900/chrome-linux/chrome");
        let new = home.join(".cache/ms-playwright/chromium-1140/chrome-linux/chrome");
        touch(&old);
        touch(&new);
        assert_eq!(
            find(Some(&*home), None),
            Some(new),
            "1140 is newer than 900"
        );
    }

    #[test]
    fn a_mac_cache_is_found_under_the_home_folder_of_the_run() {
        let home = scratch("mac");
        let exe = home.join("Library/Caches/ms-playwright/chromium-1140/chrome-mac/Chromium.app/Contents/MacOS/Chromium");
        touch(&exe);
        assert_eq!(find(Some(&*home), None), Some(exe));
    }

    #[test]
    fn without_a_cache_the_path_is_searched_for_chromium() {
        let dir = scratch("bin");
        let exe = dir.join("chromium-browser");
        touch(&exe);
        let path = format!("/nonexistent-headla-folder:{}", dir.display());
        assert_eq!(find(None, Some(&path)), Some(exe));
        assert_eq!(find(None, Some("/nonexistent-headla-folder")), None);
    }

    #[test]
    fn the_variable_names_the_browser_and_the_personal_chrome_app_is_refused() {
        let set =
            |v: &'static str| move |name: &str| (name == "HEADLA_CHROMIUM").then(|| v.to_string());
        let err = chromium_path(set(
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ))
        .unwrap_err();
        assert!(err.contains("refusing"), "{err}");
        let none = |_: &str| None;
        let err = chromium_path(none).unwrap_err();
        assert!(err.contains("HEADLA_CHROMIUM"), "{err}");
    }
}
