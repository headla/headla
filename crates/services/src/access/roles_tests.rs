//! Tests of the role service: roles and their members, grants, row policies and the last superuser.

use crate::testing::{actions, collection, grant, role, services};
use headla_core::*;
use serde_json::json;

#[path = "roles_address_tests.rs"]
mod address;
#[path = "roles_person_tests.rs"]
mod person;

fn snap() -> Snapshot {
    Snapshot {
        collections: vec![collection(
            "articles",
            vec![Field::new("status", FieldType::String)],
        )],
        roles: vec![
            role(ANON_ROLE, false),
            role("admin", true),
            role("editor", false),
        ],
        grants: vec![grant("editor", "articles", "select", "allow")],
        ..Default::default()
    }
}

fn member(user: &str, role: &str) -> UserRole {
    UserRole {
        user_id: user.into(),
        role_id: role.into(),
    }
}

#[tokio::test]
async fn grants_are_checked_logged_and_resynced() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let bad = s
        .roles
        .set_grant("editor", "articles", "delete", Some("maybe"), None, &sys)
        .await;
    assert!(matches!(bad, Err(ApiError::InvalidPayload(_))));
    let ok = s
        .roles
        .set_grant("editor", "articles", "delete", Some("deny"), None, &sys)
        .await;
    assert_eq!(ok.ok(), Some(Some(1)));
    assert_eq!(
        actions(&f.log),
        vec!["update grants editor:articles:delete"]
    );
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(1));
    let editor = Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    };
    let mine = s.roles.grants(&editor).await.map(|g| g.len()).ok();
    assert_eq!(mine, Some(1));
    let refused = s
        .roles
        .set_grant("editor", "articles", "update", Some("allow"), None, &editor)
        .await;
    assert!(matches!(refused, Err(ApiError::Forbidden)));
}

/// Issue #1128: the member of a role based on the editor lists the editor's grants too, never the other way round.
/// Closest existing test: `grants_are_checked_logged_and_resynced`. No role of its project has a base, and with a second project
/// it would be longer than a function may be.
#[tokio::test]
async fn a_member_of_a_based_role_lists_the_grants_of_the_base_too() {
    let mut snap = snap();
    let mut lead = role("lead", false);
    lead.based_on = Some("editor".into());
    snap.roles.push(lead);
    snap.grants
        .push(grant("lead", "articles", "update", "allow"));
    snap.user_roles = ["lead", "editor"].map(|id| member(id, id)).to_vec();
    let (s, _f) = services(snap);
    let Ok(access) = s.ctx.access().await else {
        panic!("no permissions")
    };
    for (person, expected) in [("lead", vec!["editor", "lead"]), ("editor", vec!["editor"])] {
        let who = access.caller_for(person);
        let listed = s.roles.grants(&who).await.unwrap_or_default();
        let mut of: Vec<_> = listed.iter().map(|g| g.role_id.as_str()).collect();
        of.sort_unstable();
        assert_eq!(of, expected, "{person}");
    }
}

#[tokio::test]
async fn built_in_roles_and_row_policies() {
    let (s, _f) = services(snap());
    let sys = Caller::system(None);
    assert!(s.roles.delete(ANON_ROLE, &sys).await.is_err());
    let up = super::RolePatch {
        key: Some("visitors".into()),
        ..Default::default()
    };
    assert!(s.roles.update(ANON_ROLE, &up, &sys).await.is_err());
    // The built-in Administrator role (the superuser) can't be deleted, given another key or lose its key (issue #508).
    assert!(matches!(
        s.roles.delete("admin", &sys).await,
        Err(ApiError::InvalidPayload(_))
    ));
    for key in ["boss", ""] {
        let rekey = super::RolePatch {
            key: Some(key.into()),
            ..Default::default()
        };
        assert!(matches!(
            s.roles.update("admin", &rekey, &sys).await,
            Err(ApiError::InvalidPayload(_))
        ));
    }
    assert!(s.roles.create(" ", "", &sys).await.is_err());
    assert!(matches!(
        s.roles.create("Editor", "", &sys).await,
        Err(ApiError::NotUnique(_))
    ));
    let body = json!({"role": "editor", "collection": "articles", "privilege": "select", "name": "x",
                      "using": {"nope": {"_eq": 1}}});
    assert!(matches!(
        s.roles.save_row_policy(None, &body, &sys).await,
        Err(ApiError::InvalidPayload(_))
    ));
    let good = json!({"role": "editor", "collection": "articles", "privilege": "select", "name": "x",
                      "using": {"status": {"_eq": "published"}}});
    assert_eq!(
        s.roles.save_row_policy(None, &good, &sys).await.ok(),
        Some(1)
    );
    assert!(matches!(
        s.roles.delete_row_policy(7, &sys).await,
        Err(ApiError::Forbidden)
    ));
}

/// Issue #1119. Closest existing test: `built_in_roles_and_row_policies` above, which refuses changes of the Administrator role's key;
/// it is at the 50 lines of a test.
#[tokio::test]
async fn the_administrator_role_always_may_use_the_admin_and_any_other_role_may_be_switched() {
    let (s, _f) = services(snap());
    let sys = Caller::system(None);
    let switch = |on: bool| super::RolePatch {
        admin_access: Some(on),
        ..Default::default()
    };
    let refused = s.roles.update("admin", &switch(false), &sys).await;
    let Err(ApiError::Invalid(errors)) = refused else {
        panic!("not refused: {refused:?}")
    };
    assert_eq!(errors[0].field, "admin_access");
    assert_eq!(s.roles.update("admin", &switch(true), &sys).await, Ok(()));
    for role in ["editor", ANON_ROLE] {
        for on in [false, true] {
            assert_eq!(s.roles.update(role, &switch(on), &sys).await, Ok(()));
        }
    }
}

