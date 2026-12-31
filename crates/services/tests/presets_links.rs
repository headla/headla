//! Presets of grants (issue #1172) in the items and links that a relation field writes, against real PostgreSQL, with the formulas and
//! form rules of the row that holds a link (issue #1309).
//!
//! `calculated_links.rs` has the rules of a row whose owner changes, without presets.
//! The closest tests are those of `presets.rs`, which write one item at a time, and it is near 300 lines.

mod collections_common;
mod presets_common;

use collections_common::blog;
use headla_core::{ApiError, Caller, Field, FieldType, Key};
use headla_services::FieldPatch;
use headla_testkit::{with_env, Env, EDITOR_PW};
use presets_common::{allow, plant, read};
use serde_json::{json, Value};

/// The collections whose rows the presets of [`noted_blog`] fill.
const NOTED: [&str; 3] = ["comments", "tags", "posts_tags"];

async fn add_field(env: &Env, coll: &str, field: Field) {
    let (schema, sys) = (&env.services.schema, Caller::system(None));
    schema.create_field(coll, field, &sys).await.unwrap();
}

/// The world of `relation_fields.rs`, where comments, tags and their links also have a `note`; the editor may do everything there and
/// has the preset `note` = "made" for a new row and "changed" for a change of one. With `ruled` each also has the calculated `copy` of
/// the note, so its writes take the path of the form rules.
async fn noted_blog(env: &Env, ruled: bool) -> Caller {
    blog(env, &Caller::system(None)).await;
    for coll in NOTED {
        add_field(env, coll, Field::new("note", FieldType::String)).await;
        let mut copy = Field::new("copy", FieldType::String);
        copy.formula = ruled.then(|| "note".into());
        add_field(env, coll, copy).await;
    }
    allow(env, "editor", &["posts"]).await;
    allow(env, "editor", &NOTED).await;
    for coll in NOTED {
        for (privilege, note) in [("insert", "made"), ("update", "changed")] {
            plant(env, "editor", (coll, privilege), json!({"note": note})).await;
        }
    }
    env.caller("editor@example.com", EDITOR_PW).await.unwrap()
}

#[tokio::test]
async fn a_nested_create_fills_the_related_item() {
    with_env(true, |env| async move {
        let editor = noted_blog(&env, false).await;
        let items = &env.services.items;
        let body = json!({"title": "Post", "comments": [{"text": "one"}, {"text": "two", "note": "own"}],
            "tags": [{"name": "news"}]});
        let post = items.create("posts", &body, &editor).await.unwrap();
        let fields = "comments.text,comments.note,tags.id,tags.note";
        let got = read(&env, "posts", post, fields).await;
        assert_eq!(
            got["comments"],
            json!([{"text": "one", "note": "made"}, {"text": "two", "note": "own"}])
        );
        assert_eq!(got["tags"][0]["note"], "made");
        // A nested change of the tag gets the preset of a change.
        let tag = json!({"tags": {"update": [{"id": got["tags"][0]["id"], "name": "old"}]}});
        items.update("posts", post, &tag, &editor).await.unwrap();
        let got = read(&env, "posts", post, "tags.name,tags.note").await;
        assert_eq!(got["tags"], json!([{"name": "old", "note": "changed"}]));
    })
    .await;
}

/// The columns `list` (a SQL list of texts) of every row of `coll`, in the order of the keys.
async fn rows(env: &Env, coll: &str, list: &str) -> Vec<Vec<Option<String>>> {
    let sql = format!("SELECT ARRAY[{list}]::text[] FROM {coll} ORDER BY id");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_all(&env.db.pool)
        .await
        .unwrap()
}

/// One row of [`rows`]; an empty text is NULL.
fn row(values: &[&str]) -> Vec<Option<String>> {
    let some = |v: &&str| (!v.is_empty()).then(|| v.to_string());
    values.iter().map(some).collect()
}

/// An item of `coll` that the system makes, so no preset fills it.
async fn made(env: &Env, coll: &str, data: Value) -> Key {
    let (items, sys) = (&env.services.items, Caller::system(None));
    items.create(coll, &data, &sys).await.unwrap()
}

// Closest test: `a_nested_create_fills_the_related_item` above, which writes items; here only links are written, by a path of their own.
#[tokio::test]
async fn a_link_has_the_preset_of_the_row_that_holds_it() {
    for ruled in [false, true] {
        with_env(true, |env| async move {
            let editor = noted_blog(&env, ruled).await;
            let items = &env.services.items;
            let tag = made(&env, "tags", json!({"name": "t"})).await;
            let comment = made(&env, "comments", json!({"text": "c"})).await;
            let body = json!({"title": "Post", "tags": [tag], "comments": [comment]});
            let post = items.create("posts", &body, &editor).await.unwrap();
            // The junction row is new; the comment is changed, because it holds the key of the post; the tag is not written at all.
            // A formula that reads the filled field is worked out again with it.
            let filled = |note| row(&[note, if ruled { note } else { "" }]);
            let copied = "note, copy";
            assert_eq!(rows(&env, "posts_tags", copied).await, [filled("made")]);
            assert_eq!(rows(&env, "comments", copied).await, [filled("changed")]);
            assert_eq!(rows(&env, "tags", copied).await, [row(&["", ""])]);
            let got = read(&env, "posts", post, "comments.text,tags.name").await;
            assert_eq!(
                got,
                json!({"comments": [{"text": "c"}], "tags": [{"name": "t"}]})
            );
        })
        .await;
    }
}

