//! The password of the demo logins in a self-test run (issue #102): there is no fixed one.
//!
//! `HEADLA_DEMO_PASSWORD`, or the file its `_FILE` form names, when it is set (a run against a server started with the same
//! password, `--url`), else one random password made once for this run. A run that starts its own project
//! seeds the three demo logins with it, so every step signs in with [`demo`].

use headla::libs::core::DemoPasswords;
use headla::Config;
use std::sync::OnceLock;

/// The password every demo login has in this run. A configuration that cannot be read has ended the run before (`runner::run`).
pub fn demo() -> &'static str {
    static ONCE: OnceLock<String> = OnceLock::new();
    ONCE.get_or_init(|| {
        Config::from_env()
            .ok()
            .and_then(|config| config.demo_password)
            // A run on the project of a release signs in with the password of its dump.
            .or_else(|| {
                crate::env::get("HEADLA_CHECK_RESTORE")
                    .ok()
                    .filter(|p| !p.is_empty())
                    .map(|_| crate::restore::PASSWORD.to_string())
            })
            .unwrap_or_else(|| DemoPasswords::random().0[0].clone())
    })
}
