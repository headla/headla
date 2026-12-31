//! `auth.uid`, the id (a UUID) of the signed-in person, and `auth.role`, the word `authenticated` or `anon`, on each type of column
//! and link: taken only where every value fits (issues #1224, #1288).

use super::{assert_refused, compiles_to, filtered, COLUMNS};
use headla_core::model::key_kinds::{text, uuid};
use headla_core::{Field, FieldType};
use serde_json::{json, Value};

/// The variable `id`, called as `me`, is refused on `field` under the comparison, range and list operators.
pub fn assert_never_fits(field: &str, id: &str, me: &Value) {
    let why = format!("{id}() can't be compared with the values of \"{field}\".");
    for right in [
        json!({"_eq": me}),
        json!({"_neq": me}),
        json!({"_lt": me}),
        json!({"_in": me}),
        json!({"_not_in": [null, me]}),
        json!({"_between": [me, null]}),
        json!({"_not_between": [null, me]}),
    ] {
        assert_refused(&json!({field: right}), &why);
    }
    // The text operators compare the text of the field, which never fails.
    let holds = filtered(&json!({field: {"_starts_with": me}}));
    assert!(holds.is_ok(), "{field}: {holds:?}");
}

/// Links to a collection of UUID keys and to one of text keys; `author` links to number keys.
pub fn links() -> Vec<Field> {
    let link = |name: &str, kind| {
        let mut f = Field::new(name, FieldType::M2o);
        f.related_key = Some(kind);
        f
    };
    vec![link("writer", uuid::kind()), link("topic", text::kind())]
}

/// Is every value of the variable `id` a value of a column of this type, where PostgreSQL has the cast?
pub fn fits(id: &str, column: &str) -> bool {
    match id {
        "auth.uid" => ["text", "uuid"].contains(&column),
        "auth.role" => column == "text",
        _ => true,
    }
}

/// Closest test: `auth_person_is_refused_on_a_field_that_holds_no_text` in `person.rs`, about a value that fits text only and is read
/// with a field of the person. Each pair of a variable here and a type of column: taken with its SQL, or refused (issue #1288).
#[test]
fn a_variable_is_taken_only_where_its_value_always_fits_the_column() {
    let text = [("status", "text"), ("topic", "text")];
    let uuids = [("code", "uuid"), ("writer", "uuid")];
    for (id, fits) in [
        ("auth.uid", [text, uuids].concat()),
        ("auth.role", text.to_vec()),
    ] {
        let me = json!({"_fn": id});
        let all = COLUMNS.iter().map(|(name, _, _)| *name);
        for field in all.chain(["id", "author", "writer", "topic"]) {
            match fits.iter().find(|(name, _)| *name == field) {
                Some((_, column)) => {
                    let sql = format!(r#""articles"."{field}" = CAST(({id}()) AS {column})"#);
                    compiles_to(&json!({field: {"_eq": me}}), &sql, &sql);
                }
                None => assert_never_fits(field, id, &me),
            }
        }
    }
}
