//! Links that a model saved before issue #1229 may hold: a formula or a `set` rule on one gives it no value and holds up no change of
//! another field. In a file of their own, because `check_tests.rs` and `write_tests.rs` are near their size limit.

use super::rules_tests::{calc, coll, num, ruled};
use super::{check_change, on_write};
use crate::model::types::{m2o, o2o, uuid};
use crate::model::{Collection, Field};
use serde_json::{json, Map, Value};

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Links that read `a`, as a model saved before issue #1229 may hold them: `author` with a formula, `editor` with a `set` rule, and
/// `owner`, which points at the people who sign in, with both (refused since issue #1438).
fn older_links() -> [Field; 3] {
    let mut author = Field::new("author", m2o::TYPE);
    author.formula = Some("a".into());
    let editor = Field::new("editor", o2o::TYPE);
    let mut owner = Field::new("owner", uuid::TYPE);
    owner.related_collection = Some("users".into());
    owner.formula = Some("'x'".into());
    let set = |f| ruled(f, "set", "true", Some("a"), None);
    [author, set(editor), set(owner)]
}

// Closest test: `the_key_and_a_link_without_a_column_cannot_have_a_formula_or_a_set_rule` in `check_tests.rs`; it checks
// a model as a whole, and this one a change of a model that was saved before the rule.
#[test]
fn a_link_saved_with_a_formula_or_a_set_rule_holds_up_no_change_of_another_field() {
    let [author, editor, owner] = older_links();
    let changed = |c: &Collection, field: &str| {
        let refused = check_change(c, &[field]).err().map(|e| e.field_errors());
        refused.map(|bad| bad[0].field.clone())
    };
    let c = coll(vec![num("a"), author.clone(), editor.clone(), owner]);
    assert_eq!(changed(&c, "a"), None);
    assert_eq!(changed(&c, "author").as_deref(), Some("author"));
    assert_eq!(changed(&c, "editor").as_deref(), Some("editor"));
    assert_eq!(changed(&c, "owner").as_deref(), Some("owner"));
    // Every other rule of such a link, and every other field, is still checked.
    let odd = ruled(editor, "required", "nope > 1", None, None);
    let c = coll(vec![num("a"), odd]);
    assert_eq!(changed(&c, "a").as_deref(), Some("editor"));
    let c = coll(vec![num("a"), author, calc("c", "nope + 1")]);
    assert_eq!(changed(&c, "a").as_deref(), Some("c"));
}

// Closest test: `a_set_rule_value_equal_to_the_stored_one_still_beats_the_client_value` in `write_tests.rs`; its fields
// are plain ones, and these are links as a model saved before issue #1229 may hold them.
#[test]
fn a_link_keeps_what_the_client_sent_whatever_its_stored_formula_or_set_rule_says() {
    let [author, editor, owner] = older_links();
    let c = coll(vec![
        num("a"),
        author,
        editor,
        owner,
        calc("c", "author * 10"),
    ]);
    let written = |stored: Option<Value>, sent: Value| {
        let stored = stored.map(obj);
        on_write(&c, stored.as_ref(), &obj(sent), 0).map(Value::Object)
    };
    let links = json!({"a": 7, "author": 2, "editor": 3, "owner": "ada"});
    let made = json!({"a": 7, "author": 2, "editor": 3, "owner": "ada", "c": 20});
    assert_eq!(written(None, links), Ok(made.clone()));
    // A link that was not sent is not written either.
    assert_eq!(written(None, json!({"a": 7})), Ok(json!({"a": 7})));
    let moved = json!({"author": 4});
    let out = json!({"author": 4, "c": 40});
    assert_eq!(written(Some(made.clone()), moved), Ok(out));
    let other = json!({"a": 8});
    assert_eq!(written(Some(made), other.clone()), Ok(other));
}
