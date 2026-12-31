//! A value that is refused is said at its field only to a caller who may read or write that field (issue #1428), on every way to write an
//! item: a new item, a change, one with rules, a nested item and a draft.
//!
//! Closest existing test: `a_link_that_is_refused_names_its_column_only_to_who_may_read_it` in `unnamed_tests.rs`, about a column the caller
//! may not write. It cannot be extended: its world has no needed field, no rule and no preset, and it is about the grant, not the value.

use crate::testing::{collection, grant, services, Fakes};
use crate::Services;
use headla_core::items::rules::Rule;
use headla_core::model::relations;
use headla_core::*;
use serde_json::json;

const GENERAL: &str = "a value that your role may not see is";

fn needed(name: &str) -> Field {
    let mut f = Field::new(name, FieldType::String);
    f.required = true;
    f
}

/// Notes need a `code`; tasks have the rule that `code` is required once the title is "x"; a board has notes. The public reads and writes the
/// titles (and what `sees` adds), and a preset of a change of a note puts a text into the number `rank`.
async fn world(sees: &[&str]) -> (Services, Fakes) {
    let text = |n: &str| Field::new(n, FieldType::String);
    let mut ruled = text("code");
    ruled.rules = vec![Rule {
        action: "required".into(),
        when: "title == \"x\"".into(),
        ..Rule::default()
    }];
    let board = relations::kind("m2o").unwrap().define("board", "boards");
    let mut notes = relations::kind("o2m").unwrap().define("notes", "notes");
    notes.related_field = Some("board".into());
    let rank = Field::new("rank", FieldType::Integer);
    let mut grants = vec![];
    for coll in ["notes", "tasks", "boards"] {
        for privilege in ["select", "insert", "update"] {
            let mut g = grant(ANON_ROLE, coll, privilege, "allow");
            let mut columns = vec!["title", "board", "notes"];
            if privilege == "select" {
                columns.extend(sees);
            }
            g.columns = Some(columns.into_iter().map(String::from).collect());
            if (coll, privilege) == ("notes", "update") {
                g.presets = json!({"rank": "high"}).as_object().cloned();
            }
            grants.push(g);
        }
    }
    let (s, f) = services(Snapshot {
        collections: vec![
            collection("notes", vec![text("title"), needed("code"), rank, board]),
            collection("tasks", vec![text("title"), ruled]),
            collection("boards", vec![text("title"), notes]),
        ],
        roles: vec![crate::testing::role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    });
    let sys = Caller::system(None);
    for (coll, item) in [
        ("notes", json!({"title": "One", "code": "a"})),
        ("tasks", json!({"title": "One"})),
    ] {
        s.items.create(coll, &item, &sys).await.expect(coll);
    }
    (s, f)
}

/// `refused` says nothing of `field`, and keeps it for the log.
fn is_general(refused: Option<ApiError>, field: &str, what: &str) {
    let refused = refused.expect(what);
    assert_eq!(refused.code(), "VALIDATION_FAILED", "{what}: {refused:?}");
    let said = refused.public_message();
    assert!(said.contains(GENERAL), "{what}: {said}");
    assert_eq!(refused.field_errors(), vec![], "{what}");
    let kept = refused.unseen_reason().unwrap_or_default();
    assert!(kept.contains(&format!("\"{field}\"")), "{what}: {kept}");
}

#[tokio::test]
async fn a_refused_value_is_said_at_its_field_only_to_who_may_know_of_it() {
    let anon = Caller::anon();
    let one = Key::Number(1);
    for sees in [&[][..], &["code", "rank"][..]] {
        let (s, _) = world(sees).await;
        let x = json!({"title": "x"});
        let nested = json!({"title": "B", "notes": [{"title": "x"}]});
        let draft = s.revisions.save_draft("notes", one, &x, &anon).await;
        for (what, field, refused) in [
            (
                "new",
                "code",
                s.items.create("notes", &x, &anon).await.err(),
            ),
            (
                "changed",
                "rank",
                s.items.update("notes", one, &x, &anon).await.err(),
            ),
            (
                "new, with a rule",
                "code",
                s.items.create("tasks", &x, &anon).await.err(),
            ),
            (
                "changed, with a rule",
                "code",
                s.items.update("tasks", one, &x, &anon).await.err(),
            ),
            (
                "nested",
                "code",
                s.items.create("boards", &nested, &anon).await.err(),
            ),
            ("draft", "rank", draft.err()),
        ] {
            if sees.is_empty() {
                is_general(refused, field, what);
            } else {
                let said = refused.map(|e| e.field_errors()).unwrap_or_default();
                let fields: Vec<&str> = said.iter().map(|e| e.field.as_str()).collect();
                assert_eq!(fields, [field], "{what}");
            }
        }
    }
}

/// A saved change that is refused for a hidden value is a value that is not valid, not a missing right.
#[tokio::test]
async fn publishing_a_draft_says_that_a_hidden_value_is_not_valid() {
    let (s, _) = world(&[]).await;
    let (sys, one) = (Caller::system(None), Key::Number(1));
    let x = json!({"title": "x"});
    s.revisions
        .save_draft("tasks", one, &x, &sys)
        .await
        .expect("saved");
    let refused = s
        .revisions
        .publish_draft("tasks", one, 1, &Caller::anon())
        .await;
    is_general(refused.err(), "code", "published");
}
