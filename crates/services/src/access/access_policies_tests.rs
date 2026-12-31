//! Tests of the access policies of the role service (issue #1118), over the fakes. The closest tests are those of `roles_tests.rs`;
//! they set up roles only, and that file is near the 300-line limit. The routes and the database are in
//! `crates/server/tests/access_policies.rs`; the merge gate's mutation run needs the rules tested in this crate too.

use super::AccessPolicyWithRoles;
use crate::testing::{actions, collection, grant, role, services};
use headla_core::*;
use serde_json::json;

fn policy(id: &str, name: &str) -> AccessPolicy {
    AccessPolicy {
        id: id.into(),
        name: name.into(),
        description: "Reads the drafts".into(),
    }
}

fn snap() -> Snapshot {
    Snapshot {
        roles: vec![role(ANON_ROLE, false), role("editor", false)],
        policies: vec![policy("p1", "Reviewing"), policy("p2", "Archiving")],
        ..Default::default()
    }
}

/// Policies as the service answers them while no role has one.
fn unattached(policies: Vec<AccessPolicy>) -> Vec<AccessPolicyWithRoles> {
    let alone = |policy| AccessPolicyWithRoles {
        policy,
        roles: vec![],
    };
    policies.into_iter().map(alone).collect()
}

/// The status of a refusal, 200 for a success.
fn status<T>(r: ApiResult<T>) -> u16 {
    r.map_or_else(|e| e.status(), |_| 200)
}

fn named(name: &str) -> AccessPolicyPatch {
    AccessPolicyPatch {
        name: Some(name.into()),
        description: None,
    }
}

#[tokio::test]
async fn policies_are_made_changed_removed_and_logged() {
    let (s, f) = services(snap());
    let (roles, sys) = (&s.roles, Caller::system(None));
    let all = roles.access_policies(&sys).await;
    assert_eq!(all, Ok(unattached(snap().policies)));
    let made = roles.create_access_policy(" Fresh ", "x", &sys).await;
    let made = made.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(made.roles, Vec::<String>::new());
    let made = made.policy;
    assert!(is_uuid(&made.id) && made.name == "Fresh" && made.description == "x");
    let words = AccessPolicyPatch {
        name: None,
        description: Some("Checks".into()),
    };
    let changed = roles.update_access_policy("p1", &words, &sys).await;
    let changed = changed.map(|p| p.policy);
    let whole = AccessPolicy {
        description: "Checks".into(),
        ..policy("p1", "Reviewing")
    };
    assert_eq!(changed, Ok(whole));
    let renamed = roles
        .update_access_policy("p1", &named("REVIEWING"), &sys)
        .await;
    assert_eq!(renamed.map(|p| p.policy), Ok(policy("p1", "REVIEWING")));
    let syncs = || f.schema.syncs.lock().map(|n| *n).ok();
    assert_eq!(
        syncs(),
        Some(0),
        "a policy that holds nothing changes no right"
    );
    assert_eq!(roles.delete_access_policy("p1", &sys).await, Ok(()));
    assert_eq!(syncs(), Some(1));
    let logged = [
        format!("create access_policies {}", made.id),
        "update access_policies p1".into(),
        "update access_policies p1".into(),
        "delete access_policies p1".into(),
    ];
    assert_eq!(actions(&f.log), logged);
}

#[tokio::test]
async fn a_name_is_given_and_free_among_roles_and_policies() {
    let (s, f) = services(snap());
    let (roles, sys) = (&s.roles, Caller::system(None));
    for (name, expected) in [(" ", 400), ("Editor", 409), ("reviewing", 409)] {
        let made = roles.create_access_policy(name, "", &sys).await;
        let changed = roles.update_access_policy("p2", &named(name), &sys).await;
        assert_eq!(
            (status(made), status(changed)),
            (expected, expected),
            "{name}"
        );
    }
    assert_eq!(status(roles.create("Reviewing", "", &sys).await), 409);
    assert_eq!(actions(&f.log), Vec::<String>::new());
}

/// The field a refusal names, "" for a success or a refusal without one.
fn refused_at<T>(r: ApiResult<T>) -> String {
    match r {
        Err(ApiError::Invalid(errors)) => errors[0].field.clone(),
        _ => String::new(),
    }
}

/// Issue #1953. The closest test is `a_name_is_given_and_free_among_roles_and_policies` above; it asserts that nothing is saved, and
/// here one half is saved: a name that fits, and one that is stored already and longer than a new one may be.
#[tokio::test]
async fn a_name_has_at_most_100_characters_unless_it_is_stored_already() {
    let old = "o".repeat(150);
    let mut project = snap();
    project.policies.push(policy("old", &old));
    project.roles.push(Role {
        name: format!("{old}r"),
        ..role("old-role", false)
    });
    let (s, f) = services(project);
    let (roles, sys) = (&s.roles, Caller::system(None));
    let rename = async |id: &str, name: &str| {
        let patch = crate::RolePatch {
            name: Some(name.into()),
            ..Default::default()
        };
        roles.update(id, &patch, &sys).await
    };
    let long = "é".repeat(101);
    assert_eq!(refused_at(roles.create(&long, "", &sys).await), "name");
    assert_eq!(refused_at(rename("editor", &long).await), "name");
    let made = roles.create_access_policy(&long, "", &sys).await;
    assert_eq!(refused_at(made), "name");
    for id in ["p1", "old"] {
        let changed = roles.update_access_policy(id, &named(&long), &sys).await;
        assert_eq!(refused_at(changed), "name", "{id}");
    }
    assert_eq!(actions(&f.log), Vec::<String>::new());

    let fits = |letter: &str| format!(" {} ", letter.repeat(100));
    assert_eq!(status(roles.create(&fits("é"), "", &sys).await), 200);
    assert_eq!(rename("editor", &fits("ü")).await, Ok(()));
    let made = roles.create_access_policy(&fits("ö"), "", &sys).await;
    assert_eq!(status(made), 200);
    let changed = roles
        .update_access_policy("p1", &named(&fits("ä")), &sys)
        .await;
    assert_eq!(status(changed), 200);
    // The name it has is sent along by a form and stays as it is.
    assert_eq!(rename("old-role", &format!("{old}r")).await, Ok(()));
    let kept = roles.update_access_policy("old", &named(&old), &sys).await;
    assert_eq!(kept.map(|p| p.policy.name), Ok(old));
}

