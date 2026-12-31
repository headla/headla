//! Which fields of a person a user manager may send (issue #1141): the column lists of their grants on `headla:users`.
//!
//! The closest tests are those of `role_rights_tests.rs`: its managers hold whole grants and it is about which role may be given, so
//! no request there is refused for its field; it has 265 lines, and these need grants with lists.

use super::*;
use crate::testing::{actions, grant, role, services, user, Fakes};
use crate::Services;

pub(super) const PEOPLE: &str = "headla:users";
/// What the help desk of the issue may change.
pub(super) const HELP_DESK: &[&str] = &["first_name", "last_name", "status"];

/// An allow of `privilege` on people for `role`, limited to `columns` (none: every field).
pub(super) fn allow(role: &str, privilege: &str, columns: Option<&[&str]>) -> Grant {
    let mut g = grant(role, PEOPLE, privilege, "allow");
    g.columns = columns.map(list);
    g
}

pub(super) fn list(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// A project with `grants`, the manager `m` (roles `desk`, `second` and `editor`) and the editor `w`.
pub(super) fn project(grants: Vec<Grant>) -> (Services, Fakes) {
    let plain = ["desk", "second", "editor"];
    let mut roles = plain.map(|r| role(r, false)).to_vec();
    roles.push(role("admin", true));
    let (s, f) = services(Snapshot {
        roles,
        grants,
        user_roles: plain
            .map(|r| UserRole {
                user_id: "m".into(),
                role_id: r.into(),
            })
            .to_vec(),
        ..Default::default()
    });
    f.users.add(user("a", "a@example.com"), &["admin"]);
    f.users.add(user("m", "m@example.com"), &plain);
    f.users.add(user("w", "w@example.com"), &["editor"]);
    (s, f)
}

pub(super) fn manager() -> Caller {
    Caller {
        user: Some("m".into()),
        roles: list(&["desk", "second", "editor", AUTHENTICATED_ROLE]),
        ..Caller::anon()
    }
}

/// A change of the one field `field`.
pub(super) fn change_of(field: &str) -> UserPatch {
    let mut p = UserPatch::default();
    match field {
        "email" => p.email = Some("new@example.com".into()),
        "first_name" => p.first_name = Some("Wim".into()),
        "last_name" => p.last_name = Some("Wever".into()),
        "roles" => p.roles = Some(list(&["editor", "desk"])),
        "status" => p.status = Some("suspended".into()),
        "password" => p.password = Some("another long password 7".into()),
        other => panic!("say here how the field {other} is changed"),
    }
    p
}

/// A change of every field.
pub(super) fn change_of_all() -> UserPatch {
    UserPatch {
        email: change_of("email").email,
        first_name: change_of("first_name").first_name,
        last_name: change_of("last_name").last_name,
        roles: change_of("roles").roles,
        status: change_of("status").status,
        password: change_of("password").password,
    }
}

/// The fields a grant on people can name.
pub(super) fn declared() -> Vec<&'static str> {
    resources::find(PEOPLE)
        .map(|r| r.columns_for("update").to_vec())
        .unwrap_or_default()
}

/// The refusal that names `field`.
pub(super) fn refused<T>(field: &str) -> Result<T, ApiError> {
    Err(ApiError::ForbiddenBecause(format!(
        "You don't have permission to use field \"{field}\" in \"headla:users\"."
    )))
}

/// The person `id` as stored: address, names, status, roles and the hash of the password.
pub(super) async fn stored(s: &Services, id: &str) -> [String; 6] {
    let u = s.users.find(id).await.unwrap();
    let roles = u.roles.join(" ");
    let u = u.user;
    [
        u.email,
        u.first_name,
        u.last_name,
        u.status,
        roles,
        u.password_hash,
    ]
}

/// The manager changes the person `id`: the answer without the session.
pub(super) async fn update(s: &Services, id: &str, p: &UserPatch) -> Result<(), ApiError> {
    s.users.update(id, p, &manager()).await.map(|_| ())
}

#[test]
fn a_change_of_a_person_sends_exactly_the_declared_fields() {
    let sorted = |mut names: Vec<&'static str>| {
        names.sort_unstable();
        names
    };
    assert_eq!(sorted(change_of_all().fields(false)), sorted(declared()));
}

#[tokio::test]
async fn a_limited_manager_changes_an_allowed_field() {
    let (s, _f) = project(vec![allow("desk", "update", Some(HELP_DESK))]);
    let hash = stored(&s, "w").await[5].clone();
    let p = UserPatch {
        first_name: Some("Wim".into()),
        last_name: Some("Wever".into()),
        status: Some("suspended".into()),
        ..Default::default()
    };
    assert_eq!(update(&s, "w", &p).await, Ok(()));
    let want = [
        "w@example.com",
        "Wim",
        "Wever",
        "suspended",
        "editor",
        &hash,
    ];
    assert_eq!(stored(&s, "w").await, want);
}

