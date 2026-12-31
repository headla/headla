//! The forms a client may send the bodies of the model routes in, converted to the shapes of `headla-wire` before they are read
//! (issue #233), so the handlers read one typed shape and the leniency lives in this one place:
//!
//! - a collection change may give its members at the top of the body instead of under `meta`;
//! - a field change may give `meta` members at the top (`required`, `control`, …), its `schema` members at the top
//!   (`default_value`, `unique` for `is_unique`, `index` for `is_indexed`) and its choices as `choices`;
//! - the choices of a field may be a list of texts, a list of `{value, text}` objects or one comma-separated text, and
//!   `meta.kind` may be one text instead of a list;
//! - a `meta` or `schema` of `null` is the same as none, and `meta.options` without `choices` is the same as no options.
//!
//! A property that only a relation has (`on_delete`, `foreign_key_table`, …) is not converted: it is read from the body as it came
//! (`relation_only::given`), so a plain field that names one is refused.

use headla_core::model::parse_choices;
use headla_core::{ApiError, ApiResult};
use serde_json::{json, Map, Value};

/// The members of `meta` that a change may also give at the top of the body.
const META_MEMBERS: [&str; 15] = [
    "required",
    "readonly",
    "hidden",
    "searchable",
    "full_text",
    "help_text",
    "label",
    "place",
    "width",
    "section",
    "collapsible",
    "control",
    "control_options",
    "format",
    "format_options",
];

