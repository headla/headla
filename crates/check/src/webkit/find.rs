//! Where the WebKit of the self-test is (issue #390): the WebDriver server of WebKitGTK (`WebKitWebDriver`), the small browser it drives
//! (`MiniBrowser`) and `xvfb-run`, which gives the browser a display of its own in memory, so it never shows a window on a desktop.
//! `HEADLA_WEBKIT_DRIVER` and `HEADLA_WEBKIT` name another driver or browser. The macOS `safaridriver` is refused whatever way it was
//! found, also through a link: it drives the person's own Safari in a window on their screen.

use crate::program::accepted;
use std::io;
use std::path::{Path, PathBuf};

/// Where the distributions put the browser of WebKitGTK: Debian and Ubuntu (by machine), then Fedora.
const BROWSERS: [&str; 3] = [
    "/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/MiniBrowser",
    "/usr/lib/aarch64-linux-gnu/webkit2gtk-4.1/MiniBrowser",
    "/usr/libexec/webkit2gtk-4.1/MiniBrowser",
];

/// The programs one WebKit run needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The WebDriver server.
    pub driver: PathBuf,
    /// The browser the driver starts.
    pub browser: PathBuf,
    /// `xvfb-run`: the display in memory.
    pub display: PathBuf,
}

/// The programs of a WebKit run, from the environment (`env`) and the real place of a path (`real`: links resolved, an error when
/// nothing is there). An error names what is missing and how to install it, or why the driver is refused.
pub fn find(
    env: impl Fn(&str) -> Option<String>,
    real: impl Fn(&Path) -> io::Result<PathBuf>,
) -> Result<Found, String> {
    let exists = |p: &Path| real(p).is_ok();
    let path = env("PATH").unwrap_or_default();
    let on_path = |name: &str| {
        path.split(':')
            .map(|dir| Path::new(dir).join(name))
            .find(|p| exists(p))
    };
    let driver = match env("HEADLA_WEBKIT_DRIVER") {
        Some(set) => PathBuf::from(set),
        None => on_path("WebKitWebDriver").ok_or(MISSING)?,
    };
    let driver = accepted("WebKitWebDriver", driver, &real, refuse_safari)?;
    let browser = match env("HEADLA_WEBKIT") {
        Some(set) => PathBuf::from(set),
        None => BROWSERS
            .iter()
            .map(PathBuf::from)
            .find(|p| exists(p))
            .ok_or(MISSING)?,
    };
    let browser = accepted("MiniBrowser", browser, &real, refuse_safari)?;
    let display = on_path("xvfb-run")
        .ok_or("no xvfb-run: WebKit needs a display in memory (install the package xvfb)")?;
    Ok(Found {
        driver,
        browser,
        display,
    })
}

/// What is said when WebKit is not installed.
const MISSING: &str = "no WebKit for the self-test: install the package webkit2gtk-driver (it brings WebKitWebDriver and MiniBrowser)";