// Closest test: `a_link_has_the_preset_of_the_row_that_holds_it` above; it makes links and is near the length limit, and
// this one takes a link away.
#[tokio::test]
async fn an_unlinked_row_has_the_preset_of_a_change() {
    for ruled in [false, true] {
        with_env(true, |env| async move {
            let editor = noted_blog(&env, ruled).await;
            let post = made(&env, "posts", json!({"title": "P"})).await;
            made(&env, "comments", json!({"text": "c", "post": post})).await;
            let none = json!({"comments": []});
            let items = &env.services.items;
            items.update("posts", post, &none, &editor).await.unwrap();
            let copy = if ruled { "changed" } else { "" };
            assert_eq!(
                rows(&env, "comments", "post, note, copy").await,
                [row(&["", "changed", copy])]
            );
        })
        .await;
    }
}

/// Give the comments and the links of tags fields that follow the note of a preset: `mood`, which a rule sets, and `noted_on`, a date
/// that is filled in when the note becomes that of the preset. `seen` is the time Headla writes itself.
async fn follow_the_note(env: &Env) {
    for (coll, note, own) in [
        ("comments", "changed", "date-updated"),
        ("posts_tags", "made", "date-created"),
    ] {
        let mut mood = Field::new("mood", FieldType::String);
        let when = format!("note == \"{note}\"");
        let rule = json!([{"action": "set", "when": when, "value": "\"seen\""}]);
        mood.rules = serde_json::from_value(rule).unwrap();
        let mut noted_on = Field::new("noted_on", FieldType::DateTime);
        noted_on.control_options = json!({"set_when_field": "note", "set_when_value": note});
        let mut seen = Field::new("seen", FieldType::DateTime);
        seen.kind = Some(own.into());
        for field in [mood, noted_on, seen] {
            add_field(env, coll, field).await;
        }
    }
}

// Closest test: `a_link_has_the_preset_of_the_row_that_holds_it` above; its rows have one formula, and these fields would change it.
#[tokio::test]
async fn the_rules_and_dates_of_a_row_follow_the_preset_of_its_link() {
    with_env(true, |env| async move {
        let editor = noted_blog(&env, false).await;
        follow_the_note(&env).await;
        let tag = made(&env, "tags", json!({"name": "t"})).await;
        let comment = made(&env, "comments", json!({"text": "c"})).await;
        let body = json!({"title": "Post", "tags": [tag], "comments": [comment]});
        let items = &env.services.items;
        items.create("posts", &body, &editor).await.unwrap();
        for coll in ["comments", "posts_tags"] {
            let got = rows(&env, coll, "mood, (noted_on = seen)::text").await;
            assert_eq!(got, [row(&["seen", "true"])], "{coll}");
        }
    })
    .await;
}

// Closest test: `the_rules_and_dates_of_a_row_follow_the_preset_of_its_link` above; there the rules give values, here they refuse.
#[tokio::test]
async fn a_link_whose_preset_breaks_a_form_rule_is_refused() {
    with_env(true, |env| async move {
        let editor = noted_blog(&env, false).await;
        let rule = |action: &str, when: &str| FieldPatch {
            rules: Some(json!([{"action": action, "when": when}])),
            ..Default::default()
        };
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        // The note of a comment is locked, and a link with a note needs a copy of it.
        for (coll, field, patch) in [
            ("comments", "note", rule("readonly", "text == \"c\"")),
            ("posts_tags", "copy", rule("required", "note == \"made\"")),
        ] {
            let changed = schema.update_field(coll, field, &patch, &sys);
            changed.await.unwrap();
        }
        let tag = made(&env, "tags", json!({"name": "t"})).await;
        let comment = made(&env, "comments", json!({"text": "c"})).await;
        for (link, field) in [
            (json!({"title": "P", "comments": [comment]}), "note"),
            (json!({"title": "P", "tags": [tag]}), "copy"),
        ] {
            let refused = env.services.items.create("posts", &link, &editor).await;
            let bad = refused.as_ref().err().map(ApiError::field_errors);
            let bad: Vec<String> = bad.into_iter().flatten().map(|e| e.field).collect();
            assert_eq!(bad, [field], "{refused:?}");
        }
        assert_eq!(rows(&env, "posts", "title").await.len(), 0);
    })
    .await;
}
