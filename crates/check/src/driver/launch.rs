//! How the test browser is started (issue #335): the flags that make it safe are always there, whatever `HEADLA_CHROMIUM` points at and
//! whatever `HEADLA_CHROMIUM_ARGS` adds. It always runs in the old headless mode (the new one can show a window on the desktop) and never
//! touches the macOS keychain (without the mock keychain and the basic password store the browser makes a "Chromium Safe Storage" item in
//! the login keychain, and every test browser after it asks the person at the machine for the keychain password).
//!
//! The browser library takes a flag as its name without the dashes (`("headless", "old")`, `"use-mock-keychain"`) and writes the dashes
//! itself; a flag handed over with its dashes comes out as `----flag`, which the browser does not read. The windowless wrapper of the
//! environment repairs that; a browser started without it has to get the flags right itself, so they are written here in full (`--flag=value`)
//! and split by [`split`] on their way to the library. The library's own default flags are off: a flag that is given twice has its values
//! joined (`--password-store=basic,basic`), which the browser does not read either.

use super::find::chromium_path;
use chromiumoxide::browser::BrowserConfig;
use chromiumoxide::handler::viewport::Viewport;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What no start of the test browser is without. A flag of `HEADLA_CHROMIUM_ARGS` that would change one of these is dropped.
pub const SAFE: [&str; 3] = [
    "--headless=old",
    "--use-mock-keychain",
    "--password-store=basic",
];

/// The names of the flags `HEADLA_CHROMIUM_ARGS` may not set (the safe ones, and the headless mode in any form).
const PROTECTED: [&str; 3] = ["--headless", "--use-mock-keychain", "--password-store"];

/// The flags every automated browser gets (the defaults of the browser library, which are off so that none is given twice), and the flags
/// that keep a test browser quiet, plain and the same on every machine.
const OWN: [&str; 27] = [
    "--disable-background-networking",
    "--enable-features=NetworkService,NetworkServiceInProcess",
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-breakpad",
    "--disable-client-side-phishing-detection",
    "--disable-component-extensions-with-background-pages",
    "--disable-default-apps",
    "--disable-dev-shm-usage",
    "--disable-features=TranslateUI",
    "--disable-hang-monitor",
    "--disable-ipc-flooding-protection",
    "--disable-popup-blocking",
    "--disable-prompt-on-repost",
    "--disable-renderer-backgrounding",
    "--disable-sync",
    "--force-color-profile=srgb",
    "--metrics-recording-only",
    "--enable-automation",
    "--enable-blink-features=IdleDetection",
    "--lang=en_US",
    "--hide-scrollbars",
    "--mute-audio",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-gpu",
    "--disable-smooth-scrolling",
];

/// The test browser and its flags, joined by spaces, for a script that starts the browser itself (the reference script of the
/// look review of issue #403): found as the driver finds it, so a machine without `HEADLA_CHROMIUM` gives the Playwright build,
/// and started with the same safe flags (issue #517).
pub fn for_script(env: impl Fn(&str) -> Option<String>) -> Result<(PathBuf, String), String> {
    let chromium = chromium_path(&env)?;
    // The build machine may name a flag without its dashes, as the browser library takes it (`no-sandbox`); a script hands the
    // flags to the browser as they are, where a word without dashes is a page to open. Each gets its dashes before the safe
    // flags are checked, so `headless=new` cannot pass for a flag of another name either.
    let extra: Option<String> = env("HEADLA_CHROMIUM_ARGS").map(|all| {
        let dashed = all
            .split_whitespace()
            .map(|f| format!("--{}", f.trim_start_matches('-')));
        dashed.collect::<Vec<_>>().join(" ")
    });
    let all = flags(env("HEADLA_CHROMIUM").as_deref(), extra.as_deref());
    Ok((chromium, all.join(" ")))
}

/// Does this flag set one of the protected ones (`--headless`, `--headless=new`, `--password-store=gnome`, ...)?
fn changes_a_safe_flag(flag: &str) -> bool {
    let name = flag.split('=').next().unwrap_or(flag);
    PROTECTED.contains(&name)
}

