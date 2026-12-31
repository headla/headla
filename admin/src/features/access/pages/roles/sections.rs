//! The sections of the privileges table (issue #360): Content with the collections of the project first, then Files (issue #1895) and
//! the groups of the sidebar and of the Settings hub in their order, each with its areas in the order of the navigation. A group has the same heading and the same entries as in the
//! navigation, because both read `components::navigation::groups` and the group each area names.

use super::matrix_cell::row_title;
use crate::components::groups::{CONTENT_HEADING, FILES_HEADING, GROUPS, MAIN, MAIN_HEADING};
use headla_core::access::resources;

/// One section of the table: its heading (a message key) and its rows, each the id and the name the row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub heading: &'static str,
    pub rows: Vec<(String, String)>,
}

/// The sections for the collections (`collections`: the id and the title of each, in the order they show) and every area of the domains.
/// A section without rows is not there.
pub fn sections(collections: &[(String, String)]) -> Vec<Section> {
    let (files, content) = collections
        .iter()
        .cloned()
        .partition(|(id, _)| id == headla_core::files::COLLECTION);
    let mut out = vec![
        Section {
            heading: CONTENT_HEADING,
            rows: content,
        },
        Section {
            heading: FILES_HEADING,
            rows: files,
        },
    ];
    let daily = (MAIN, MAIN_HEADING);
    let hub = GROUPS.iter().map(|g| (g.id, g.heading));
    for (id, heading) in std::iter::once(daily).chain(hub) {
        let rows: Vec<(String, String)> = resources::all()
            .into_iter()
            .filter(|r| r.group == id)
            .map(|r| (r.id.to_string(), row_title(r.id, r.label)))
            .collect();
        if !rows.is_empty() {
            out.push(Section { heading, rows });
        }
    }
    out.retain(|s| !s.rows.is_empty());
    out
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
