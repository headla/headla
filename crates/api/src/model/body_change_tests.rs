//! The changes of the data model (`PATCH /collections/{collection}`, `PATCH /fields/{collection}/{field}`) against the OpenAPI
//! document (issues #724, #820): a change requires nothing (what is left out stays), and the document describes exactly the
//! members the handler reads, in both directions, so a client built from the document can set every member the handler applies
//! and sends nothing the handler drops. Moved here from `body_schema_tests`, which holds the bodies that make something and the helpers that build a body from the document.

use super::body_schema_tests::{body_of, example, resolved};
use super::dto::{collection_patch, field_from_json, field_patch, new_collection};
use crate::http::openapi::ApiDoc;
use headla_services::{CollectionPatch, FieldPatch};
use serde_json::{json, Value};
use utoipa::OpenApi;

/// For every part of a change (`meta`, `schema`) and every member the document describes in it: its name and a body that sets
/// that member alone.
fn one_member_changes(doc: &Value, schema: &Value) -> Vec<(String, Value)> {
    let mut out = vec![];
    for (part, of_part) in resolved(doc, schema)["properties"]
        .as_object()
        .into_iter()
        .flatten()
    {
        for (name, member) in resolved(doc, of_part)["properties"]
            .as_object()
            .into_iter()
            .flatten()
        {
            out.push((
                format!("{part}.{name}"),
                json!({part: {name: example(doc, member)}}),
            ));
        }
    }
    out
}

/// Each member `PATCH /collections/{collection}` reads, by the name the document gives it, and whether `body` sets it. The
/// destructuring names every member of the handler's result, so a member the handler starts to read fails to build until it
/// is listed here, and the test then asks the document for it (issue #820).
fn collection_read(body: &Value) -> Vec<(String, bool)> {
    let CollectionPatch {
        icon,
        color,
        description,
        is_single,
        title_field,
        label,
        group,
        sort,
        singular,
        plural,
        id_type,
        search_language,
    } = collection_patch(body).unwrap_or_default();
    let texts = [
        ("icon", icon),
        ("color", color),
        ("description", description),
        ("label", label),
        ("group", group),
        ("singular", singular),
        ("plural", plural),
        ("id_type", id_type),
        ("search_language", search_language),
    ];
    let mut read: Vec<_> = texts.map(|(n, v)| (n, v.is_some())).into();
    read.extend([
        ("is_single", is_single.is_some()),
        ("title_field", title_field.is_some()),
        ("sort", sort.is_some()),
    ]);
    read.into_iter().map(|(n, set)| (meta(n), set)).collect()
}

/// `meta.<name>`, as a member of a change is named.
fn meta(name: &str) -> String {
    format!("meta.{name}")
}

/// Each member `PATCH /fields/{collection}/{field}` reads, by the name the document gives it, and whether `body` sets it.
fn field_read(body: &Value) -> Vec<(String, bool)> {
    let FieldPatch {
        required,
        readonly,
        hidden,
        searchable,
        full_text,
        help_text,
        choices,
        default_value,
        unique,
        index,
        control,
        control_options,
        format,
        format_options,
        label,
        place,
        width,
        section,
        collapsible,
        formula,
        rules,
        relation_properties,
    } = field_patch(body).unwrap_or_default();
    let flags = [("required", required), ("readonly", readonly)];
    let flags = flags
        .into_iter()
        .chain([("hidden", hidden), ("searchable", searchable)])
        .chain([("full_text", full_text), ("collapsible", collapsible)]);
    let values = [
        ("options", choices),
        ("control", control),
        ("format", format),
    ];
    let values = values.into_iter().chain([
        ("control_options", control_options),
        ("format_options", format_options),
        ("place", place),
        ("width", width),
        ("section", section),
        ("formula", formula),
        ("rules", rules),
    ]);
    let texts = [("help_text", help_text), ("label", label)];
    let mut read: Vec<_> = flags.map(|(n, v)| (meta(n), v.is_some())).collect();
    read.extend(values.map(|(n, v)| (meta(n), v.is_some())));
    read.extend(texts.map(|(n, v)| (meta(n), v.is_some())));
    read.extend(
        [
            ("schema.default_value", default_value.is_some()),
            ("schema.is_unique", unique.is_some()),
            ("schema.is_indexed", index.is_some()),
            ("schema.foreign_key_table", !relation_properties.is_empty()),
        ]
        .map(|(n, set)| (n.to_string(), set)),
    );
    read
}

// Closest test: `a_body_built_from_the_document_is_accepted_and_one_without_a_required_member_is_not`. A change requires
// nothing (what is left out stays), so its check that removing a required member is refused cannot hold here; this one checks
// instead that the document and the handler name the same members, in both directions, comparing the members the handler
// parses (not their printed form).
#[test]
fn a_change_requires_nothing_and_the_document_describes_exactly_the_members_the_handler_reads() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    type Read = fn(&Value) -> Vec<(String, bool)>;
    let routes: [(&str, Read); 2] = [
        ("/collections/{collection}", collection_read),
        ("/fields/{collection}/{field}", field_read),
    ];
    for (path, read) in routes {
        let schema = body_of(&doc, "patch", path);
        let required = &resolved(&doc, &schema)["required"];
        assert!(
            required.as_array().is_none_or(Vec::is_empty),
            "PATCH {path} requires {required}"
        );
        let members = one_member_changes(&doc, &schema);
        let mut described: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
        let nothing = read(&json!({}));
        let mut handled: Vec<&str> = nothing.iter().map(|(n, _)| n.as_str()).collect();
        described.sort();
        handled.sort();
        assert_eq!(described, handled, "PATCH {path}: document and handler");
        assert!(nothing.iter().all(|(_, set)| !set), "PATCH {path}");
        for (name, body) in &members {
            let set: Vec<_> = read(body).into_iter().filter(|(_, s)| *s).collect();
            assert_eq!(set, [(name.clone(), true)], "PATCH {path}: {body}");
        }
    }
}

