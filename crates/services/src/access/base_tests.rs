//! The base of a role through the role service (issue #1198).
//!
//! The closest tests are `the_administrator_role_always_may_use_the_admin_and_any_other_role_may_be_switched` and
//! `a_new_role_gets_a_random_uuid_version_4_id` in `roles_tests.rs`, which change and make a role. They cannot be extended: that file is
//! at the 300-line limit, and these look at what is saved for the base.

use crate::access::{NewRole, RolePatch};
use crate::testing::{grant, holds, member, role, services, Fakes};
use crate::Services;
use headla_core::*;

/// `lead` and `deputy` are based on `crew`; the members of `maker` may make roles and those of `keeper` may make and change them.
fn project() -> (Services, Fakes) {
    let based = |id: &str| Role {
        based_on: Some("crew".into()),
        ..role(id, false)
    };
    let roles = |who, privilege| grant(who, "headla:roles", privilege, "allow");
    services(Snapshot {
        roles: vec![
            role("crew", false),
            based("lead"),
            based("deputy"),
            role("maker", false),
            role("keeper", false),
        ],
        grants: vec![
            roles("maker", "insert"),
            roles("keeper", "insert"),
            roles("keeper", "update"),
        ],
        user_roles: ["maker", "keeper"].map(holds).to_vec(),
        ..Default::default()
    })
}

fn rebase(to: Option<&str>) -> RolePatch {
    RolePatch {
        based_on: Some(to.map(String::from)),
        ..Default::default()
    }
}

/// The last log entry leaves the values to the repository, which reads the base before in the transaction of the save (issue #1387,
/// `crates/db/tests/role_list.rs`); a base from the cached roles could be an old one.
fn leaves_the_values(f: &Fakes) {
    let log = f.log.lock().unwrap();
    let entry = log.last().expect("an entry");
    assert_eq!((&entry.before, &entry.after), (&None, &None));
}

/// What the last change of a role says about the base.
fn changed(f: &Fakes) -> Option<Option<String>> {
    leaves_the_values(f);
    let changes = f.roles.changes.lock().unwrap();
    changes.last().expect("a change").based_on.clone()
}

/// The base of the last new role.
fn made(f: &Fakes) -> Option<String> {
    leaves_the_values(f);
    let written = f.roles.written.lock().unwrap();
    written.last().expect("a new role").based_on.clone()
}

#[tokio::test]
async fn a_changed_base_is_saved_and_logged_and_any_other_change_leaves_the_stored_one() {
    let (s, f) = project();
    let sys = Caller::system(None);
    let update = |id: &'static str, p: RolePatch| {
        let (s, sys) = (&s, &sys);
        async move { s.roles.update(id, &p, sys).await }
    };
    let to = |id: &str| Some(Some(id.to_string()));
    assert_eq!(update("lead", rebase(Some("maker"))).await, Ok(()));
    assert_eq!(changed(&f), to("maker"));
    assert_eq!(update("lead", rebase(None)).await, Ok(()));
    assert_eq!(changed(&f), Some(None));
    assert_eq!(update("crew", rebase(Some("maker"))).await, Ok(()));
    assert_eq!(changed(&f), to("maker"));
    assert_eq!(update("lead", rebase(Some("crew"))).await, Ok(()));
    assert_eq!(changed(&f), to("crew"), "the same base");
    let words = RolePatch {
        description: Some("x".into()),
        ..Default::default()
    };
    assert_eq!(update("lead", words).await, Ok(()));
    assert_eq!(changed(&f), None);
    // A refused base saves nothing.
    let refused = update("crew", rebase(Some("lead"))).await;
    assert!(matches!(&refused, Err(ApiError::Invalid(e)) if e[0].field == "based_on"));
    assert_eq!(f.roles.changes.lock().unwrap().len(), 5);
}

#[tokio::test]
async fn a_new_role_with_a_base_needs_the_right_to_change_roles() {
    let (s, f) = project();
    let make = |who: &'static str, based_on: Option<&str>| {
        let new = NewRole {
            name: format!("Of {who}"),
            description: "d".into(),
            admin_access: false,
            based_on: based_on.map(String::from),
            ip_allow: vec![],
        };
        let s = &s;
        async move { s.roles.create_with(&new, &member(who)).await }
    };
    let refused = make("maker", Some("crew")).await;
    assert!(matches!(refused, Err(ApiError::Forbidden)), "{refused:?}");
    assert!(f.roles.written.lock().unwrap().is_empty());
    assert_eq!(make("maker", None).await.map(|_| ()), Ok(()));
    assert_eq!(made(&f), None);
    assert!(make("keeper", Some("crew")).await.is_ok());
    assert_eq!(made(&f), Some("crew".into()));
    let written = f.roles.written.lock().unwrap();
    let new = written.last().expect("a role");
    let kept = (
        new.name.as_str(),
        new.description.as_str(),
        new.admin_access,
    );
    assert_eq!(kept, ("Of keeper", "d", false));
}

#[tokio::test]
async fn a_base_is_not_deleted_and_the_refusal_names_the_roles_based_on_it() {
    let (s, f) = project();
    let sys = Caller::system(None);
    let refused = s.roles.delete("crew", &sys).await.map(|_| ());
    let said = "This role can't be deleted: other roles are based on it (\"lead\", \"deputy\").";
    assert_eq!(refused, Err(ApiError::conflict(said)));
    assert!(f.log.lock().unwrap().is_empty(), "nothing is deleted");
    assert!(s.roles.delete("lead", &sys).await.is_ok());
    // A long name is cut (issue #1794).
    let long = Role {
        name: "é".repeat(1000),
        based_on: Some("crew".into()),
        ..role("lead", false)
    };
    let (s, _f) = services(Snapshot {
        roles: vec![role("crew", false), long],
        ..Default::default()
    });
    let refused = s.roles.delete("crew", &sys).await.map(|_| ());
    let name = "é".repeat(64);
    let said = format!("This role can't be deleted: other roles are based on it (\"{name}…\").");
    assert_eq!(refused, Err(ApiError::conflict(said)));
}
