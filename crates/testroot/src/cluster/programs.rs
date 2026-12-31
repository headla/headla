//! Which PostgreSQL programs a throw-away server uses, whether the tests that need them are switched off, and how its log is shown.

use std::path::{Path, PathBuf};

/// Where Debian and Ubuntu keep the programs of each installed version: `<version>/bin`.
const DEBIAN: &str = "/usr/lib/postgresql";

/// Where Postgres.app keeps them on macOS.
const POSTGRES_APP: &str = "/Applications/Postgres.app/Contents/Versions/latest/bin";

/// The highest of `versions` (folder names such as `9.6` and `16`), compared as numbers.
pub(super) fn newest(versions: impl IntoIterator<Item = String>) -> Option<String> {
    let number = |v: &String| -> Vec<u32> { v.split('.').flat_map(str::parse).collect() };
    versions.into_iter().max_by_key(number)
}

/// The folder of the programs: `HEADLA_PG_BIN`, or where the system keeps them; None when this machine has none. A `HEADLA_PG_BIN`
/// without `pg_ctl` fails the test, so a machine that is set up for these tests never skips them unseen.
pub(super) fn programs() -> Option<PathBuf> {
    let has = |dir: &Path| dir.join("pg_ctl").exists();
    if let Some(dir) = std::env::var_os("HEADLA_PG_BIN").map(PathBuf::from) {
        assert!(has(&dir), "HEADLA_PG_BIN has no pg_ctl: {dir:?}");
        return Some(dir);
    }
    let installed = std::fs::read_dir(DEBIAN).into_iter().flatten().flatten();
    let names = installed.map(|e| e.file_name().to_string_lossy().into_owned());
    let debian = newest(names.filter(|v| has(&Path::new(DEBIAN).join(v).join("bin"))))
        .map(|v| Path::new(DEBIAN).join(v).join("bin"));
    debian.or_else(|| Some(PathBuf::from(POSTGRES_APP)).filter(|dir| has(dir)))
}

/// Whether `HEADLA_SKIP_INTEGRATION` (its value `value`) switches the tests that need PostgreSQL off: only the value `1` does.
pub(super) fn integration_off(value: Option<&str>) -> bool {
    value == Some("1")
}

/// The folder of the programs, or None (with a note when this machine has none) when the integration tests are switched off.
pub(super) fn usable_programs() -> Option<PathBuf> {
    let value = std::env::var("HEADLA_SKIP_INTEGRATION").ok();
    usable_with(value.as_deref(), programs)
}

/// `usable_programs` for a given value of the switch and a given program lookup; the lookup is not called when the switch is on.
fn usable_with(switch: Option<&str>, find: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    if integration_off(switch) {
        return None;
    }
    let bin = find();
    if bin.is_none() {
        eprintln!("skipped: no PostgreSQL programs on this machine (set HEADLA_PG_BIN)");
    }
    bin
}

/// The last `lines` lines of a log that was read as `read`; a read error is named, bytes that are not UTF-8 are shown lossily.
pub(super) fn log_text(read: std::io::Result<Vec<u8>>, lines: usize) -> String {
    match read {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let all: Vec<&str> = text.lines().collect();
            all[all.len().saturating_sub(lines)..].join("\n")
        }
        Err(e) => format!("(could not read the log: {e})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No test covers the choice of the programs: `crates/db/tests/tls.rs` and `plain_owner.rs` start a server with whichever is found.
    #[test]
    fn the_newest_version_is_found_by_number_not_by_letter() {
        let installed = ["9.6", "16", "15"].map(String::from);
        assert_eq!(newest(installed).as_deref(), Some("16"));
        assert_eq!(newest([]), None);
    }

    // Closest: `the_newest_version_is_found_by_number_not_by_letter` (a pure helper test); the switch is a pure function of the
    // variable's value, so no test changes the process environment.
    #[test]
    fn only_the_value_one_switches_the_integration_tests_off() {
        assert!(integration_off(Some("1")));
        for other in [None, Some("0"), Some(""), Some("true")] {
            assert!(!integration_off(other), "{other:?}");
        }
    }

    // Closest: `only_the_value_one_switches_the_integration_tests_off`; it tests the comparison, this one the helper that acts on it.
    #[test]
    fn the_switch_stops_the_lookup_and_other_values_return_the_folder() {
        let found = || Some(PathBuf::from("/pg/bin"));
        let never =
            || -> Option<PathBuf> { panic!("the lookup must not run when the switch is 1") };
        assert_eq!(usable_with(Some("1"), never), None);
        for other in [None, Some("0"), Some("")] {
            assert_eq!(usable_with(other, found), Some(PathBuf::from("/pg/bin")));
        }
        assert_eq!(usable_with(None, || None), None);
    }

    // Closest: the test above; it cannot be extended because it tests another helper.
    #[test]
    fn a_log_that_is_not_utf8_or_not_readable_is_still_shown() {
        let bytes = b"FATAL: \xe9 refused\nsecond".to_vec();
        let shown = log_text(Ok(bytes), 1);
        assert_eq!(shown, "second");
        let shown = log_text(Ok(b"caf\xe9 refused".to_vec()), 5);
        assert!(shown.contains("caf\u{fffd} refused"), "{shown}");
        let gone = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        let shown = log_text(Err(gone), 5);
        assert!(
            shown.contains("could not read") && shown.contains("denied"),
            "{shown}"
        );
    }
}