/// Does `member` of `schema` allow `null`?
fn may_be_null(doc: &Value, schema: &Value, member: &str) -> bool {
    let of = &resolved(doc, schema)["properties"][member];
    let choices = of["oneOf"].as_array().into_iter().flatten();
    choices.chain([of]).any(|c| c["type"] == "null")
}

// Closest test: `a_change_requires_nothing_and_the_document_describes_exactly_the_members_the_handler_reads`, which reads one
// route's members at a time; this one compares the same member of two routes, which that loop does not hold side by side.
#[test]
fn a_new_field_and_a_change_describe_their_schema_alike() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let new = body_of(&doc, "post", "/fields/{collection}");
    let change = body_of(&doc, "patch", "/fields/{collection}/{field}");
    assert!(may_be_null(&doc, &new, "schema"), "POST takes schema: null");
    assert!(
        may_be_null(&doc, &change, "schema"),
        "PATCH takes schema: null"
    );
    assert!(field_patch(&json!({"schema": null})).is_ok_and(|p| p.default_value.is_none()));
}

// Closest test: `a_change_requires_nothing_and_the_document_describes_exactly_the_members_the_handler_reads`, which builds its
// bodies from the document. It cannot be extended: it never sends a body as the admin writes it (a shape of `headla-wire`), the
// older forms a client may still use, or a member of the wrong type, and those are what reading the bodies as shapes must keep
// (issue #233).
#[test]
fn the_bodies_the_admin_writes_the_older_forms_and_a_wrong_type_are_read_as_the_shapes() {
    use headla_wire::model_field::{FieldChange, FieldMetaChange, FieldSchemaChange};
    let admin = FieldChange {
        meta: FieldMetaChange {
            required: Some(true),
            control: Some(None),
            ..FieldMetaChange::default()
        },
        schema: Some(FieldSchemaChange {
            is_unique: Some(true),
            default_value: Some(None),
            ..FieldSchemaChange::default()
        }),
    };
    let read = field_patch(&serde_json::to_value(&admin).unwrap()).unwrap();
    assert_eq!(
        (read.required, read.unique, read.index),
        (Some(true), Some(true), None)
    );
    assert_eq!(
        (read.control, read.default_value),
        (Some(Value::Null), Some(Value::Null))
    );
}

// Closest test: the one above, which reads the bodies the admin writes; the older forms are the other half of what the shapes keep.
#[test]
fn the_older_forms_of_a_body_are_converted_and_a_wrong_type_is_refused() {
    use headla_wire::model_change::{CollectionChange, CollectionMetaChange};
    // The older form: members at the top of the body, `unique` for `is_unique`, the choices as one text or as objects.
    let flat = field_patch(&json!({"hidden": true, "unique": true, "choices": "a, b"})).unwrap();
    assert_eq!(
        (flat.hidden, flat.unique, flat.choices),
        (Some(true), Some(true), Some(json!(["a", "b"])))
    );
    let objects = json!({"meta": {"options": {"choices": [{"value": "x", "text": "X"}, "y"]}}});
    assert_eq!(
        field_patch(&objects).unwrap().choices,
        Some(json!(["x", "y"]))
    );
    let flat = collection_patch(&json!({"icon": "box", "title_field": null})).unwrap();
    assert_eq!(
        (flat.icon.as_deref(), flat.title_field),
        (Some("box"), Some(None))
    );
    let wrapped = CollectionChange {
        meta: CollectionMetaChange {
            sort: Some(3),
            ..CollectionMetaChange::default()
        },
    };
    assert_eq!(
        collection_patch(&serde_json::to_value(wrapped).unwrap())
            .unwrap()
            .sort,
        Some(3)
    );
    // A member of the wrong type is a 400 that says so, not a member that is dropped.
    assert!(collection_patch(&json!({"meta": {"sort": "high"}})).is_err());
    assert!(field_patch(&json!({"meta": {"required": "yes"}})).is_err());
    // It repeats at most 64 characters of the text that was sent (issue #1685).
    let long = json!({"meta": {"sort": "k".repeat(1_000_000)}});
    let said = collection_patch(&long).err().map(|e| e.to_string());
    let told = format!("string \"{}…\", expected i64", "k".repeat(64));
    assert!(said.is_some_and(|m| m.contains(&told) && m.len() < 300));
}

// Closest test: the one above, which reads the changes; a new collection and a new field are the bodies that make something.
#[test]
fn the_bodies_that_make_a_collection_and_a_field_are_read_as_the_shapes() {
    use headla_wire::model_change::NewCollection;
    use headla_wire::model_field::FieldBody;
    let new = NewCollection {
        collection: "posts".into(),
        fields: vec![FieldBody {
            field: "title".into(),
            ..FieldBody::default()
        }],
        ..NewCollection::default()
    };
    let made = new_collection(&serde_json::to_value(new).unwrap()).unwrap();
    assert_eq!(
        (made.name.as_str(), made.fields[0].field.as_str()),
        ("posts", "title")
    );
    let auto = field_from_json(
        &json!({"field": "made", "type": "dateTime", "meta": {"kind": "date-created"}}),
    )
    .unwrap();
    assert_eq!(auto.kind.as_deref(), Some("date-created"));
    assert!(
        field_from_json(&json!({"type": "string"})).is_err(),
        "a new field names itself"
    );
}
