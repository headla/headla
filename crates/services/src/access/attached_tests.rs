//! Attaching an access policy to a role and detaching it (issue #1368), over the fakes.
//!
//! The closest tests are those of `access_policies_tests.rs`, about policies that no role has; with these that file would pass the
//! 300-line limit. The requests and the database are in `crates/server/tests/access_policy_attach.rs` and `access_policy_in_use.rs`; the
//! merge gate's mutation run needs the rules tested in this crate too.

use crate::testing::{actions, grant, holds, member, role, services, Fakes};
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

fn policy(id: &str) -> AccessPolicy {
    AccessPolicy {
        id: id.into(),
        name: format!("Policy {id}"),
        description: String::new(),
    }
}

/// The roles `lead` (key `leader`), `keeper` (who may change roles), `clerk` (who may do anything else to them), the built-in ones and two
/// superusers: the administrator and one with the flag of an earlier build. The policies are `p1` and `p2`.
fn project() -> (Services, Fakes) {
    let on_roles = |who, privilege| grant(who, "headla:roles", privilege, "allow");
    let lead = Role {
        key: Some("leader".into()),
        ..role("lead", false)
    };
    let keyed = Role {
        is_superuser: false,
        ..Role::administrator("keyed")
    };
    services(Snapshot {
        roles: vec![
            lead,
            role("keeper", false),
            role("clerk", false),
            role(ANON_ROLE, false),
            role(AUTHENTICATED_ROLE, false),
            role("old", true),
            keyed,
        ],
        policies: vec![policy("p1"), policy("p2")],
        grants: vec![
            on_roles("keeper", "update"),
            on_roles("clerk", "select"),
            on_roles("clerk", "insert"),
            on_roles("clerk", "delete"),
        ],
        user_roles: ["keeper", "clerk"].map(holds).to_vec(),
        ..Default::default()
    })
}

/// The values of the last log entry, before and after.
fn logged(f: &Fakes) -> (Option<Value>, Option<Value>) {
    let log = f.log.lock().unwrap();
    let entry = log.last().expect("an entry");
    (entry.before.clone(), entry.after.clone())
}

#[tokio::test]
async fn a_policy_is_attached_shown_on_both_sides_and_detached() {
    let (s, f) = project();
    let (roles, keeper, sys) = (&s.roles, member("keeper"), Caller::system(None));
    let ids = |list: &[&str]| list.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    // By the key of the role; the entry has its id.
    let done = roles.attach_access_policy("leader", "p1", &keeper).await;
    assert_eq!(done, Ok(()));
    let policy = json!({"access_policy": {"id": "p1", "name": "Policy p1"}});
    assert_eq!(logged(&f), (None, Some(policy.clone())));
    for shown in [roles.get("lead", &sys).await, roles.find("lead").await] {
        assert_eq!(shown.map(|r| r.policies), Ok(ids(&["p1"])));
    }
    let keepers = roles.find("keeper").await.map(|r| r.policies);
    assert_eq!(keepers, Ok(vec![]));
    let one = roles.access_policy("p1", &sys).await;
    assert_eq!(one.map(|p| p.roles), Ok(ids(&["lead"])));
    let words = AccessPolicyPatch {
        name: None,
        description: Some("x".into()),
    };
    let changed = roles.update_access_policy("p1", &words, &sys).await;
    assert_eq!(changed.map(|p| p.roles), Ok(ids(&["lead"])));
    let all = roles.access_policies(&sys).await.unwrap();
    let held: Vec<_> = all.into_iter().map(|p| p.roles).collect();
    assert_eq!(held, [ids(&["lead"]), vec![]]);
    let done = roles.detach_access_policy("lead", "p1", &keeper).await;
    assert_eq!(done, Ok(()));
    assert_eq!(logged(&f), (Some(policy), None));
    assert_eq!(roles.find("lead").await.map(|r| r.policies), Ok(vec![]));
    let entries = [
        "update roles lead",
        "update access_policies p1",
        "update roles lead",
    ];
    assert_eq!(actions(&f.log), entries);
    let syncs = f.schema.syncs.lock().map(|n| *n).ok();
    assert_eq!(syncs, Some(0), "the database policies stay as they are");
}

/// Who may not change roles hears nothing else, whatever they named.
#[tokio::test]
async fn a_link_is_refused_with_the_reason_and_nothing_is_written() {
    let (s, f) = project();
    let sys = Caller::system(None);
    let forbidden = || ApiError::forbidden();
    let no_role = || ApiError::not_found("There is no such role.");
    let no_policy = || ApiError::not_found("There is no such access policy.");
    let takes_none = |who: &str| {
        let said = format!("The {who}");
        ApiError::not_applicable("access_policies", said)
    };
    let plain = "takes no access policy: give it its permissions itself.";
    let public = || takes_none(&format!("public role {plain}"));
    let signed_in = || takes_none(&format!("signed-in role {plain}"));
    let root = || takes_none("Administrator role takes no access policy: it may do everything.");
    for (who, role, policy, refusal) in [
        (&member("clerk"), "lead", "p1", forbidden()),
        (&member("clerk"), "ghost", "ghost", forbidden()),
        (&Caller::anon(), "lead", "p1", forbidden()),
        (&sys, "ghost", "p1", no_role()),
        (&sys, "p1", "p2", no_role()),
        (&sys, "lead", "ghost", no_policy()),
        (&sys, "lead", "keeper", no_policy()),
        (&sys, "lead", "old", no_policy()),
        (&sys, ANON_ROLE, "p1", public()),
        (&sys, AUTHENTICATED_ROLE, "p1", signed_in()),
        (&sys, "old", "p1", root()),
        (&sys, "keyed", "p1", root()),
    ] {
        let on = s.roles.attach_access_policy(role, policy, who).await;
        let off = s.roles.detach_access_policy(role, policy, who).await;
        assert_eq!(on, Err(refusal.clone()), "{role} {policy}");
        assert_eq!(off, Err(refusal), "{role} {policy}");
    }
    assert_eq!(actions(&f.log), Vec::<String>::new());
}

#[tokio::test]
async fn a_policy_that_roles_have_stays_and_the_refusal_names_them() {
    let (s, f) = project();
    let (roles, sys) = (&s.roles, Caller::system(None));
    for role in ["lead", "keeper"] {
        assert_eq!(roles.attach_access_policy(role, "p1", &sys).await, Ok(()));
    }
    let said = "This access policy can't be deleted: it is attached to roles (\"lead\", \"keeper\"). Detach it first.";
    let refused = roles.delete_access_policy("p1", &sys).await;
    assert_eq!(refused, Err(ApiError::conflict(said)));
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(0));
    assert_eq!(roles.delete_access_policy("p2", &sys).await, Ok(()));
    for role in ["lead", "keeper"] {
        assert_eq!(roles.detach_access_policy(role, "p1", &sys).await, Ok(()));
    }
    assert_eq!(roles.delete_access_policy("p1", &sys).await, Ok(()));
    // A long name is cut (issue #1794); the fake answers with the ids of the roles.
    let long = "é".repeat(1000);
    let (s, _f) = services(Snapshot {
        roles: vec![role(&long, false)],
        policies: vec![policy("p1")],
        ..Default::default()
    });
    let on = s.roles.attach_access_policy(&long, "p1", &sys).await;
    assert_eq!(on, Ok(()));
    let refused = s.roles.delete_access_policy("p1", &sys).await;
    let name = "é".repeat(64);
    let said = format!("This access policy can't be deleted: it is attached to roles (\"{name}…\"). Detach it first.");
    assert_eq!(refused, Err(ApiError::conflict(said)));
}
