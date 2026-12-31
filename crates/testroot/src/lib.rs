//! Where a test finds its crate: `CARGO_MANIFEST_DIR` is read when the test runs, and the folder the
//! test was built in is only the fallback. Checkouts that share one target folder build a test to the
//! same file, so a test built in one checkout and run in another would read the wrong files (issues
//! #344 and #345). Every test that reads the repository goes through [`manifest_dir`]; the architecture
//! tests fail for a read of the variable anywhere else. [`recorded`] holds a test's output to the copy recorded next to it.
//! [`watchdog`] turns code that loops forever into a failed run. [`cluster`] starts a PostgreSQL server of a test's own.
//! [`stand_in`] carries out the commands of a page with stand-ins for programs such as `sudo`. [`again`] runs a test
//! a second time in a process of its own, with another umask or limit.

#[cfg(unix)]
pub mod again;
pub mod cluster;
pub mod recorded;
#[cfg(unix)]
pub mod stand_in;
pub mod watchdog;

use std::ffi::OsString;
use std::path::PathBuf;

/// The variable Cargo sets to the crate folder when a test runs; a test that starts another test binary sets
/// it for that run (issue #960), so the started test reads the tree it was given.
pub const MANIFEST_DIR_VARIABLE: &str = "CARGO_MANIFEST_DIR";

/// The folder of the crate under test. `built` is `env!("CARGO_MANIFEST_DIR")` of the calling crate;
/// it is used only when Cargo did not set the variable for the run.
pub fn manifest_dir(built: &str) -> PathBuf {
    from_running(std::env::var_os(MANIFEST_DIR_VARIABLE), built)
}

/// [`manifest_dir`] with the running value passed in, so the choice can be checked without changing
/// the process environment.
pub fn from_running(running: Option<OsString>, built: &str) -> PathBuf {
    running.map_or_else(|| PathBuf::from(built), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The one test of the choice between the running and the built folder: every crate, arch's
    // own `root` included, reaches it through this helper (issue #440 removed arch's copy).
    #[test]
    fn the_running_folder_wins_and_the_built_one_is_the_fallback() {
        let running = from_running(Some("/run/crates/x".into()), "/built/crates/x");
        assert_eq!(running, PathBuf::from("/run/crates/x"));
        let built = from_running(None, "/built/crates/x");
        assert_eq!(built, PathBuf::from("/built/crates/x"));
    }
}
