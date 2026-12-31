//! What a statement reads of `pg_stat_activity` (issue #1147). The view lists the connections of the whole database server, and the
//! merge gate and the self-test run several databases of one server at the same time, so a statement that does not name its own
//! database can count, or end, a connection of another run.

use crate::comments::rust_strings;

const VIEW: &str = "pg_stat_activity";
const OWN_DATABASE: &str = "datname = current_database()";

/// Every statement (one string literal) that reads the view and does not keep to its own database: `path:line` and what is missing.
/// This crate is left out: its strings are the rule and its planted text, never statements.
pub fn server_wide_reads(files: &[(String, String)]) -> Vec<String> {
    files
        .iter()
        .filter(|(path, _)| !path.starts_with("crates/arch/"))
        .flat_map(|(path, text)| {
            rust_strings(text)
                .into_iter()
                .filter(|(_, sql)| sql.contains(VIEW) && !sql.contains(OWN_DATABASE))
                .map(move |(line, _)| {
                    format!("{path}:{line} reads {VIEW} without `{OWN_DATABASE}`")
                })
        })
        .collect()
}
