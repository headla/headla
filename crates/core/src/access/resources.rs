//! The resources that grants apply to besides the collections: each domain declares its own
//! (`<domain>/resources.rs`) with the actions a grant can name, and this collects them. The grant check of the
//! access crate and the privileges page of the admin read the list, so a resource added by a domain (files,
//! views, templates) needs no edit to either. The ids are the names stored in the grants table.

use crate::{activity, auth, automations, jobs, model, settings, users};

/// A thing, other than a collection, that a role can be granted access to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resource {
    /// What a grant stores (`headla:users`).
    pub id: &'static str,
    /// How the privileges page names it.
    pub label: &'static str,
    /// The page group it is listed under in the admin's navigation and in the privileges page: `main` (the sidebar's pages of daily work),
    /// `data`, `developer`, `project` or `system` (the groups of the Settings hub). Issue #360: one group id, one heading, in both places.
    pub group: &'static str,
    /// The privileges a grant on it can name.
    pub actions: &'static [&'static str],
    /// The fields a column list of a grant on it can name, by the privileges the area applies such a list to; a grant of any other
    /// privilege with a column list is refused (issues #1095 and #1140: a limit that nothing enforces must not be saved). Empty: the
    /// area has no field rules.
    pub columns: &'static [FieldRules],
    /// The collection name a field uses to link to it (`users`), when a field may link to it.
    pub link: Option<&'static str>,
}

/// The fields a column list can name in a grant of one of `privileges`. What is read of a person and what is written are not the same
/// fields (issue #1142), so an area can have several.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldRules {
    pub privileges: &'static [&'static str],
    pub fields: &'static [&'static str],
}

/// The resource of the access domain itself: roles, their grants and row policies.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:roles",
    label: "Roles & permissions",
    group: "data",
    actions: &super::PRIVILEGES,
    columns: &[],
    link: None,
}];

impl Resource {
    /// The fields a column list of a grant of `privilege` can name; none: such a grant can't have a list.
    pub fn columns_for(&self, privilege: &str) -> &'static [&'static str] {
        self.columns
            .iter()
            .find(|rules| rules.privileges.contains(&privilege))
            .map_or(&[], |rules| rules.fields)
    }
}

/// Every resource of every domain, in the order the privileges page shows them: the order of the admin's navigation, the pages of the
/// sidebar and then those of the Settings list (issue #343).
pub fn all() -> Vec<&'static Resource> {
    [
        users::resources::RESOURCES,
        activity::resources::RESOURCES,
        model::resources::RESOURCES,
        RESOURCES,
        auth::resources::RESOURCES,
        automations::resources::RESOURCES,
        jobs::resources::RESOURCES,
        settings::resources::RESOURCES,
    ]
    .into_iter()
    .flat_map(|list| list.iter())
    .collect()
}

/// The object a grant names to cover the collection `coll`: the resource a link to `coll` reaches (`users` is `headla:users`), else
/// the collection itself.
pub fn object_of(coll: &str) -> &str {
    all()
        .into_iter()
        .find(|r| r.link == Some(coll))
        .map_or(coll, |r| r.id)
}

/// The resource `id`, when a domain declares it.
pub fn find(id: &str) -> Option<&'static Resource> {
    all().into_iter().find(|r| r.id == id)
}

/// Is `id` a resource a grant can be on?
pub fn is_resource(id: &str) -> bool {
    find(id).is_some()
}

#[cfg(test)]
#[path = "resources_tests.rs"]
mod tests;