#[tokio::test]
async fn a_limited_manager_is_refused_a_field_outside_the_list() {
    assert_eq!(declared().len(), 6);
    for field in declared() {
        let others: Vec<&str> = declared().into_iter().filter(|f| *f != field).collect();
        let (s, f) = project(vec![allow("desk", "update", Some(&others))]);
        let before = stored(&s, "w").await;
        // Alone, and beside every field the list names: one field outside it refuses the whole request.
        for p in [change_of(field), change_of_all()] {
            assert_eq!(update(&s, "w", &p).await, refused(field), "{field}");
        }
        assert_eq!(stored(&s, "w").await, before, "{field}: nothing changes");
        assert_eq!(actions(&f.log), Vec::<String>::new(), "{field}");
        let (s, _f) = project(vec![allow("desk", "update", Some(&[field]))]);
        assert_eq!(update(&s, "w", &change_of(field)).await, Ok(()), "{field}");
    }
}

#[tokio::test]
async fn a_limited_manager_cannot_change_roles() {
    let (s, _f) = project(vec![allow("desk", "update", Some(HELP_DESK))]);
    for roles in [&["editor", "desk"][..], &[], &["editor"]] {
        let p = UserPatch {
            roles: Some(list(roles)),
            ..change_of("first_name")
        };
        assert_eq!(update(&s, "w", &p).await, refused("roles"), "{roles:?}");
    }
    let after = stored(&s, "w").await;
    assert_eq!((after[1].as_str(), after[4].as_str()), ("", "editor"));
}

#[tokio::test]
async fn a_limited_manager_cannot_set_a_password() {
    let (s, _f) = project(vec![allow("desk", "update", Some(HELP_DESK))]);
    let before = stored(&s, "w").await;
    // A password that breaks the rules too: the refusal comes before the value is looked at.
    for password in ["another long password 7", "short"] {
        let p = UserPatch {
            password: Some(password.into()),
            ..Default::default()
        };
        assert_eq!(update(&s, "w", &p).await, refused("password"));
    }
    assert_eq!(stored(&s, "w").await, before);
}

#[tokio::test]
async fn two_grants_join_their_lists() {
    let (s, _f) = project(vec![
        allow("desk", "update", Some(&["first_name"])),
        allow("second", "update", Some(&["last_name"])),
    ]);
    let names = UserPatch {
        last_name: change_of("last_name").last_name,
        ..change_of("first_name")
    };
    assert_eq!(update(&s, "w", &names).await, Ok(()));
    assert_eq!(stored(&s, "w").await[1..3], ["Wim", "Wever"]);
    let status = change_of("status");
    assert_eq!(update(&s, "w", &status).await, refused("status"));
}

#[tokio::test]
async fn changing_your_own_name_and_email_is_not_affected() {
    let (s, _f) = project(vec![allow("desk", "update", Some(&["status"]))]);
    let names = UserPatch {
        last_name: change_of("last_name").last_name,
        email: Some("M@Example.com".into()),
        ..change_of("first_name")
    };
    assert_eq!(update(&s, "m", &names).await, Ok(()));
    assert_eq!(
        stored(&s, "m").await[..3],
        ["m@example.com", "Wim", "Wever"]
    );
    // A new address and password of one's own are changed on the account page, whatever the list says.
    for field in ["email", "password"] {
        let answer = update(&s, "m", &change_of(field)).await;
        let text = answer.map_err(|e| e.to_string()).unwrap_err();
        assert!(text.contains("account page"), "{field}: {text}");
    }
    // The same names of somebody else need the list.
    assert_eq!(update(&s, "w", &names).await, refused("email"));
}

#[tokio::test]
async fn a_limited_manager_cannot_change_their_own_roles() {
    // Without any grant the answer is the same (issue #2033): it was a success that left the roles and the status as they were.
    for grants in [vec![allow("desk", "update", Some(&["first_name"]))], vec![]] {
        let (s, f) = project(grants);
        for field in ["roles", "status"] {
            let p = UserPatch {
                first_name: Some("Mia".into()),
                ..change_of(field)
            };
            assert_eq!(update(&s, "m", &p).await, refused(field), "{field}");
        }
        let after = stored(&s, "m").await;
        let want = ["", "", "active", "desk second editor"];
        assert_eq!(after[1..5], want, "nothing of the request is applied");
        assert_eq!(actions(&f.log), Vec::<String>::new());
    }
}

/// Issue #2033. Closest test: `a_limited_manager_cannot_change_their_own_roles`, where every request is refused.
#[tokio::test]
async fn a_person_without_a_grant_may_send_their_own_roles_and_status_as_they_are() {
    let (s, _f) = project(vec![]);
    let p = UserPatch {
        roles: Some(list(&["editor", "desk", "second", "desk"])),
        status: Some("active".into()),
        ..change_of("first_name")
    };
    assert_eq!(update(&s, "m", &p).await, Ok(()));
    let want = ["Wim", "", "active", "desk second editor"];
    assert_eq!(stored(&s, "m").await[1..5], want);
}
