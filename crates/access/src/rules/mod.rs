//! Rules for changing grants and row policies, checked before anything is stored, the rule about the address a caller of a role may
//! come from (`address`), checked for every caller, with the check of a new address list, the role a role may be based on (`based_on`),
//! the rule of who may use the admin (`panel`), and which roles limit a caller and their tokens (`limits`).

mod address;
mod based_on;
mod grants;
mod limits;
mod panel;
mod presets;
mod row_policies;

pub use address::{address_allowed, check_list};
pub use based_on::check_base;
pub use grants::{GrantChange, GrantRequest};
pub use limits::escapes_limits;
pub(crate) use limits::limiting_roles;
pub use panel::panel_allowed;
pub use row_policies::RowPolicyDraft;

/// The id of the role or access policy a grant or row policy names (issue #1182); a holder that is not there is refused.
fn holder_id(snap: &headla_core::Snapshot, reference: &str) -> headla_core::ApiResult<String> {
    let holder = snap.holder(reference).map(|h| h.id.to_string());
    holder.ok_or_else(|| {
        headla_core::ApiError::invalid_payload(format!(
            "Role \"{reference}\" doesn't exist.",
            reference = headla_core::items::told(reference)
        ))
    })
}

#[cfg(test)]
mod holder_tests;

#[cfg(test)]
pub(crate) fn test_snapshot() -> headla_core::Snapshot {
    use headla_core::*;
    Snapshot {
        collections: vec![Collection {
            collection: "articles".into(),
            fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
            ..Default::default()
        }],
        roles: vec![Role {
            id: "author".into(),
            key: None,
            name: "Author".into(),
            description: String::new(),
            is_superuser: false,
            require_two_factor: false,
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        }],
        ..Default::default()
    }
}
