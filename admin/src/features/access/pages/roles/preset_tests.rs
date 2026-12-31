//! The "Fill in" block: which cells have it, which fields it lists, and how its rows become the presets of a grant and back.

use super::*;
use crate::app::state::{CollectionInfo, FieldInfo};
use headla_wire::model::Index;
use serde_json::json;

fn field(name: &str, kind: &str) -> FieldInfo {
    FieldInfo::of_kinds(name, kind, &[])
}

// No closest test: `level_tests.rs` has none for a block of the panel; this asks which cells show the block.
#[test]
fn the_fill_in_block_shows_only_for_create_and_update_allows() {
    assert!(asks_fill_in("insert", "articles"));
    assert!(asks_fill_in("update", "articles"));
    assert!(!asks_fill_in("select", "articles"));
    assert!(!asks_fill_in("delete", "articles"));
    // A system area takes no presets.
    assert!(!asks_fill_in("insert", "headla:users"));
    assert!(!asks_fill_in("update", "headla:roles"));
}

// Closest test: the one above; this asks which fields the block lists.
#[test]
fn the_field_list_leaves_out_the_key_and_server_filled_fields() {
    let mut id = field("id", "integer");
    id.primary = true;
    let mut created = field("date_created", "dateTime");
    created.kinds = vec!["date-created".into()];
    let mut total = field("total", "integer");
    total.formula = Some("a + b".into());
    let tags = field("tags", "m2m");
    let status = field("status", "string");
    let author = field("author", "m2o");
    let link_order = field("link_order", "uuid");
    let editor = field("editor", "m2o");
    let mut c = CollectionInfo {
        fields: vec![id, created, total, tags, link_order, status, author, editor],
        ..Default::default()
    };
    let names = |c: &CollectionInfo| -> Vec<String> {
        offered(c).iter().map(|f| f.field.clone()).collect()
    };
    // A field of that name in a collection that is no junction is a person's own (issue #1840).
    assert_eq!(names(&c), ["link_order", "status", "author", "editor"]);
    // The `link_order` of a junction comes in with no `kind`; the server refuses a preset on it like on any field it fills in itself.
    c.indexes = vec![Index {
        fields: vec!["author".into(), "editor".into()],
        unique: true,
        ..Default::default()
    }];
    assert_eq!(names(&c), ["status", "author", "editor"]);
}

// Closest test: the one above; this asks which variables a field takes.
#[test]
fn a_field_takes_the_person_or_now_only_where_the_server_would_accept_it() {
    let none = |_: &str| None;
    let role = "editor";
    assert!(takes_person(&field("title", "string"), &none, role));
    assert!(takes_person(&field("owner", "uuid"), &none, role));
    assert!(!takes_person(&field("views", "integer"), &none, role));
    assert!(!takes_person(&field("on", "dateTime"), &none, role));
    // The public role has no signed-in person, and a text with a list of choices takes no id of a person.
    assert!(!takes_person(
        &field("title", "string"),
        &none,
        headla_core::ANON_ROLE
    ));
    let mut status = field("status", "string");
    status.choices = vec!["draft".into(), "published".into()];
    assert!(!takes_person(&status, &none, role));
    assert!(takes_now(&field("on", "dateTime")));
    assert!(!takes_now(&field("title", "string")));
}

// Closest test: the one above; this asks how a field is marked.
#[test]
fn a_field_the_role_may_not_write_is_always_this_value() {
    let some = Some(vec!["title".to_string()]);
    assert_eq!(mode_of("status", &some), Mode::Always);
    assert_eq!(mode_of("title", &some), Mode::WhenEmpty);
    assert_eq!(mode_of("status", &None), Mode::WhenEmpty);
}

// Closest test: `level_tests.rs::a_draft_starts_from_what_the_cell_says` and `saving_what_may_be_saved_limits_an_add_by_its_check`, which do not look at presets; this one follows them through
// the draft and the grant that is sent.
#[test]
fn a_preset_round_trips_through_the_panel() {
    use super::super::level::{draft_of, plan};
    use super::super::support::grant;
    let mut saved = grant("articles", "insert", "allow", None);
    // `reviewed` is a stored null: the server takes it for a field that is not required, and it must come through a save as it was.
    saved.presets = json!({"status": "draft", "author": {"_fn": "auth.uid"}, "on": {"_fn": "now"}, "views": 3, "reviewed": null})
        .as_object()
        .cloned();
    let d = draft_of(&[saved.clone()], &[], "editor", "articles", "insert");
    assert_eq!(d.presets.len(), 5);
    assert!(
        d.presets.iter().all(|r| r.problem().is_none()),
        "a stored null is a value"
    );
    assert!(d.presets.contains(&Preset::new("author", Fill::Person)));
    assert!(d.presets.contains(&Preset::new("on", Fill::Now)));
    assert!(d
        .presets
        .contains(&Preset::new("status", Fill::Value(json!("draft")))));
    let sent = plan("editor", &d).map(|p| p.grant.presets);
    assert_eq!(
        sent,
        Ok(Some(Some(saved.presets.clone().unwrap_or_default())))
    );
    // None left: the grant clears them.
    let mut bare = d.clone();
    bare.presets.clear();
    assert_eq!(
        plan("editor", &bare).map(|p| p.grant.presets),
        Ok(Some(None))
    );
    // A new row that has no value yet is not sent (a stored null is not that: see above).
    bare.presets.push(Preset::new("status", Fill::Empty));
    assert!(plan("editor", &bare).is_err());
    // A read takes none.
    let mut read = draft_of(&[], &[], "editor", "articles", "select");
    read.presets.push(Preset::new("status", Fill::Person));
    assert_eq!(plan("editor", &read).map(|p| p.grant.presets), Ok(None));
}

