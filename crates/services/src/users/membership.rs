//! Which roles a person may be given and by whom (issue #1092), who may change the account of an administrator (issue #1093) and what
//! a person signs in with (issue #1114), and the roles a change of a person gives or takes away, kept in the log entry of the change (issue #423). The log then lists a
//! person given a role or taken out of it among the changes of that role (`role` in `ActivityQuery`).

use super::UserPatch;
use crate::shared::address::normalize_email;
use headla_access::Access;
use headla_core::items::told;
use headla_core::{ApiError, ApiResult, Audit, Caller, Role, User};
use headla_db::Checked;
use serde_json::json;

/// The roles `acc` asks for a person who has the roles `present` now (none for a new person). They must exist and can't be the
/// built-in ones (those are implicit), and `acc` needs the right to each role the change gives or takes away. Each one is named by
/// its id or its key; the answer holds the ids, which is what a membership keeps.
pub(super) fn check_roles(
    a: &Access,
    acc: &Caller,
    present: &[String],
    roles: &[String],
) -> ApiResult<Vec<String>> {
    let ids = ids_of(a, roles)?;
    may_move(a, acc, present, &ids)?;
    Ok(ids)
}

/// The first of the roles `ids` that `acc` has no right to, or None when they have the right to all: an administrator has it to every
/// role, anyone else never to the Administrator role, and to another role only when they hold it or may change roles (`headla:roles`
/// update). A role that is gone is refused.
fn first_without_right<'a, 'i>(
    a: &'a Access,
    acc: &Caller,
    ids: impl IntoIterator<Item = &'i String>,
) -> ApiResult<Option<&'a Role>> {
    if acc.superuser {
        return Ok(None);
    }
    let manages_roles = a.can(acc, "headla:roles", "update");
    for id in ids {
        let role = a.role(id).ok_or_else(ApiError::forbidden)?;
        if role.is_superuser || !(manages_roles || acc.roles.contains(id)) {
            return Ok(Some(role));
        }
    }
    Ok(None)
}

/// Refuse a change from the roles `before` to the roles `after` (ids) that gives or takes a role `acc` has no right to. A role in both
/// lists needs no right. The refusal names both ways to the right, so the caller knows what to ask for (issue #1193).
fn may_move(a: &Access, acc: &Caller, before: &[String], after: &[String]) -> ApiResult<()> {
    let given = after.iter().filter(|r| !before.contains(r));
    let taken = before.iter().filter(|r| !after.contains(r));
    let Some(role) = first_without_right(a, acc, given.chain(taken))? else {
        return Ok(());
    };
    Err(ApiError::ForbiddenBecause(if role.is_superuser {
        format!(
            "Only an administrator can give someone the role \"{}\" or take it away.",
            told(&role.name)
        )
    } else {
        format!(
            "You can't give someone the role \"{}\" or take it away, because you neither hold it yourself nor have the right to change roles.",
            told(&role.name)
        )
    }))
}

/// The ids of the roles `roles` names, each by its id or its key; a role that is unknown or built in is refused.
fn ids_of(a: &Access, roles: &[String]) -> ApiResult<Vec<String>> {
    let mut ids = vec![];
    for r in roles {
        match a.role(r) {
            None => {
                return Err(ApiError::invalid_payload(format!(
                    "Role \"{r}\" doesn't exist.",
                    r = told(r)
                )))
            }
            Some(role) if role.built_in() => {
                return Err(ApiError::invalid_payload(format!(
                    "\"{r}\" is given automatically and can't be assigned.",
                    r = told(r)
                )))
            }
            Some(role) => ids.push(role.id.clone()),
        }
    }
    Ok(ids)
}

/// Refuse a change by `acc` of the account of the person `id`, who holds `roles` (issue #1093): when one of them is an administrator
/// role, only an administrator may make it. The answer goes to the write, which is refused when the person holds other roles by then
/// (issue #1122); a change by an administrator, or of one's own account, does not depend on them. Every service function that changes the account of a person for a caller with the
/// `headla:users` right calls this before it writes (`crates/arch/tests/account_checks.rs`).
pub(crate) fn check_account(
    a: &Access,
    acc: &Caller,
    (id, roles): (&str, &[String]),
) -> ApiResult<Checked> {
    if acc.superuser {
        return Ok(Checked::AnyRoles);
    }
    if a.any_superuser(roles) {
        return Err(ApiError::ForbiddenBecause(
            "Only an administrator can change the account of an administrator.".into(),
        ));
    }
    if acc.user.as_deref() == Some(id) {
        return Ok(Checked::AnyRoles);
    }
    Ok(Checked::Roles(roles.to_vec()))
}

