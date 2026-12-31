//! What a grant on a system area can be limited to (issue #1141): the fields the area declares for a privilege, in words. An area has no
//! items, so its side panel asks only which fields; an area that declares none for the privilege offers no Some. Pure logic, so it is
//! unit-tested.

use crate::i18n::{key_prefix, text};
use headla_core::access::resources;

/// The fields a grant of `privilege` on the area `id` can name, each with its words; none for an area without field rules.
pub fn fields_of(id: &str, privilege: &str) -> Vec<(String, String)> {
    let Some(area) = resources::find(id) else {
        return vec![];
    };
    area.columns_for(privilege)
        .iter()
        .map(|field| (field.to_string(), label_of(id, field)))
        .collect()
}

/// The words of a field: the message `access-field-<area>-<field>`, so a field added to an area needs only its messages.
fn label_of(id: &str, field: &str) -> String {
    let area = id.strip_prefix("headla:").unwrap_or(id);
    let key = [key_prefix!("access-field-"), area, "-", field].concat();
    text(&key.replace('_', "-"), &[])
}

/// Can a grant of `privilege` on `resource` be limited? One on a collection always (its items), one on an area by its fields.
pub fn can_limit(resource: &str, privilege: &str) -> bool {
    resources::find(resource).is_none_or(|area| !area.columns_for(privilege).is_empty())
}

#[cfg(test)]
#[path = "area_tests.rs"]
mod tests;
