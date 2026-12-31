//! The shared data table is one grid (issue #1212): the column template (`--dt-cols`) and the narrowest width (`--dt-min`) are written
//! once, on the grid, and the header and every row take them from there. A second place that writes them is a second template, and a
//! row could then differ from the header.

use crate::comments::rust_strings;

/// The folder of the shared data table.
pub const TABLE: &str = "admin/src/components/data/data_table/";

/// The files of the table that write the grid's column template or its narrowest width, in the order given: (path, line number). A test
/// file is left out, and so is a comment.
pub fn template_writers(sources: &[(String, String)]) -> Vec<(String, usize)> {
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with(TABLE) || path.ends_with("_tests.rs") {
            continue;
        }
        for (line, literal) in rust_strings(text) {
            if literal.contains("--dt-cols") || literal.contains("--dt-min") {
                found.push((path.clone(), line));
            }
        }
    }
    found
}