/// The flags of a start of the test browser: the safe ones, the plain ones, then those of `HEADLA_CHROMIUM_ARGS` (`extra`) that do not
/// change a safe one. `chromium` is `HEADLA_CHROMIUM`: a wrapper or another build gets the same flags as the default browser.
pub fn flags(chromium: Option<&str>, extra: Option<&str>) -> Vec<String> {
    let _ = chromium;
    let added: Vec<String> = extra
        .unwrap_or("")
        .split_whitespace()
        .filter(|f| !changes_a_safe_flag(f))
        .map(String::from)
        .collect();
    // A flag of the environment replaces the plain flag of the same name (two of one name would have their values joined).
    let replaced = |own: &&str| added.iter().any(|f| split(f).0 == split(own).0);
    SAFE.iter()
        .copied()
        .chain(OWN.iter().filter(|f| !replaced(f)).copied())
        .map(String::from)
        .chain(added.iter().cloned())
        .collect()
}

/// A flag as the browser library wants it: its name without the dashes, and its value if it has one (`--headless=old` is `("headless", Some("old"))`).
pub fn split(flag: &str) -> (&str, Option<&str>) {
    let bare = flag.trim_start_matches('-');
    match bare.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (bare, None),
    }
}

/// Old headless Chromium with its own profile, the keychain never touched (`launch`); phone emulation below 700 px.
pub fn config(profile: &Path, width: u32, height: u32) -> Result<BrowserConfig, String> {
    let chromium = chromium_path(|name| crate::env::get(name).ok())?;
    let flags = flags(
        crate::env::get("HEADLA_CHROMIUM").ok().as_deref(),
        crate::env::get("HEADLA_CHROMIUM_ARGS").ok().as_deref(),
    );
    let mut builder = BrowserConfig::builder()
        .chrome_executable(chromium)
        .user_data_dir(profile)
        .window_size(width, height)
        .viewport(Viewport {
            width,
            height,
            device_scale_factor: Some(2.0),
            emulating_mobile: width < 700,
            is_landscape: width > height,
            has_touch: width < 700,
        })
        // The library's own `--headless` asks for the new mode and its default flags would be given twice: ours say it all.
        .with_head()
        .disable_default_args()
        .launch_timeout(Duration::from_secs(30));
    for flag in &flags {
        builder = match split(flag) {
            (name, Some(value)) => builder.arg((name, value)),
            (name, None) => builder.arg(name),
        };
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `main_tests` of the runner (it checks the options of a run); it cannot be extended because it does not start a
    // browser, and this is about the flags of the start.
    #[test]
    fn the_safe_flags_are_always_there_with_and_without_a_browser_of_the_environment() {
        let wrapper = "/opt/test-browsers/chromium-windowless.sh";
        for (chromium, extra) in [
            (None, None),
            (Some(wrapper), None),
            (None, Some("--no-sandbox")),
            (Some(wrapper), Some("--no-sandbox --lang=en")),
        ] {
            let all = flags(chromium, extra);
            for want in SAFE {
                assert_eq!(
                    all.iter().filter(|f| *f == want).count(),
                    1,
                    "{want} in {all:?}"
                );
            }
        }
        let both = flags(None, Some("--no-sandbox --lang=en"));
        assert!(both.ends_with(&["--no-sandbox".to_string(), "--lang=en".to_string()]));
        assert_eq!(
            both.iter().filter(|f| f.starts_with("--lang")).count(),
            1,
            "the flag of the environment replaces ours"
        );
    }

    #[test]
    fn a_flag_of_the_environment_cannot_turn_a_safe_one_off() {
        let all = flags(
            None,
            Some("--headless=new --headless --password-store=gnome --use-mock-keychain=0 --no-sandbox"),
        );
        assert!(all.contains(&"--no-sandbox".to_string()));
        assert!(
            !all.iter().any(|f| f == "--headless=new"
                || f == "--headless"
                || f == "--password-store=gnome"
                || f == "--use-mock-keychain=0"),
            "{all:?}"
        );
        assert_eq!(
            all.iter().filter(|f| f.starts_with("--headless")).count(),
            1
        );
    }

    #[test]
    fn a_flag_goes_to_the_library_without_its_dashes_and_no_name_is_given_twice() {
        assert_eq!(split("--headless=old"), ("headless", Some("old")));
        assert_eq!(split("--use-mock-keychain"), ("use-mock-keychain", None));
        assert_eq!(
            split("--enable-features=NetworkService,NetworkServiceInProcess"),
            (
                "enable-features",
                Some("NetworkService,NetworkServiceInProcess")
            )
        );
        let all = flags(None, None);
        assert!(all
            .iter()
            .all(|f| f.starts_with("--") && !f.starts_with("---")));
        let mut names: Vec<&str> = all.iter().map(|f| split(f).0).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(
            names.len(),
            before,
            "a flag is given twice: its values would be joined"
        );
    }
}