/// Refuse a change by `acc` of what another person who holds `roles` signs in with (issue #1114): it needs the right to every one of
/// these roles, because the caller could sign in as that person afterwards. Every service function that sets a new address or password,
/// sends an invite again or turns two-factor sign-in off for somebody else calls this before it writes, after [`check_account`], which
/// answers for an administrator (`crates/arch/tests/account_checks.rs`). The refusal names both ways to the right (issue #1193).
pub(crate) fn check_sign_in(a: &Access, acc: &Caller, roles: &[String]) -> ApiResult<()> {
    let Some(role) = first_without_right(a, acc, roles)? else {
        return Ok(());
    };
    Err(ApiError::ForbiddenBecause(format!(
        "You can't change what a person with the role \"{}\" signs in with, because you neither hold that role yourself nor have the right to change roles.",
        told(&role.name)
    )))
}

/// Whether the change `p` touches what the person `old` signs in with: a new password, or another address than the person has now.
/// Only the request is read, so a value that breaks a rule (a weak password, a malformed address) counts too, and who may make the
/// change is decided before the values are checked (issue #1129).
pub(super) fn touches_sign_in(old: &User, p: &UserPatch) -> bool {
    let new_address = |email: &String| normalize_email(email).ok().as_ref() != Some(&old.email);
    p.password.is_some() || p.email.as_ref().is_some_and(new_address)
}

/// Whether the change `p` touches the account of `old`: what the person signs in with ([`touches_sign_in`]), or another status than
/// the person has now, an unknown one included. A new name does not touch the account; a new role set does, which
/// [`touches_roles`] answers.
pub(super) fn touches_account(old: &User, p: &UserPatch) -> bool {
    touches_sign_in(old, p)
        || p.status
            .as_ref()
            .is_some_and(|status| *status != old.status)
}

/// Whether the change `p` names other roles than the ones the person has now (`present`, ids), each by its id or its key. A role that
/// does not exist or can't be given counts too and is not refused here, so who may make the change is decided before the roles are
/// checked (issue #1232). The same roles in another order, or one named twice, are no change (issue #1106).
pub(super) fn touches_roles(a: &Access, present: &[String], p: &UserPatch) -> bool {
    let id = |name: &String| a.role(name).map_or(name, |role| &role.id).clone();
    p.roles
        .as_ref()
        .is_some_and(|roles| !same(present, &roles.iter().map(id).collect::<Vec<_>>()))
}

/// The field of the change `p` that only a person with the right to change people may change, when it names other roles than `present`
/// or another status than `old` has; None when it leaves both as they are. Such a field was left out without a word before issue #2033.
pub(super) fn managed_change(
    a: &Access,
    (old, present): (&User, &[String]),
    p: &UserPatch,
) -> Option<&'static str> {
    if touches_roles(a, present, p) {
        return Some("roles");
    }
    let status = p.status.as_ref().is_some_and(|s| *s != old.status);
    status.then_some("status")
}

/// `audit` of a new person, with the roles the person starts with after it.
pub(super) fn joined(mut audit: Audit, roles: &[String]) -> Audit {
    audit.after = Some(json!({ "roles": roles }));
    audit
}

/// `audit` of a removed person, with the roles the person had before it.
pub(super) fn left(mut audit: Audit, roles: &[String]) -> Audit {
    audit.before = Some(json!({ "roles": roles }));
    audit
}

/// `audit` of a change of a person, with the roles before and after it when the change gives or takes a role; as it is when the
/// change leaves the roles alone (`after` None, or the same roles in another order).
pub(super) fn changed(mut audit: Audit, before: &[String], after: Option<&[String]>) -> Audit {
    let Some(after) = after else { return audit };
    if !same(before, after) {
        audit.before = Some(json!({ "roles": before }));
        audit.after = Some(json!({ "roles": after }));
    }
    audit
}