/// Issue #1180: the rename of a role runs the name check of a new role, leaving out the role itself. The closest test is the one
/// above, whose refusals are those of a new and of a renamed policy; this one needs a role whose name an older project gave twice.
#[tokio::test]
async fn a_renamed_role_gets_a_name_that_is_given_and_free() {
    let mut twice = snap();
    twice
        .roles
        .extend(["author", "Author"].map(|id| role(id, false)));
    let (s, f) = services(twice);
    let sys = Caller::system(None);
    let rename = async |id: &str, name: &str| {
        let patch = crate::RolePatch {
            name: Some(name.into()),
            ..Default::default()
        };
        status(s.roles.update(id, &patch, &sys).await)
    };
    for (name, expected) in [
        ("", 400),
        (" ", 400),
        ("AUTHOR", 409),
        ("reviewing", 409),
        (" Reviewing ", 409),
    ] {
        assert_eq!(rename("editor", name).await, expected, "{name:?}");
    }
    assert_eq!(actions(&f.log), Vec::<String>::new());
    assert_eq!(rename("editor", " EDITOR ").await, 200, "its own name");
    // A form that sends the name along is saved, although the name clashes since before the check.
    assert_eq!(rename("author", "author").await, 200, "the name it has");
}

/// A role is not a policy and a policy is not a role; a policy or role that another request removed meanwhile (the fake holds no
/// row `gone`) is not there either.
#[tokio::test]
async fn what_is_not_a_policy_is_not_found() {
    let mut with_gone = snap();
    with_gone.policies.push(policy("gone", "Gone"));
    with_gone.roles.push(role("gone", false));
    let (s, _f) = services(with_gone);
    let (roles, sys) = (&s.roles, Caller::system(None));
    assert_eq!(status(roles.access_policy("editor", &sys).await), 404);
    let read = roles.access_policy("p2", &sys).await;
    assert_eq!(read.map(|p| p.policy), Ok(policy("p2", "Archiving")));
    for id in ["editor", "gone"] {
        let changed = roles.update_access_policy(id, &named("New"), &sys).await;
        let removed = roles.delete_access_policy(id, &sys).await;
        assert_eq!((status(changed), status(removed)), (404, 404), "{id}");
    }
    let words = crate::RolePatch::default();
    assert_eq!(status(roles.get("p1", &sys).await), 404);
    assert_eq!(status(roles.find("p1").await), 404);
    for id in ["p1", "gone"] {
        assert_eq!(status(roles.update(id, &words, &sys).await), 404, "{id}");
    }
    assert_eq!(status(roles.delete("p1", &sys).await), 404);
}

fn rule(id: i64, holder: &str) -> RowPolicy {
    RowPolicy {
        id,
        role_id: holder.into(),
        collection: "articles".into(),
        privilege: "select".into(),
        name: "own".into(),
        using_expr: None,
        check_expr: None,
    }
}

/// Issue #1182: a policy holds grants and row rules, which are logged by its id, build the database policies again and are listed for it.
#[tokio::test]
async fn a_policy_holds_grants_and_row_rules() {
    let mut project = snap();
    project.collections = vec![collection("articles", vec![])];
    let of = |holder| grant(holder, "articles", "select", "allow");
    project.grants = vec![of("p1"), of("editor")];
    project.row_policies = vec![rule(1, "editor"), rule(2, "p1")];
    let (s, f) = services(project);
    let (roles, sys) = (&s.roles, Caller::system(None));
    let denied = roles.set_grant("p1", "articles", "delete", Some("deny"), None, &sys);
    assert_eq!(denied.await, Ok(Some(1)));
    let body =
        json!({"role": "p1", "collection": "articles", "privilege": "select", "name": "drafts"});
    assert_eq!(roles.save_row_policy(None, &body, &sys).await, Ok(1));
    let logged = ["update grants p1:articles:delete", "create row_policies 1"];
    assert_eq!(actions(&f.log), logged);
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(2));
    for holder in ["p1", "editor"] {
        assert_eq!(
            roles.grants_of(Some(holder), &sys).await,
            Ok(vec![of(holder)])
        );
    }
    let rules = roles.row_policies_of(Some("p1"), &sys).await;
    assert_eq!(rules, Ok(vec![rule(2, "p1")]));
    assert_eq!(roles.grants_of(None, &sys).await.map(|g| g.len()), Ok(2));
    for nobody in ["p2", "ghost"] {
        assert_eq!(roles.grants_of(Some(nobody), &sys).await, Ok(vec![]));
        assert_eq!(roles.row_policies_of(Some(nobody), &sys).await, Ok(vec![]));
    }
    // A caller who manages no roles sees nothing of a policy.
    assert_eq!(
        roles.grants_of(Some("p1"), &Caller::anon()).await,
        Ok(vec![])
    );
    let refused = roles.row_policies_of(Some("p1"), &Caller::anon()).await;
    assert_eq!(status(refused), 403);
}
