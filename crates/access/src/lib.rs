//! API-level access decisions with casbin: may a caller use a privilege on a
//! collection or system resource (deny beats allow)? Which columns may they
//! use? Which grant and row-policy changes are valid? Which rows are visible
//! is decided separately by PostgreSQL row-level security (`headla-db`).

mod abilities;
mod areas;
#[cfg(test)]
mod attached_policies_tests;
#[cfg(test)]
mod based_roles_tests;
mod columns;
mod decide;
mod enforcer;
mod known;
mod model_view;
mod moments;
mod named;
mod presets;
mod related;
mod reload;
mod rules;

pub use abilities::Abilities;
pub use columns::{allowed_columns, check_read_columns, column_forbidden, visible};
pub use enforcer::{Access, AccessError};
pub use known::{fields_named, only_known, only_seen};
pub use model_view::{model_view, written_view, FieldRights, SeenCollection, SeenField};
pub use presets::{checked_write, presets_for, sent_again, Filled};
pub use reload::EnforcerSlot;
pub use rules::{
    address_allowed, check_base, check_list, escapes_limits, panel_allowed, GrantChange,
    GrantRequest, RowPolicyDraft,
};
