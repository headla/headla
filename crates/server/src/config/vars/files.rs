//! The variables of the files (issues #3, #290).

use super::var;
use headla_services::files::choice::StorageChoice;
use headla_services::files::drivers::local::DIR;
use headla_services::files::drivers::s3::PREFIX;

/// The limits of the files (issue #3), as written: `HEADLA_FILES_MAX_BYTES` and `HEADLA_FILES_TYPES` (what may be uploaded).
pub fn files_vars() -> (Option<String>, Option<String>) {
    (var("HEADLA_FILES_MAX_BYTES"), var("HEADLA_FILES_TYPES"))
}

/// Where the bytes of the files are kept (issue #290): the driver and the variables every storage driver names (each driver in
/// `headla_services::files::drivers` lists its own, so a new driver needs no line here).
pub fn files_storage(secret: impl Fn(&str) -> Option<String>) -> StorageChoice {
    StorageChoice::collect(var, secret)
}

/// `chosen` with a place of its own for the check run `name` (issue #1863: a place holds the files of one project): a folder below the one that is
/// named, or below the temporary one, and a prefix in the bucket. A word that is new for each process keeps what an earlier run left apart.
pub fn files_of_a_check(chosen: StorageChoice, name: &str) -> StorageChoice {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let run = RUN.get_or_init(|| headla_core::random_token().chars().take(8).collect());
    let below = chosen.value(DIR).map_or_else(
        || std::env::temp_dir().join("headla-check-files"),
        std::path::PathBuf::from,
    );
    let own = below.join(format!("{name}-{run}"));
    chosen
        .with(DIR, &own.to_string_lossy())
        .with(PREFIX, &format!("headla-check/{name}-{run}/"))
}

/// The folder of the check run `name` in this process, which [`files_of_a_check`] gave it.
pub fn folder_of_a_check(name: &str) -> Option<std::path::PathBuf> {
    let own = files_of_a_check(files_storage(|_| None), name);
    own.value(DIR).map(std::path::PathBuf::from)
}
