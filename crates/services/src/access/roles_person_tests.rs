//! Tests of the role service: a row policy that names the signed-in person or their role (issues #1175, #1224), and the grants a person sees.

use super::{member, snap};
use crate::testing::services;
use headla_core::*;
use serde_json::json;

/// The email or the id of a person and the word of `auth.role` can't be compared with a number (issues #1175, #1224): saved, the rule would fail every read.
/// Closest existing test: `built_in_roles_and_row_policies`. With this case that test and its file would be longer than they may be.
#[tokio::test]
async fn a_row_policy_that_compares_a_person_with_a_number_is_refused() {
    let (s, _f) = services(snap());
    let sys = Caller::system(None);
    for (id, call) in [
        (
            "auth.person",
            json!({"_fn": "auth.person", "field": "email"}),
        ),
        ("auth.uid", json!({"_fn": "auth.uid"})),
        ("auth.role", json!({"_fn": "auth.role"})),
    ] {
        let body = json!({"role": "editor", "collection": "articles", "privilege": "select", "name": "x",
                          "using": {"id": {"_eq": call}}});
        let refused = s.roles.save_row_policy(None, &body, &sys).await;
        let why = format!("{id}() can't be compared with the values of \"id\".");
        assert!(
            matches!(&refused, Err(ApiError::InvalidPayload(e)) if e.to_string().contains(&why)),
            "{refused:?}"
        );
    }
}

/// Who holds a grant without managing roles sees the presets of the fields they may read and no others (issue #1310).
/// Closest existing test: `grants_are_checked_logged_and_resynced`, whose file is near 300 lines. The tests of `crates/server` ask through
/// the routes; the merge gate does not run them for a mutant of this crate.
#[tokio::test]
async fn a_holder_sees_the_presets_of_the_fields_they_may_read() {
    let mut project = snap();
    project.user_roles.push(member("e", "editor"));
    let hidden = Field::new("note", FieldType::String);
    project.collections[0].fields.push(hidden);
    project.grants[0].columns = Some(vec!["status".into()]);
    let mut filling = Grant::whole("editor", "articles", "insert", "allow");
    let presets = json!({"status": "draft", "note": "new"});
    filling.presets = presets.as_object().cloned();
    project.grants.push(filling);
    let editor = Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    };
    let only_status = json!({"status": "draft"});
    for (reads, seen) in [(true, Some(&only_status)), (false, None)] {
        let mut project = project.clone();
        if !reads {
            project.grants.remove(0);
        }
        let (s, _f) = services(project);
        let shown = |list: Vec<Grant>| list.last().and_then(|g| g.presets.clone());
        let mine = s.roles.grants(&editor).await.map(shown);
        assert_eq!(mine, Ok(seen.and_then(|p| p.as_object().cloned())));
        let all = s.roles.grants(&Caller::system(None)).await.map(shown);
        assert_eq!(all, Ok(presets.as_object().cloned()));
    }
}

// Closest test: `grants_are_checked_logged_and_resynced` (`roles_tests.rs`), which reads another list of the service and is in a full file; the
// roles themselves are read here page by page (issue #1490).
#[tokio::test]
async fn roles_are_answered_page_by_page_or_whole_or_not_at_all() {
    let (s, _) = services(snap());
    let sys = Caller::system(None);
    let read = async |limit: i64, offset: usize, max: &str| {
        let q = Query {
            limit,
            limit_given: true,
            offset,
            sort: vec!["-name".into()],
            max_limit: MaxLimit::from_text(Some(max)).unwrap(),
            ..Query::default()
        };
        let found = s.roles.list_by(&q, &sys).await;
        found.map(|l| l.into_iter().map(|r| r.role.id).collect::<Vec<_>>())
    };
    let all = s.roles.list(&["-name".into()], &sys).await.unwrap();
    let all: Vec<String> = all.into_iter().map(|r| r.role.id).collect();
    assert_eq!(all.len(), 3);
    assert_eq!(read(-1, 0, "3").await.unwrap(), all);
    assert_eq!(read(2, 1, "2").await.unwrap(), all[1..]);
    let refused = read(-1, 0, "2").await;
    assert!(
        matches!(refused, Err(ApiError::InvalidQuery(_))),
        "{refused:?}"
    );
}
