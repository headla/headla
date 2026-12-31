//! Tests of the role service: the address list a new or a changed role is saved with (issue #1272).
//!
//! The closest test is `the_administrator_role_always_may_use_the_admin_and_any_other_role_may_be_switched` in `roles_tests.rs`, another
//! setting of a role; that file is at its size limit. What a list has to be is tested next to `headla_access::check_list`.

use super::snap;
use crate::access::{NewRole, RolePatch};
use crate::testing::{role, services};
use headla_core::*;

fn listed(entries: &[&str]) -> RolePatch {
    RolePatch {
        ip_allow: Some(entries.iter().map(|e| e.to_string()).collect()),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_role_is_saved_with_its_checked_list_and_a_refused_list_saves_nothing() {
    let mut snap = snap();
    snap.roles.push(Role {
        based_on: Some("editor".into()),
        ..role("lead", false)
    });
    let (s, f) = services(snap);
    let sys = Caller::system(None);
    let new = |entry: &str| NewRole {
        name: "Office".into(),
        description: String::new(),
        admin_access: true,
        based_on: None,
        ip_allow: vec![entry.into()],
    };
    let made = s.roles.create_with(&new("the office"), &sys).await;
    assert!(matches!(made, Err(ApiError::Invalid(_))), "{made:?}");
    let made = s.roles.create_with(&new("203.0.113.7"), &sys).await;
    assert!(made.is_ok(), "{made:?}");
    // The administrator comes from an address the list does not hold, and holds the role.
    let admin = Caller {
        roles: vec!["admin".into()],
        ip: Some("198.51.100.7".into()),
        ..sys
    };
    let office = listed(&["203.0.113.9/24"]);
    let out = s.roles.update("admin", &office, &admin).await;
    assert!(matches!(out, Err(ApiError::Invalid(_))), "{out:?}");
    // The list of the editors binds a lead, whose role is based on theirs (issue #1197).
    let lead = Caller {
        roles: vec!["lead".into()],
        ..admin.clone()
    };
    let out = s.roles.update("editor", &office, &lead).await;
    assert!(matches!(out, Err(ApiError::Invalid(_))), "{out:?}");
    for (id, change) in [
        ("editor", &office),
        ("editor", &RolePatch::default()),
        ("admin", &listed(&[])),
    ] {
        assert_eq!(s.roles.update(id, change, &admin).await, Ok(()));
    }
    let written = f.roles.written.lock().unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].ip_allow, ["203.0.113.7/32"]);
    let changes = f.roles.changes.lock().unwrap();
    let saved: Vec<_> = changes.iter().map(|c| c.ip_allow.clone()).collect();
    let kept = Some(vec!["203.0.113.0/24".to_string()]);
    assert_eq!(saved, [kept, None, Some(vec![])]);
}
