//! Which fields of a new person a user manager may send, and what a grant with a list does not reach (issue #1141).
//!
//! The closest tests are those of `field_rules_tests.rs`, whose project these use: they are about a change of a person who exists, and
//! that file would pass 300 lines with these.

use super::field_rules_tests::*;
use super::*;
use crate::auth::Proof;
use crate::testing::{actions, grant};

/// A new person with a password, and with the names and roles given.
fn made(first: &str, last: &str, roles: &[&str]) -> NewUser {
    NewUser {
        email: "made@example.com".into(),
        password: "long enough pass".into(),
        first_name: first.into(),
        last_name: last.into(),
        roles: list(roles),
    }
}

/// The same person, invited.
fn invited(n: NewUser) -> Invite {
    Invite {
        email: format!("invited-{}", n.email),
        first_name: n.first_name,
        last_name: n.last_name,
        roles: n.roles,
    }
}

#[tokio::test]
async fn create_and_invite_follow_the_create_list() {
    // The list for changing people says nothing about adding them.
    let all_but_email = ["password", "first_name", "last_name", "roles"];
    for (columns, new, on_create, on_invite) in [
        // What is left empty is not sent.
        (&["email", "password"][..], made("", "", &[]), None, None),
        (&["email"], made("", "", &[]), Some("password"), None),
        (
            &all_but_email,
            made("", "", &[]),
            Some("email"),
            Some("email"),
        ),
        (
            &["email", "password", "last_name", "roles"],
            made("Ann", "", &[]),
            Some("first_name"),
            Some("first_name"),
        ),
        (
            &["email", "password", "first_name", "roles"],
            made("Ann", "Berg", &[]),
            Some("last_name"),
            Some("last_name"),
        ),
        (
            &["email", "password", "first_name", "last_name"],
            made("Ann", "Berg", &["editor"]),
            Some("roles"),
            Some("roles"),
        ),
    ] {
        let (s, f) = project(vec![
            allow("desk", "insert", Some(columns)),
            allow("desk", "update", None),
        ]);
        let want = |field: Option<&str>| field.map_or(Ok(()), refused);
        let invite = invited(made(&new.first_name, &new.last_name, &[]));
        let invite = Invite {
            roles: new.roles.clone(),
            ..invite
        };
        let created = s.users.create(new, &manager()).await.map(|_| ());
        assert_eq!(created, want(on_create), "create with {columns:?}");
        let sent = s.users.invite(invite, &manager()).await.map(|_| ());
        assert_eq!(sent, want(on_invite), "invite with {columns:?}");
        let made = [on_create, on_invite]
            .iter()
            .filter(|r| r.is_none())
            .count();
        assert_eq!(
            actions(&f.log).len(),
            made,
            "{columns:?}: {:?}",
            actions(&f.log)
        );
    }
}

#[tokio::test]
async fn a_manager_without_a_list_writes_every_field_as_before() {
    let (s, _f) = project(vec![
        allow("desk", "update", None),
        allow("desk", "insert", None),
        // A limited grant beside the whole one takes nothing away.
        allow("second", "update", Some(&["first_name"])),
    ]);
    let hash = stored(&s, "w").await[5].clone();
    assert_eq!(update(&s, "w", &change_of_all()).await, Ok(()));
    let after = stored(&s, "w").await;
    let want = [
        "new@example.com",
        "Wim",
        "Wever",
        "suspended",
        "editor desk",
    ];
    assert_eq!(after[..5], want);
    assert_ne!(after[5], hash, "a new password");
    let new = made("Ann", "Berg", &["editor"]);
    assert!(s.users.create(new, &manager()).await.is_ok());
    let invite = invited(made("Ann", "Berg", &["editor"]));
    assert!(s.users.invite(invite, &manager()).await.is_ok());
}

#[tokio::test]
async fn a_deny_refuses_the_whole_call() {
    let (s, f) = project(vec![
        allow("desk", "update", Some(HELP_DESK)),
        allow("desk", "insert", Some(&["email", "password"])),
        grant("second", PEOPLE, "update", "deny"),
        grant("second", PEOPLE, "insert", "deny"),
    ]);
    let answer = update(&s, "w", &change_of("first_name")).await;
    assert_eq!(answer, Err(ApiError::Forbidden));
    let created = s.users.create(made("", "", &[]), &manager()).await;
    assert_eq!(created, Err(ApiError::Forbidden));
    let sent = s.users.invite(invited(made("", "", &[])), &manager()).await;
    assert_eq!(sent, Err(ApiError::Forbidden));
    assert_eq!(actions(&f.log), Vec::<String>::new());
}

/// Closest test: `a_change_of_a_person_sends_exactly_the_declared_fields`, which passes when a new member is missing from `fields` and from the
/// resource list alike (issue #1257). Each struct is taken apart whole, so a member without a name there does not compile.
#[test]
fn no_member_of_a_request_can_be_left_out_of_the_field_list() {
    let code: Vec<&str> = include_str!("fields.rs")
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect();
    for name in ["UserPatch", "NewUser", "Invite"] {
        let whole = format!("let {name} {{");
        assert!(code.iter().any(|l| l.contains(&whole)), "{name}");
    }
    let rest: Vec<&&str> = code.iter().filter(|l| l.contains("..")).collect();
    assert_eq!(rest, Vec::<&&str>::new(), "a rest pattern hides a member");
}

/// What the area guards beside its declared fields asks for the whole grant, as for the settings (issue #1140): a list can't name it.
#[tokio::test]
async fn a_limited_manager_reaches_nothing_beside_the_fields() {
    let every = declared();
    let (s, f) = project(vec![
        allow("desk", "update", Some(&every)),
        allow("desk", "select", None),
    ]);
    let limited: Result<(), ApiError> = Err(ApiError::ForbiddenBecause(
        "Your permission on \"headla:users\" is limited to some fields, and this is not one of them."
            .into(),
    ));
    let (m, proof) = (manager(), Proof::default());
    assert_eq!(s.users.unlock("w", &m).await, limited);
    assert_eq!(s.users.resend_invite("w", &m).await, limited);
    assert_eq!(s.two_factor.reset("w", (&m, proof)).await, limited);
    let ended = s.sessions.end_all("w", (&m, Proof::default())).await;
    assert_eq!(ended.map(|_| ()), limited);
    assert_eq!(actions(&f.log), Vec::<String>::new());
    let read = s.sessions.list_for("w", &m).await.map(|l| l.len());
    assert_eq!(read, Ok(0), "reading asks for `select` only");
}
