//! The groups of the navigation: the sidebar's Content and Manage, and the groups of the Settings hub, in the order they are listed. A group
//! has an id (the group a page or a privilege area names) and the key of its heading, so the sidebar, the hub and the privileges page show
//! one heading per group, the same words in the same order (issue #360).

use crate::i18n::key;

/// A group: its id and the key of its heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: &'static str,
    pub heading: &'static str,
}

/// The id of the group of the collections.
pub const CONTENT: &str = "content";

/// The heading of the collections (Content in the sidebar, the first section of the privileges page).
pub const CONTENT_HEADING: &str = key!("common-content");

/// The id of the section of the sidebar that holds Files, which belongs to Headla and not to the project (issue #1847).
pub const FILES: &str = "files";

/// The heading of the section `FILES`.
pub const FILES_HEADING: &str = key!("sidebar-group-files");

/// The id of the group of the management pages of daily work (Users, Activity): sidebar entries of their own (issue #343).
pub const MAIN: &str = "main";

/// The heading of the group `MAIN` in the sidebar and in the privileges page.
pub const MAIN_HEADING: &str = key!("sidebar-group-manage");

/// The groups of the Settings hub (issue #313), in the order the hub lists them, each under its heading.
pub const GROUPS: [Group; 4] = [
    Group {
        id: "data",
        heading: key!("settings-hub-group-data"),
    },
    Group {
        id: "developer",
        heading: key!("settings-hub-group-developers"),
    },
    Group {
        id: "project",
        heading: key!("settings-hub-group-project"),
    },
    Group {
        id: "system",
        heading: key!("settings-hub-system"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hub_groups_have_distinct_ids_and_none_is_the_content_or_the_daily_group() {
        let ids: Vec<&str> = GROUPS.iter().map(|g| g.id).collect();
        assert_eq!(ids, ["data", "developer", "project", "system"]);
        assert!(!ids.contains(&CONTENT) && !ids.contains(&MAIN));
    }
}