// Closest test: the one above; this asks how the text of a control becomes the value that is stored, and back.
#[test]
fn the_text_of_a_control_becomes_the_value_of_its_type() {
    let cases = [
        ("integer", "3", json!(3)),
        // A decimal travels as its text, never through a float: no digit is lost and `1234.50` and `0.00` stay as typed.
        ("float", "1.5", json!("1.5")),
        ("float", "1234.50", json!("1234.50")),
        ("float", "0.00", json!("0.00")),
        (
            "float",
            "12345678901234567890.123456789",
            json!("12345678901234567890.123456789"),
        ),
        ("boolean", "true", json!(true)),
        ("string", "draft", json!("draft")),
        ("integer", "", serde_json::Value::Null),
    ];
    for (kind, text, value) in cases {
        let f = field("x", kind);
        assert_eq!(value_of(&f, text), value, "{kind} {text}");
        if !value.is_null() {
            assert_eq!(text_of(&value), text, "{kind}");
        }
    }
}

// Closest test: the one above; this asks where a refusal of the server is said.
#[test]
fn a_refusal_that_names_a_field_is_said_under_its_row() {
    let rows = [
        Preset::new("status", Fill::Value(json!("x"))),
        Preset::new("author", Fill::Person),
    ];
    let said = "Field \"author\" is filled in by Headla, so it can't have a preset.";
    assert_eq!(refused(said, &rows, &None), Some("author"));
    assert_eq!(refused("The grant is refused.", &rows, &None), None);
    // The same words about a column of the grant are not about a preset: the server checks the columns first.
    let column = "Field \"status\" doesn't exist in \"articles\".";
    assert_eq!(refused(column, &rows, &Some(vec!["status".into()])), None);
    assert_eq!(
        refused(column, &rows, &Some(vec!["title".into()])),
        Some("status")
    );
    // A value refused for a listed column is about its preset: only the "doesn't exist" words belong to the columns.
    let value = "Value for field \"status\" must be a whole number.";
    assert_eq!(
        refused(value, &rows, &Some(vec!["status".into()])),
        Some("status")
    );
    assert_eq!(unfinished(&rows), None);
    let open = [Preset::new("status", Fill::Empty)];
    assert_eq!(unfinished(&open), Some("status"));
}

// Closest test: `a_refusal_that_names_a_field_is_said_under_its_row`; this asks which saved rows the block cannot draw with a control
// (a field deleted, or turned into a formula, after the preset was saved), so each can still be seen and taken out.
#[test]
fn a_saved_preset_of_a_field_the_block_no_longer_lists_is_still_a_row() {
    let listed = |name: &str| FillField {
        info: field(name, "string"),
        person: false,
        now: false,
    };
    let fields = [listed("status")];
    let rows = [
        Preset::new("status", Fill::Value(json!("x"))),
        Preset::new("gone", Fill::Value(json!("y"))),
    ];
    assert_eq!(unlisted(&rows, &fields), ["gone"]);
    assert!(unlisted(&rows, &[listed("status"), listed("gone")]).is_empty());
    // The server's refusal of such a row is said under it, like any other.
    let said = "Field \"gone\" doesn't exist in \"articles\".";
    assert_eq!(refused(said, &rows, &None), Some("gone"));
}

// Closest test: `the_text_of_a_control_becomes_the_value_of_its_type`; it checks the value of a scalar, and this one the text of a JSON
// field, which is kept as typed until it is valid.
#[test]
fn text_that_is_not_valid_json_is_kept_and_holds_done() {
    let f = field("meta", "json");
    let typed = fill_of(&f, "{\"a\":");
    assert_eq!(typed, Fill::Text("{\"a\":".into()));
    let rows = [Preset::new("meta", typed)];
    assert!(rows[0].problem().is_some());
    assert!(matches!(open(&rows), Some(("meta", Problem::Json(_)))));
    // Valid text stays as typed (spaces too) while it is typed; the grant holds the value.
    let fine = [Preset::new("meta", fill_of(&f, "{ \"a\": 1 }"))];
    assert_eq!(unfinished(&fine), None);
    assert_eq!(
        to_map(&fine),
        json!({"meta": {"a": 1}}).as_object().cloned()
    );
    assert_eq!(fill_of(&f, "  "), Fill::Empty);
    assert_eq!(fine[0].fill.shown(), "{ \"a\": 1 }");
}

// Closest test: `text_that_is_not_valid_json_is_kept_and_holds_done`; that one types text, this one reads what is stored.
#[test]
fn a_stored_json_value_is_shown_as_json_text() {
    let f = field("meta", "json");
    let text = |v: serde_json::Value| Fill::Value(v).shown_for(&f);
    assert_eq!(text(json!("draft")), "\"draft\"");
    assert_eq!(text(json!({"a": 1})), "{\"a\":1}");
    assert_eq!(text(json!(null)), "");
    // Another type shows its plain text, and a string typed back as JSON text is the same value.
    assert_eq!(
        Fill::Value(json!("draft")).shown_for(&field("t", "string")),
        "draft"
    );
    let back = fill_of(&f, &text(json!("draft")));
    assert_eq!(
        to_map(&[Preset::new("meta", back)]),
        json!({"meta": "draft"}).as_object().cloned()
    );
}
