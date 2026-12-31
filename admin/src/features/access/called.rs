//! What a role and a permission are called on the pages of other subjects (issue #1574): by words, never by an id.

use super::pages::roles::{action_label, row_title};
use crate::i18n::t;
use headla_core::access::resources;
use headla_wire::access::{role_name, Role};

/// The name of the role with this id; "Not shown" when `roles` does not hold it (the person may not read the roles, or it is gone).
pub fn role_called(roles: &[Role], id: &str) -> String {
    role_name(roles, id).map_or_else(|| t!("access-role-not-shown"), str::to_string)
}

/// "Project settings: Edit" for `<role>:<area or collection>:<privilege>`, the item the log keeps for a permission; None for a text of
/// another form. The words are those of the Access table.
pub fn grant_title(item: &str) -> Option<String> {
    let (_, rest) = item.split_once(':')?;
    let (on, privilege) = rest.rsplit_once(':')?;
    let area = resources::all().into_iter().find(|r| r.id == on);
    let title = row_title(on, area.map_or("", |r| r.label));
    Some(format!("{title}: {}", action_label(privilege)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `a_permission_is_told_by_its_area_and_action_and_the_export_keeps_the_whole_item` (activity rows); it builds whole
    // rows, and this one is about texts that are no item of a permission.
    #[test]
    fn a_text_of_another_form_is_no_permission() {
        assert_eq!(grant_title("7"), None);
        assert_eq!(grant_title("r1:articles"), None);
        assert_eq!(
            grant_title("r1:articles:insert").as_deref(),
            Some("Articles: Add")
        );
    }
}