/// An error when `path` is Safari or its driver. Called on the path as written and again once links are resolved.
fn refuse_safari(path: &Path) -> Result<(), String> {
    if path.to_string_lossy().to_lowercase().contains("safari") {
        return Err(format!(
            "refusing to drive Safari ({}): it opens a window on the desktop; use WebKitWebDriver",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest tests are those of `driver/find.rs` (where the test Chromium is); they cannot be extended because they find
    // one browser and its build folders, and WebKit is three programs found in other places.
    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.to_string())
        }
    }

    /// A disk with `files`, each a path and the place it leads to when it is a link.
    fn disk<'a>(files: &'a [(&'a str, &'a str)]) -> impl Fn(&Path) -> io::Result<PathBuf> + 'a {
        move |path| {
            files
                .iter()
                .find(|(at, _)| path == Path::new(at))
                .map(|(at, to)| PathBuf::from(if to.is_empty() { at } else { to }))
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }
    }

    const DRIVER: (&str, &str) = ("/usr/bin/WebKitWebDriver", "");
    const DISPLAY: (&str, &str) = ("/usr/bin/xvfb-run", "");
    const BROWSER: (&str, &str) = (BROWSERS[0], "");
    const PATH: (&str, &str) = ("PATH", "/usr/local/bin:/usr/bin");

    #[test]
    fn the_packages_of_ubuntu_are_found_on_the_path_and_in_their_folder() {
        assert_eq!(
            find(env(&[PATH]), disk(&[DRIVER, DISPLAY, BROWSER])),
            Ok(Found {
                driver: "/usr/bin/WebKitWebDriver".into(),
                browser: "/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/MiniBrowser".into(),
                display: "/usr/bin/xvfb-run".into(),
            })
        );
    }

    #[test]
    fn the_environment_names_another_driver_and_browser() {
        let vars = [
            PATH,
            ("HEADLA_WEBKIT_DRIVER", "/opt/wk/WebKitWebDriver"),
            ("HEADLA_WEBKIT", "/opt/wk/MiniBrowser"),
        ];
        let named = [
            DISPLAY,
            ("/opt/wk/WebKitWebDriver", "/opt/wk-2.46/WebKitWebDriver"),
            ("/opt/wk/MiniBrowser", ""),
        ];
        let found = find(env(&vars), disk(&named)).map(|f| (f.driver, f.browser));
        assert_eq!(
            found,
            Ok((
                "/opt/wk/WebKitWebDriver".into(),
                "/opt/wk/MiniBrowser".into()
            )),
            "a link to another WebKit is kept as it was named"
        );
    }

    // The closest test is `the_environment_names_another_driver_and_browser`; it holds the names that are taken, and here each
    // variable has a mistyped path, which has to be named in an error of its own.
    #[test]
    fn a_path_of_the_environment_with_nothing_there_is_named() {
        for (variable, typed) in [
            ("HEADLA_WEBKIT_DRIVER", "/opt/wk/WebKitWebDrver"),
            ("HEADLA_WEBKIT", "/opt/wk/MiniBrowsr"),
        ] {
            let vars = [PATH, (variable, typed)];
            let found = find(env(&vars), disk(&[DRIVER, DISPLAY, BROWSER]));
            let said = found.expect_err(variable);
            assert!(said.contains(&format!("not found at {typed}")), "{said}");
        }
    }

    // The closest test is `safari_is_refused_and_a_missing_webkit_says_what_to_install`; it refuses the path as written, and here
    // no path says Safari until its link is followed, for each way a program is found.
    #[test]
    fn a_link_to_safari_is_refused_whatever_way_it_was_found() {
        let safari = "/usr/bin/safaridriver";
        let app = "/Applications/Safari.app/Contents/MacOS/Safari";
        let named = "/opt/wk/linked";
        let cases = [
            (vec![PATH, ("HEADLA_WEBKIT_DRIVER", named)], (named, safari)),
            (vec![PATH, ("HEADLA_WEBKIT", named)], (named, app)),
            (vec![PATH], ("/usr/local/bin/WebKitWebDriver", safari)),
        ];
        for (vars, link) in cases {
            let said = find(env(&vars), disk(&[link, DRIVER, DISPLAY, BROWSER]))
                .expect_err("a link to Safari");
            assert!(said.contains("refusing to drive Safari"), "{said}");
        }
    }

    #[test]
    fn safari_is_refused_and_a_missing_webkit_says_what_to_install() {
        let vars = [PATH, ("HEADLA_WEBKIT_DRIVER", "/usr/bin/safaridriver")];
        let all = [("/usr/bin/safaridriver", ""), DISPLAY, BROWSER];
        let refused = find(env(&vars), disk(&all)).err().unwrap_or_default();
        assert!(refused.contains("refusing to drive Safari"), "{refused}");
        let none = find(env(&[PATH]), disk(&[])).err();
        assert!(none.unwrap_or_default().contains("webkit2gtk-driver"));
        let no_display = find(env(&[PATH]), disk(&[DRIVER, BROWSER]));
        assert!(no_display.err().unwrap_or_default().contains("xvfb"));
    }
}
