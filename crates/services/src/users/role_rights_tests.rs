//! Who may give a role and take one away (issue #1092): an administrator every role; anyone else who changes people a role they hold,
//! or, with the right to change roles, every role but the Administrator role.
//!
//! The closest tests are those of `users_tests.rs`: `the_last_superuser_stays` and `people_may_only_change_themselves` change roles
//! as the system or as a person who does not manage users, so neither has a user manager; these need one, with their own roles.

use super::*;
use crate::testing::{actions, grant, role, services, user, Fakes};
use crate::Services;

/// The refusal that names the Administrator role.
const ONLY_ADMINISTRATORS: &str =
    "Only an administrator can give someone the role \"admin\" or take it away.";

/// The refusal of the role `name`, which the caller does not hold: it names both ways to the right to it (issue #1193).
fn not_held(name: &str) -> ApiError {
    ApiError::ForbiddenBecause(format!(
        "You can't give someone the role \"{name}\" or take it away, because you neither hold it yourself nor have the right to change roles."
    ))
}

/// A project with the manager `m` (roles `people` and `editor`), the manager `r` who also changes roles (role `lead`), the
/// administrators `a` and `b`, the author `w` and the editor `d` who also has the role `blocked`, which holds a deny.
pub(super) fn project() -> (Services, Fakes) {
    let member = |user: &str, role: &str| UserRole {
        user_id: user.into(),
        role_id: role.into(),
    };
    let plain = ["editor", "author", "blocked", "people", "lead"];
    let (s, f) = services(Snapshot {
        roles: std::iter::once(role("admin", true))
            .chain(plain.map(|r| role(r, false)))
            .collect(),
        grants: vec![
            grant("people", "headla:users", "insert", "allow"),
            grant("people", "headla:users", "update", "allow"),
            grant("lead", "headla:users", "insert", "allow"),
            grant("lead", "headla:users", "update", "allow"),
            grant("lead", "headla:roles", "update", "allow"),
            grant("blocked", "headla:tokens", "insert", "deny"),
        ],
        user_roles: vec![
            member("m", "people"),
            member("m", "editor"),
            member("r", "lead"),
        ],
        ..Default::default()
    });
    for (id, roles) in [
        ("a", &["admin"][..]),
        ("b", &["admin", "author"]),
        ("m", &["people", "editor"]),
        ("r", &["lead"]),
        ("w", &["author"]),
        ("d", &["editor", "blocked"]),
    ] {
        f.users.add(user(id, &format!("{id}@example.com")), roles);
    }
    (s, f)
}

fn person_with(id: &str, roles: &[&str]) -> Caller {
    Caller {
        user: Some(id.into()),
        roles: list(roles),
        ..Caller::anon()
    }
}

/// The user manager: changes people, holds `people` and `editor`, and may not change roles.
fn manager() -> Caller {
    person_with("m", &["people", "editor", AUTHENTICATED_ROLE])
}

/// The user manager who may also change roles.
fn lead() -> Caller {
    person_with("r", &["lead", AUTHENTICATED_ROLE])
}

fn administrator() -> Caller {
    Caller {
        superuser: true,
        ..person_with("a", &["admin", AUTHENTICATED_ROLE])
    }
}

fn list(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|r| r.to_string()).collect()
}

/// `who` gives the person `id` the roles `roles`: the answer, and the roles the person has after it.
async fn set(
    s: &Services,
    who: &Caller,
    id: &str,
    roles: &[&str],
) -> (Result<(), ApiError>, Vec<String>) {
    let patch = UserPatch {
        roles: Some(list(roles)),
        ..Default::default()
    };
    let answer = s.users.update(id, &patch, who).await.map(|_| ());
    let held = s.users.find(id).await.map(|u| u.roles).unwrap_or_default();
    (answer, held)
}

fn only_administrators() -> ApiError {
    ApiError::ForbiddenBecause(ONLY_ADMINISTRATORS.into())
}

/// The refusal of any change of an administrator's account, which comes before the roles of the change are read (issue #1232).
fn administrator_account() -> ApiError {
    ApiError::ForbiddenBecause(
        "Only an administrator can change the account of an administrator.".into(),
    )
}

#[tokio::test]
async fn a_user_manager_cannot_give_the_administrator_role() {
    let (s, f) = project();
    let other = set(&s, &manager(), "w", &["author", "admin"]).await;
    assert_eq!(other, (Err(only_administrators()), list(&["author"])));
    let oneself = set(&s, &manager(), "m", &["people", "editor", "admin"]).await;
    assert_eq!(
        oneself,
        (Err(only_administrators()), list(&["people", "editor"]))
    );
    // The key names the same role as the id.
    let by_key = set(&s, &manager(), "w", &["author", ADMINISTRATOR_KEY]).await;
    assert_eq!(by_key, (Err(only_administrators()), list(&["author"])));
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nothing is written");
}

#[tokio::test]
async fn a_user_manager_cannot_take_the_administrator_role_away() {
    let (s, _f) = project();
    // Two administrators, so the rule of the last one does not refuse this.
    let taken = set(&s, &manager(), "b", &["author"]).await;
    assert_eq!(
        taken,
        (Err(administrator_account()), list(&["admin", "author"]))
    );
}

