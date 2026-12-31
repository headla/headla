//! An access policy as the holder of a grant or a row policy (issue #1182).
//!
//! The closest tests are `grants_are_checked_and_denies_drop_columns` (`grants.rs`), which is near 50 lines, and `new_drafts_are_checked`
//! (`row_policies.rs`). They cannot be extended: their project has a role only, and these check both kinds of change on one project.

use super::{test_snapshot, GrantChange, GrantRequest, RowPolicyDraft};
use crate::Access;
use headla_core::*;
use serde_json::json;

const POLICY: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

/// The project of the rule tests with the access policy "Reviewing".
fn project() -> Snapshot {
    let mut snap = test_snapshot();
    snap.policies.push(AccessPolicy {
        id: POLICY.into(),
        name: "Reviewing".into(),
        description: String::new(),
    });
    snap
}

fn change(holder: &str, effect: &str) -> ApiResult<GrantChange> {
    let snap = project();
    let asked = GrantRequest {
        role: holder,
        collection: "articles",
        privilege: "delete",
        effect: Some(effect),
        columns: None,
        presets: None,
    };
    GrantChange::check(&snap, asked, 0)
}

#[test]
fn a_policy_holds_allows_denies_and_row_rules() {
    for effect in ["allow", "deny"] {
        let held = change(POLICY, effect).map(|g| (g.role, g.effect));
        assert_eq!(held, Ok((POLICY.to_string(), Some(effect))));
    }
    let rule =
        json!({"role": POLICY, "collection": "articles", "privilege": "select", "name": "own"});
    let draft = RowPolicyDraft::from_body(&project(), None, &rule);
    assert_eq!(draft.map(|d| d.role), Ok(POLICY.to_string()));
}

#[test]
fn an_unknown_holder_is_refused_by_name() {
    // A policy is named by its id only, never by its name.
    for unknown in ["ghost", "Reviewing"] {
        let refused = ApiError::invalid_payload(format!("Role \"{unknown}\" doesn't exist."));
        assert_eq!(change(unknown, "allow"), Err(refused.clone()));
        let rule =
            json!({"role": unknown, "collection": "articles", "privilege": "select", "name": "x"});
        let draft = RowPolicyDraft::from_body(&project(), None, &rule);
        assert_eq!(draft, Err(refused));
    }
}

/// The enforcer has the lines of the policy, and no link leads to it or from it: the public reads come to roles only.
#[tokio::test]
async fn no_link_leads_to_a_policy_or_from_it() {
    let mut snap = project();
    snap.grants = vec![Grant::whole(POLICY, "articles", "select", "allow")];
    let Ok(access) = Access::build(snap).await else {
        panic!("the engine did not build");
    };
    let subject = format!("role:{POLICY}");
    let lines = casbin::MgmtApi::get_policy(&access.enforcer);
    assert_eq!(lines.iter().filter(|l| l[0] == subject).count(), 1);
    let links = casbin::MgmtApi::get_grouping_policy(&access.enforcer);
    assert!(!links.is_empty() && !links.iter().flatten().any(|s| *s == subject));
}
