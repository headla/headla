//! Access vocabulary: roles, access policies, grants, row policies and the caller of a request.

mod caller;
mod grant;
mod name;
mod policy;
pub mod resources;
mod role;
mod row_policy;

pub use caller::{Caller, CallerKind};
pub use grant::{
    check_privilege, is_shared, is_shared_privilege, privilege_of, privileges, verb_of, Grant,
    PresetSource, Privilege, PRIVILEGES,
};
pub use name::check_access_name;
pub use policy::{AccessPolicy, AccessPolicyPatch};
pub use resources::{FieldRules, Resource};
pub use role::{
    check_key, is_uuid, last_administrator, last_administrator_at, roles_changed_meanwhile, Role,
    RolePatch, RolePolicy, UserRole, ADMINISTRATOR_KEY, ANON_KEY, ANON_ROLE, AUTHENTICATED_KEY,
    AUTHENTICATED_ROLE, DB_ANON_ROLE, DB_AUTHENTICATED_ROLE, KEY_MAX,
};
pub use row_policy::RowPolicy;

/// The privilege words of the registry, by name, for code that needs one privilege (issue #813).
pub mod privileges {
    pub use super::grant::{DELETE, INSERT, SELECT, UPDATE};
}