const REVIEWER_ID: &str = "0190a4f2-7c1e-7b3a-9d2f-5e6a7b8c9d0e";
const OTHER_ID: &str = "0190a4f2-7c1e-7b3a-9d2f-5e6a7b8c9d0f";

/// Closest existing test: `built_in_roles_and_row_policies`. It cannot take the keyed roles: the fake keeps no state, so these checks
/// run on a snapshot that already holds the keys, and the rules of a key (who may have it, what is refused) are the subject here.
#[tokio::test]
async fn a_role_is_found_by_its_key_and_the_key_is_checked_on_every_change() {
    let mut snap = snap();
    snap.roles.push(Role {
        id: REVIEWER_ID.into(),
        key: Some("reviewer".into()),
        name: "Reviewer".into(),
        ..role("x", false)
    });
    snap.roles.push(Role {
        id: OTHER_ID.into(),
        key: Some("taken".into()),
        name: "Taken".into(),
        ..role("y", false)
    });
    let (s, _f) = services(snap);
    let sys = Caller::system(None);
    let found = s.roles.get("reviewer", &sys).await.map(|r| r.role.id);
    assert_eq!(found.ok(), Some(REVIEWER_ID.to_string()));
    let renamed = super::RolePatch {
        key: Some("reviewers".into()),
        ..Default::default()
    };
    assert!(s.roles.update("reviewer", &renamed, &sys).await.is_ok());
    let taken = super::RolePatch {
        key: Some("taken".into()),
        ..Default::default()
    };
    // A taken key names its field (issue #419), so the Roles page shows the message next to the Key box.
    assert!(matches!(
        s.roles.update(REVIEWER_ID, &taken, &sys).await,
        Err(ApiError::Duplicate(f)) if f.field == "key" && f.message.contains("\"taken\" is already used by another role")
    ));
    let malformed = super::RolePatch {
        key: Some("Not A Key".into()),
        ..Default::default()
    };
    assert!(matches!(
        s.roles.update(REVIEWER_ID, &malformed, &sys).await,
        Err(ApiError::Invalid(_))
    ));
    let built_in = super::RolePatch {
        key: Some("visitor".into()),
        ..Default::default()
    };
    assert!(matches!(
        s.roles.update(ANON_ROLE, &built_in, &sys).await,
        Err(ApiError::InvalidPayload(_))
    ));
    let cleared = super::RolePatch {
        key: Some(String::new()),
        ..Default::default()
    };
    assert!(s.roles.update(REVIEWER_ID, &cleared, &sys).await.is_ok());
    assert!(s
        .roles
        .set_grant("reviewer", "articles", "update", Some("allow"), None, &sys)
        .await
        .is_ok());
}

#[tokio::test]
async fn a_new_role_gets_a_random_uuid_version_4_id() {
    let (s, _f) = services(snap());
    let sys = Caller::system(None);
    let id = s.roles.create("Fresh", "", &sys).await.unwrap_or_default();
    let other = s
        .roles
        .create("Fresher", "", &sys)
        .await
        .unwrap_or_default();
    for made in [&id, &other] {
        assert!(is_uuid(made), "{made}");
        assert_eq!(made.as_bytes()[14], b'4', "{made}");
        assert!(b"89ab".contains(&made.as_bytes()[19]), "{made}");
    }
    assert_ne!(id, other);
}

/// Closest existing test: `users_and_roles_are_sorted` in `crates/services/tests/settings.rs` (its Kind column loop). It cannot
/// be extended for this: it needs a live database, and the mutation run that kept the "kind" arm's removal alive did not catch it there.
/// Here the built-in roles have more members and later names, so sorting by members or name would give another order.
#[test]
fn roles_sort_by_kind_built_in_first() {
    let with = |id: &str, name: &str, members: usize| super::RoleWithMembers {
        role: Role {
            name: name.into(),
            description: format!("{} role", 9 - members),
            ..role(id, false)
        },
        members: (0..members).map(|n| format!("user-{n}")).collect(),
        policies: vec![],
    };
    let order = |sort: &[&str]| {
        let mut rows = vec![
            with("custom-b", "Beta", 1),
            with(AUTHENTICATED_ROLE, "Zeta", 3),
            with("custom-a", "Alpha", 0),
            with(ANON_ROLE, "Yak", 2),
        ];
        let sort: Vec<String> = sort.iter().map(|s| s.to_string()).collect();
        sort_by_keys(
            &mut rows,
            &sort,
            &super::members::ROLE_SORT,
            super::RoleWithMembers::sort_key,
        )
        .map(|()| {
            rows.iter()
                .map(|r| r.role.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    assert_eq!(
        order(&["kind", "name"]).ok().as_deref(),
        Some("Yak, Zeta, Alpha, Beta")
    );
    assert_eq!(
        order(&["-kind", "name"]).ok().as_deref(),
        Some("Alpha, Beta, Yak, Zeta")
    );
    assert_eq!(
        order(&["kind", "-name"]).ok().as_deref(),
        Some("Zeta, Yak, Beta, Alpha")
    );
    // The descriptions run against the members, so a sort that ignored them would give the other order.
    assert_eq!(
        order(&["description"]).ok().as_deref(),
        Some("Zeta, Yak, Beta, Alpha")
    );
}
