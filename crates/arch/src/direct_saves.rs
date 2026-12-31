//! Issue #1243: the admin saves a personal choice (language, time zone, theme, text size, font) only through the save tracker. A
//! `users_api::save_*` call in `admin/src/app/state` outside [`TRACKER`] would show a choice and keep whatever answer arrives, so
//! after two fast choices the page could show one value while the account holds the other.

use crate::gated_code::{production, scanned, test_only};

/// The folder the rule reads.
const STATE: &str = "admin/src/app/state/";

/// The one file that calls the saves of the person's preferences, after the tracker has numbered the choice.
pub const TRACKER: &str = "admin/src/app/state/choices/change.rs";

/// `path:line` of every call of a `users_api::save_*` function in the state outside the tracker. Test code is not read.
pub fn direct_saves(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources {
        if !path.starts_with(STATE) || path == TRACKER || !scanned(path, &tests, &[]) {
            continue;
        }
        for (i, line) in production(text).lines().enumerate() {
            if !line.trim_start().starts_with("//") && line.contains("users_api::save_") {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}