/// Whether two role lists hold the same roles (in any order, a role named twice counts once).
pub(super) fn same(before: &[String], after: &[String]) -> bool {
    let sorted = |list: &[String]| {
        let mut v = list.to_vec();
        v.sort();
        v.dedup();
        v
    };
    sorted(before) == sorted(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::{Snapshot, AUTHENTICATED_ROLE};

    fn audit() -> Audit {
        Audit::new(&Caller::system(None), "update", "users", "u1")
    }

    fn list(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_change_of_the_roles_keeps_both_lists_and_any_other_change_keeps_none() {
        let given = changed(audit(), &list(&["r1"]), Some(&list(&["r1", "r2"])));
        assert_eq!(given.before, Some(json!({ "roles": ["r1"] })));
        assert_eq!(given.after, Some(json!({ "roles": ["r1", "r2"] })));
        let reordered = changed(audit(), &list(&["r1", "r2"]), Some(&list(&["r2", "r1"])));
        assert_eq!((reordered.before, reordered.after), (None, None));
        let untouched = changed(audit(), &list(&["r1"]), None);
        assert_eq!((untouched.before, untouched.after), (None, None));
    }

    /// Issue #1122. The tests of `administrator_account_tests.rs` go through the services, whose answer does not say which roles a
    /// write is held to.
    #[tokio::test]
    async fn a_change_is_held_to_the_roles_unless_an_administrator_or_the_person_makes_it() {
        let access = Access::build(Snapshot::default())
            .await
            .expect("the access");
        let held = list(&["r1", "r2"]);
        let check = |who: &Caller| check_account(&access, who, ("u1", &held));
        let named = |id: &str| Caller {
            user: Some(id.into()),
            ..Caller::anon()
        };
        assert_eq!(check(&named("u2")), Ok(Checked::Roles(held.clone())));
        assert_eq!(check(&Caller::anon()), Ok(Checked::Roles(held.clone())));
        assert_eq!(check(&named("u1")), Ok(Checked::AnyRoles));
        assert_eq!(check(&Caller::system(None)), Ok(Checked::AnyRoles));
    }

    // The closest tests are those of `role_rights_tests.rs` and `sign_in_rights_tests.rs`, whose files are near the 300-line limit.
    #[tokio::test]
    async fn a_refusal_cuts_the_name_of_a_role() {
        let named = |id: &str, superuser| Role {
            name: "é".repeat(1000),
            ..crate::testing::role(id, superuser)
        };
        let access = Access::build(Snapshot {
            roles: vec![
                named("admin", true),
                named("lead", false),
                named(AUTHENTICATED_ROLE, false),
            ],
            ..Default::default()
        })
        .await
        .expect("the access");
        let role = format!("the role \"{}…\"", "é".repeat(64));
        let because = |why: String| Err(ApiError::ForbiddenBecause(why));
        let give = |id: &str| check_roles(&access, &Caller::anon(), &[], &list(&[id])).map(|_| ());
        let only = format!("Only an administrator can give someone {role} or take it away.");
        assert_eq!(give("admin"), because(only));
        let either = "nor have the right to change roles.";
        let held = format!("You can't give someone {role} or take it away, because you neither hold it yourself {either}");
        assert_eq!(give("lead"), because(held));
        let built_in = give(AUTHENTICATED_ROLE).map_err(|e| e.to_string());
        assert!(built_in.is_err_and(|e| e.contains("is given automatically")));
        let sign_in = format!("You can't change what a person with {role} signs in with, because you neither hold that role yourself {either}");
        let changed = check_sign_in(&access, &Caller::anon(), &list(&["lead"]));
        assert_eq!(changed, because(sign_in));
    }

    #[test]
    fn a_new_person_has_roles_after_and_a_removed_one_before() {
        assert_eq!(
            joined(audit(), &list(&["r1"])).after,
            Some(json!({ "roles": ["r1"] }))
        );
        assert_eq!(
            left(audit(), &list(&["r1"])).before,
            Some(json!({ "roles": ["r1"] }))
        );
    }
}