fn object(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Every member of `object` that is `null` is left out: a body of an older form sent `null` for what it did not set (`icon`,
/// `is_unique`, `fields`, …), which read as empty or false.
fn without_nulls(object: &mut Map<String, Value>) {
    object.retain(|_, member| !member.is_null());
}

/// [`without_nulls`] for the object at `key` of `body`, when there is one.
fn without_nulls_in(body: &mut Map<String, Value>, key: &str) {
    if let Some(inner) = body.get_mut(key).and_then(Value::as_object_mut) {
        without_nulls(inner);
    }
}

/// The choices of `options.choices`, written as a list of texts. Options that leave out `choices` (`{}`, or only other members)
/// are left out as a whole: a change keeps the stored choices and a new field has none (issue #999).
fn choices_as_list(meta: &mut Map<String, Value>) {
    let Some(options) = meta.get_mut("options").and_then(Value::as_object_mut) else {
        return;
    };
    match options.get("choices") {
        Some(choices) => {
            let list = json!(parse_choices(choices));
            options.insert("choices".into(), list);
        }
        None => {
            meta.remove("options");
        }
    }
}

/// The `schema` of a body without the collection a relation points at: that one is read from the body as it came
/// (`relation_only::given`), which refuses a value that is not a name with a problem on `foreign_key_table`.
fn without_target(schema: &mut Map<String, Value>) {
    schema.remove("foreign_key_table");
}

/// `POST /fields/{collection}` and each field of a new collection, as a `FieldBody`.
pub fn new_field(v: &Value) -> Value {
    let mut body = object(v);
    without_nulls(&mut body);
    without_nulls_in(&mut body, "meta");
    without_nulls_in(&mut body, "schema");
    if let Some(schema) = body.get_mut("schema").and_then(Value::as_object_mut) {
        without_target(schema);
    }
    if let Some(meta) = body.get_mut("meta").and_then(Value::as_object_mut) {
        if let Some(Value::String(kind)) = meta.get("kind") {
            meta.insert("kind".into(), json!([kind]));
        }
        choices_as_list(meta);
    }
    Value::Object(body)
}

/// `POST /collections`, as a `NewCollection`.
pub fn new_collection(v: &Value) -> Value {
    let mut body = object(v);
    without_nulls(&mut body);
    without_nulls_in(&mut body, "meta");
    if let Some(fields) = body.get_mut("fields").and_then(Value::as_array_mut) {
        for field in fields {
            *field = new_field(field);
        }
    }
    Value::Object(body)
}

/// `PATCH /collections/{collection}`, as a `CollectionChange`: the members may stand under `meta` or be the body itself.
pub fn collection_change(v: &Value) -> Value {
    let meta = v.get("meta").unwrap_or(v);
    json!({"meta": if meta.is_object() { meta.clone() } else { json!({}) }})
}

/// Refuse a part of a change (`meta`, `schema`) that is neither an object nor `null`: read as a shape, a list would stand for the
/// first member and any other type would be an empty change that answers 200 and does nothing.
pub fn parts_are_objects(v: &Value, parts: &[&str]) -> ApiResult<()> {
    match parts.iter().find(|part| {
        v.get(**part)
            .is_some_and(|p| !p.is_object() && !p.is_null())
    }) {
        Some(part) => Err(ApiError::invalid_payload(format!(
            "{part}: expected an object"
        ))),
        None => Ok(()),
    }
}

/// `PATCH /fields/{collection}/{field}`, as a `FieldChange`.
pub fn field_change(v: &Value) -> Value {
    let top = object(v);
    let mut meta = object(top.get("meta").unwrap_or(&Value::Null));
    let mut schema = object(top.get("schema").unwrap_or(&Value::Null));
    without_target(&mut schema);
    for key in META_MEMBERS {
        if let (false, Some(at_top)) = (meta.contains_key(key), top.get(key)) {
            meta.insert(key.into(), at_top.clone());
        }
    }
    let given = meta.get("options").and_then(|o| o.get("choices")).is_some();
    if let (false, Some(choices)) = (given, top.get("choices")) {
        meta.insert("options".into(), json!({"choices": choices}));
    }
    choices_as_list(&mut meta);
    for (name, alias) in [
        ("default_value", "default_value"),
        ("is_unique", "unique"),
        ("is_indexed", "index"),
    ] {
        if let (false, Some(at_top)) = (schema.contains_key(name), top.get(alias)) {
            schema.insert(name.into(), at_top.clone());
        }
    }
    let schema = match (top.get("schema"), schema.is_empty()) {
        (Some(Value::Null) | None, true) => Value::Null,
        _ => Value::Object(schema),
    };
    json!({"meta": meta, "schema": schema})
}

// Closest test: `the_older_forms_of_a_body_are_converted_and_a_wrong_type_is_refused` in `body_change_tests`, which is full (the file
// is at its line limit), so the part of a change that is no object is tested here.
#[cfg(test)]
mod tests {
    use super::super::dto::{collection_patch, field_from_json, field_patch, new_collection};
    use super::{field_change, new_field};
    use serde_json::json;

    #[test]
    fn a_meta_or_schema_that_is_no_object_is_refused_and_null_is_none() {
        for wrong in [json!("x"), json!(5), json!([1]), json!(true)] {
            let (meta, schema) = (json!({ "meta": wrong }), json!({ "schema": wrong }));
            assert!(collection_patch(&meta).is_err(), "{meta}");
            assert!(field_patch(&meta).is_err(), "{meta}");
            assert!(field_patch(&schema).is_err(), "{schema}");
        }
        assert!(collection_patch(&json!({"meta": null})).is_ok());
        assert!(field_patch(&json!({"meta": null, "schema": null})).is_ok());
    }

    // Closest test: the one above, which holds the refusals of a part; this one holds what the converted change and field keep of
    // `schema`: the relation target is left out, and a change with no schema member stays `null` (not an empty object).
    #[test]
    fn the_converted_schema_drops_the_relation_target_and_stays_null_when_none_is_given() {
        let target = json!({"schema": {"foreign_key_table": "pages", "is_unique": true}});
        assert_eq!(field_change(&target)["schema"], json!({"is_unique": true}));
        assert_eq!(
            new_field(&target)["schema"],
            json!({"is_unique": true}),
            "a new field"
        );
        for none in [
            json!({}),
            json!({"schema": null}),
            json!({"meta": {"required": true}}),
        ] {
            assert_eq!(field_change(&none)["schema"], json!(null), "{none}");
        }
        assert_eq!(field_change(&json!({"schema": {}}))["schema"], json!({}));
        assert_eq!(
            field_change(&json!({"unique": true}))["schema"],
            json!({"is_unique": true})
        );
    }

    // Closest test: `the_older_forms_of_a_body_are_converted_and_a_wrong_type_is_refused` in `body_change_tests`, which reads the
    // choices of a change but is full (that file is at its line limit). Options that leave out `choices` change no choices (#999).
    #[test]
    fn options_without_choices_leave_the_choices_as_they_are() {
        use super::super::dto::field_from_json;
        for options in [json!({}), json!({"other": 1})] {
            let change = json!({"meta": {"options": options}});
            assert_eq!(
                field_patch(&change).map(|p| p.choices).ok(),
                Some(None),
                "{change}"
            );
            let new = json!({"field": "letters", "meta": {"options": options}});
            assert_eq!(
                field_from_json(&new).map(|f| f.choices).ok(),
                Some(vec![]),
                "{new}"
            );
        }
        let given = json!({"meta": {"options": {"choices": ["a"]}}});
        assert_eq!(
            field_patch(&given).map(|p| p.choices).ok(),
            Some(Some(json!(["a"])))
        );
    }

    // Closest test: `body_change_tests::the_bodies_that_make_a_collection_and_a_field_are_read_as_the_shapes`; this one reads the older form, which sent `null` for what it did not set.
    #[test]
    fn a_null_member_of_a_new_collection_or_field_is_the_same_as_none() {
        let made = new_collection(&json!({"collection": "posts", "meta": {"icon": null, "description": null, "id_type": null},
            "fields": [{"field": "title", "type": "string", "meta": null, "schema": {"is_unique": null, "is_indexed": null}}]}))
        .unwrap();
        assert_eq!(made.fields[0].field, "title");
        assert!(new_collection(&json!({"collection": "posts", "fields": null})).is_ok());
        assert!(field_from_json(
            &json!({"field": "a", "type": "string", "schema": {"is_unique": null}})
        )
        .is_ok());
    }
}
