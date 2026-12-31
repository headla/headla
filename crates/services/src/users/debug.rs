//! `Debug` of the user types that hold or carry a password, and of the two services that hold
//! connections: `{:?}` writes no secret (issue #91).

use super::{NewUser, UserPatch, UserService};
use crate::access::RoleService;

impl std::fmt::Debug for UserPatch {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserPatch")
            .field("first_name", &self.first_name)
            .field("last_name", &self.last_name)
            .field("email", &self.email)
            .field("password", &"[redacted]")
            .field("roles", &self.roles)
            .field("status", &self.status)
            .finish()
    }
}

// The password is left out: `{:?}` in a log line or a panic message must not write it.
crate::redacted_debug!(NewUser: email, password => hidden, first_name, last_name, roles);

crate::opaque_debug!(UserService);
crate::opaque_debug!(RoleService);
