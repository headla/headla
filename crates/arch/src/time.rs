//! Time rule: the calendar maths (a day count turned into year, month and day) is written once, in
//! `crates/core/src/time/`. Every other crate and the admin call it instead of copying it.

/// The number that belongs to the civil-date algorithm (days from 0000-03-01 to 1970-01-01). A file
/// that holds it has its own copy of the algorithm.
const MARKER: &str = "719_468";

/// The Rust files outside `crates/core/src/time/` (and this crate, which names the number) that hold the
/// civil-date algorithm.
pub fn civil_maths_outside_core_time(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, _)| {
            !path.starts_with("crates/core/src/time/") && !path.starts_with("crates/arch/")
        })
        .filter(|(_, text)| text.replace('_', "").contains(&MARKER.replace('_', "")))
        .map(|(path, _)| path.clone())
        .collect()
}
