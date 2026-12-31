//! The variables of the activity list: the log export and how long the list is kept.

use super::var;
use crate::export::Settings;

/// The log export the operator named: the values of the variables that every sink of the registry names (each sink in
/// `headla_services::activity::export::sinks` lists its own, so a new sink needs no line here).
pub fn log_export(secret: impl Fn(&str) -> Option<String>) -> Settings {
    Settings::collect(var, secret)
}

/// `HEADLA_ACTIVITY_RETENTION_DAYS`, as written.
pub fn activity_retention_days() -> Option<String> {
    var("HEADLA_ACTIVITY_RETENTION_DAYS")
}
