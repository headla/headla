//! Who may use the admin (issue #1119): the switch "May use the admin" (`Role::admin_access`) of the roles a person holds. It decides
//! whether a browser session of the admin may be opened or renewed, and nothing else: what a person may read and write is decided by
//! the grants, in the admin and through the API alike.

use headla_core::{Snapshot, AUTHENTICATED_ROLE};

/// May a person whose own roles are `own` (ids, without the built-in role every signed-in person has) use the admin? One role with the
/// switch on is enough; a person with no role of their own follows the switch of the signed-in role. The Administrator role is always
/// on, whatever is stored. A role that is not in `snap` lets nobody in.
pub fn panel_allowed(snap: &Snapshot, own: &[String]) -> bool {
    let on = |id: &str| {
        snap.role(id)
            .is_some_and(|r| r.is_superuser || r.admin_access)
    };
    if own.is_empty() {
        return on(AUTHENTICATED_ROLE);
    }
    own.iter().any(|id| on(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::test_snapshot;
    use headla_core::Role;

    /// A project with the roles `(id, switch)`, the signed-in role with the switch `signed_in`, and the Administrator role, whose
    /// stored switch is off.
    fn project(signed_in: bool, roles: &[(&str, bool)]) -> Snapshot {
        let mut snap = test_snapshot();
        let plain = snap.roles[0].clone();
        let with = |id: &str, admin_access: bool| Role {
            id: id.into(),
            admin_access,
            ..plain.clone()
        };
        snap.roles = roles.iter().map(|(id, on)| with(id, *on)).collect();
        snap.roles.push(with(AUTHENTICATED_ROLE, signed_in));
        snap.roles.push(Role {
            admin_access: false,
            ..Role::administrator("admin")
        });
        snap
    }

    fn allowed(snap: &Snapshot, own: &[&str]) -> bool {
        let own: Vec<String> = own.iter().map(|r| r.to_string()).collect();
        panel_allowed(snap, &own)
    }

    #[test]
    fn one_role_with_the_switch_on_is_enough() {
        let snap = project(false, &[("shopper", false), ("editor", true)]);
        assert!(allowed(&snap, &["editor"]));
        assert!(allowed(&snap, &["shopper", "editor"]));
        assert!(allowed(&snap, &["editor", "shopper"]));
    }

    #[test]
    fn all_own_roles_off_means_no_panel() {
        // The signed-in role is on, and does not count for a person who has a role of their own.
        let snap = project(true, &[("shopper", false), ("guest", false)]);
        assert!(!allowed(&snap, &["shopper"]));
        assert!(!allowed(&snap, &["shopper", "guest"]));
        assert!(!allowed(&snap, &["gone"]));
    }

    #[test]
    fn a_person_with_no_role_of_their_own_follows_the_signed_in_role() {
        assert!(allowed(&project(true, &[("shopper", false)]), &[]));
        assert!(!allowed(&project(false, &[("editor", true)]), &[]));
    }

    #[test]
    fn an_administrator_always_has_the_panel() {
        let snap = project(false, &[("shopper", false)]);
        assert!(allowed(&snap, &["admin"]));
        assert!(allowed(&snap, &["shopper", "admin"]));
    }
}
