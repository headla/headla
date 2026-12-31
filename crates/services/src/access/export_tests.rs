//! Tests of the access part of the model export (issue #1408), over the fakes. The closest tests are
//! `an_exported_grant_belongs_to_an_exported_role_or_policy` (`crates/server/tests/access_policy_grants.rs`), which can not change the
//! project between two reads of one request, and `policies_are_made_changed_removed_and_logged` (`access_policies_tests.rs`), whose
//! project has no grants and which is as long as a function may be.

use crate::testing::{grant, role, services};
use headla_core::*;

/// The editor's grant and that of the policy `p1`.
fn snap() -> Snapshot {
    Snapshot {
        roles: vec![role(ANON_ROLE, false), role("editor", false)],
        policies: vec![AccessPolicy {
            id: "p1".into(),
            name: "Reviewing".into(),
            description: String::new(),
        }],
        role_policies: vec![RolePolicy {
            role_id: "editor".into(),
            policy_id: "p1".into(),
        }],
        grants: ["editor", "p1"]
            .map(|holder| grant(holder, "articles", "select", "allow"))
            .to_vec(),
        ..Default::default()
    }
}

/// `id`, and after a colon what it is linked to.
fn linked(id: String, to: &[String]) -> String {
    format!("{id}:{}", to.join(","))
}

/// What `acc` exports: the ids of the roles and of the policies (each with those of the other it is linked to), and the holders of the grants. `later` is what another request makes of
/// the project right after the first read.
async fn exported(acc: &Caller, later: Option<Snapshot>) -> [Vec<String>; 3] {
    let (s, f) = services(snap());
    if let Ok(mut next) = f.snap.later.lock() {
        *next = later;
    }
    let out = s.roles.exported_access(acc).await;
    let out = out.unwrap_or_else(|e| panic!("{e:?}"));
    [
        out.roles
            .into_iter()
            .map(|r| linked(r.role.id, &r.policies))
            .collect(),
        out.policies
            .into_iter()
            .map(|p| linked(p.policy.id, &p.roles))
            .collect(),
        out.grants.into_iter().map(|g| g.role_id).collect(),
    ]
}

#[tokio::test]
async fn the_export_is_one_moment_also_when_a_role_and_a_policy_are_deleted_meanwhile() {
    let whole = exported(&Caller::system(None), Some(Snapshot::default())).await;
    let public = linked(ANON_ROLE.into(), &[]);
    let expected: [&[&str]; 3] = [&[&public, "editor:p1"], &["p1:editor"], &["editor", "p1"]];
    assert_eq!(whole, expected);
}

#[tokio::test]
async fn who_manages_no_roles_exports_only_the_grants_they_hold() {
    let editor = Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    };
    let expected: [&[&str]; 3] = [&[], &[], &["editor"]];
    assert_eq!(exported(&editor, None).await, expected);
}