#[tokio::test]
async fn a_user_manager_gives_a_role_they_hold() {
    let (s, _f) = project();
    let given = set(&s, &manager(), "w", &["author", "editor"]).await;
    assert_eq!(given, (Ok(()), list(&["author", "editor"])));
    let taken = set(&s, &manager(), "w", &["author"]).await;
    assert_eq!(taken, (Ok(()), list(&["author"])));
}

#[tokio::test]
async fn a_user_manager_cannot_give_a_role_they_do_not_hold() {
    let (s, _f) = project();
    // `editor` is held and `lead` is not: one role without the right refuses the whole change.
    let given = set(&s, &manager(), "w", &["author", "editor", "lead"]).await;
    assert_eq!(given, (Err(not_held("lead")), list(&["author"])));
}

#[tokio::test]
async fn a_user_manager_who_also_manages_roles_gives_any_role_but_administrator() {
    let (s, _f) = project();
    let given = set(&s, &lead(), "w", &["editor", "people"]).await;
    assert_eq!(given, (Ok(()), list(&["editor", "people"])));
    let admin = set(&s, &lead(), "w", &["editor", "people", "admin"]).await;
    assert_eq!(
        admin,
        (Err(only_administrators()), list(&["editor", "people"]))
    );
    let taken = set(&s, &lead(), "b", &["author"]).await;
    assert_eq!(
        taken,
        (Err(administrator_account()), list(&["admin", "author"]))
    );
}

#[tokio::test]
async fn a_user_manager_cannot_take_away_a_role_they_do_not_hold() {
    let (s, _f) = project();
    // The role holds a deny: without it the person could do more.
    let taken = set(&s, &manager(), "d", &["editor"]).await;
    assert_eq!(
        taken,
        (Err(not_held("blocked")), list(&["editor", "blocked"]))
    );
}

#[tokio::test]
async fn roles_left_unchanged_need_no_right() {
    let (s, _f) = project();
    let rename = UserPatch {
        first_name: Some("Ada".into()),
        ..Default::default()
    };
    assert!(s.users.update("b", &rename, &manager()).await.is_ok());
    // The same roles named in the change, in another order and one of them twice: nothing is given or taken.
    let named = UserPatch {
        roles: Some(list(&["author", ADMINISTRATOR_KEY, "author"])),
        ..rename
    };
    assert!(s.users.update("b", &named, &manager()).await.is_ok());
    // The memberships are not written again (issue #1106): the stored list keeps its own order, with no role twice.
    let after = s
        .users
        .find("b")
        .await
        .map(|u| (u.user.first_name, u.roles));
    assert_eq!(after, Ok(("Ada".to_string(), list(&["admin", "author"]))));
    // A role left as it is beside one that is given: only the given one counts.
    let beside = set(&s, &manager(), "d", &["editor", "blocked", "people"]).await;
    assert_eq!(beside, (Ok(()), list(&["editor", "blocked", "people"])));
}

/// `who` makes a person with the roles `roles` and invites another one: both answers, without the new ids.
async fn both(s: &Services, who: &Caller, name: &str, roles: &[&str]) -> [Result<(), ApiError>; 2] {
    let new = NewUser {
        email: format!("{name}-made@example.com"),
        password: "long enough pass".into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: list(roles),
    };
    let invited = Invite {
        email: format!("{name}-invited@example.com"),
        first_name: String::new(),
        last_name: String::new(),
        roles: list(roles),
    };
    [
        s.users.create(new, who).await.map(|_| ()),
        s.users.invite(invited, who).await.map(|_| ()),
    ]
}

#[tokio::test]
async fn create_and_invite_follow_the_same_rule() {
    let (s, f) = project();
    for (who, role, refusal) in [
        (manager(), "admin", only_administrators()),
        (manager(), "author", not_held("author")),
        (lead(), "admin", only_administrators()),
    ] {
        let answers = both(&s, &who, "refused", &[role]).await;
        assert_eq!(answers, [Err(refusal.clone()), Err(refusal)], "{role}");
    }
    assert_eq!(actions(&f.log), Vec::<String>::new(), "nobody is made");
    assert_eq!(f.outbox.queued().len(), 0, "and nobody gets an email");
    for (who, name, role) in [
        (manager(), "held", "editor"),
        (lead(), "any", "author"),
        (administrator(), "admin", "admin"),
    ] {
        assert_eq!(both(&s, &who, name, &[role]).await, [Ok(()), Ok(())]);
    }
    assert_eq!(
        both(&s, &manager(), "none", &[]).await,
        [Ok(()), Ok(())],
        "no role needs no right to one"
    );
}

#[tokio::test]
async fn an_administrator_gives_and_takes_every_role() {
    let (s, _f) = project();
    let every = ["admin", "editor", "author", "blocked", "people", "lead"];
    let given = set(&s, &administrator(), "w", &every).await;
    assert_eq!(given, (Ok(()), list(&every)));
    let taken = set(&s, &administrator(), "w", &[]).await;
    assert_eq!(taken, (Ok(()), vec![]));
}
