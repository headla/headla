//! Which fields of a person a request sends, by the names a grant on `headla:users` can list (issue #1141, `core/src/users/resources.rs`).
//! Create, invite and update ask `Access::require_fields` for them before anything of the request is applied. Each struct is taken apart with every member named, so a new member does not
//! compile until it is listed here (issue #1257).

use super::{Invite, NewUser, UserPatch};

/// The names whose value is sent, in the order of `all`.
fn sent<const N: usize>(all: [(&'static str, bool); N]) -> Vec<&'static str> {
    all.into_iter()
        .filter_map(|(name, is)| is.then_some(name))
        .collect()
}

impl UserPatch {
    /// The fields of this change that need the list. `own`: the person changes their own record, whose names, address and password are
    /// theirs without a grant, so only the fields a manager may change count.
    pub(super) fn fields(&self, own: bool) -> Vec<&'static str> {
        let UserPatch {
            first_name,
            last_name,
            email,
            password,
            roles,
            status,
        } = self;
        sent([
            ("email", !own && email.is_some()),
            ("first_name", !own && first_name.is_some()),
            ("last_name", !own && last_name.is_some()),
            ("roles", roles.is_some()),
            ("status", status.is_some()),
            ("password", !own && password.is_some()),
        ])
    }
}

/// The fields of a new person: always the address, and the names and roles that are not empty (a request that leaves them out reads the
/// same); `password` when the request chooses it, which an account made with one can't do without.
fn of_new((first, last): (&str, &str), roles: &[String], password: bool) -> Vec<&'static str> {
    sent([
        ("email", true),
        ("first_name", !first.is_empty()),
        ("last_name", !last.is_empty()),
        ("roles", !roles.is_empty()),
        ("password", password),
    ])
}

impl NewUser {
    /// The fields of this new person that need the list.
    pub(super) fn fields(&self) -> Vec<&'static str> {
        // The address and the password are always there.
        let NewUser {
            email: _,
            password: _,
            first_name,
            last_name,
            roles,
        } = self;
        of_new((first_name, last_name), roles, true)
    }
}

impl Invite {
    /// The fields of this invite that need the list: no password, which the person chooses.
    pub(super) fn fields(&self) -> Vec<&'static str> {
        let Invite {
            email: _,
            first_name,
            last_name,
            roles,
        } = self;
        of_new((first_name, last_name), roles, false)
    }
}
