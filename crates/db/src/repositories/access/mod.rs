//! The access domain: roles, access policies, grants and row policies.

mod access_policies;
pub(crate) mod administrators;
mod grants;
mod role_save;
mod roles;
mod still_there;

pub use roles::{PgRoleRepository, PolicyDelete, RoleRepository};
