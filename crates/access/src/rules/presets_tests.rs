//! Tests of the check of presets when a grant is saved (issue #1310).
//!
//! The closest tests are those of the grant itself (`grants_tests.rs`), which is near 300 lines and whose project has a text field only,
//! and those of the write (`crates/access/src/presets_tests.rs`), which start from a grant that is saved already.

use crate::rules::{test_snapshot, GrantChange, GrantRequest};
use headla_core::model::key_kinds::{number, uuid};
use headla_core::model::types;
use headla_core::*;
use serde_json::{json, Map, Value};

/// The time of the check: 2026-01-01T00:00:00Z.
const NOW: i64 = 1_767_225_600;

const PERSON_ID: &str = "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60";

fn me() -> Value {
    json!({"_fn": "auth.uid"})
}

fn now() -> Value {
    json!({"_fn": "now"})
}

/// The project of the rule tests, whose articles have a field named after each type, a status with choices, a link to items with
/// UUID keys, and one field of each sort that no preset can fill; the public role is there too.
fn project() -> Snapshot {
    let mut snap = test_snapshot();
    let mut anon = snap.roles[0].clone();
    anon.id = ANON_ROLE.into();
    snap.roles.push(anon);
    let mut status = Field::new("status", FieldType::String);
    status.choices = vec!["draft".into(), "live".into()];
    status.required = true;
    let mut linked = Field::new("linked", FieldType::M2o);
    linked.related_key = Some(uuid::kind());
    let mut made = Field::new("made_at", FieldType::DateTime);
    made.kind = Some("date-created".into());
    let mut total = Field::new("total", FieldType::Integer);
    total.formula = Some("1 + 1".into());
    let order = Field::new("link_order", FieldType::Uuid);
    snap.collections[0].indexes = vec![Index {
        name: "pair".into(),
        fields: vec!["linked".into(), "m2o".into()],
        unique: true,
    }];
    let fields = &mut snap.collections[0].fields;
    fields.extend([status, linked, made, total, order]);
    fields.extend(types::shared().all().iter().map(|t| {
        let mut f = Field::new(t.id(), t.field_type());
        f.related_key = Some(number::kind());
        f
    }));
    snap
}

/// The request of the author's grant to add an article, with `presets`.
fn asked(presets: Value) -> GrantRequest<'static> {
    GrantRequest {
        role: "author",
        collection: "articles",
        privilege: "insert",
        effect: Some("allow"),
        columns: None,
        presets: Some(presets.as_object().cloned()),
    }
}

fn saved(asked: GrantRequest<'_>) -> ApiResult<Option<Map<String, Value>>> {
    GrantChange::check(&project(), asked, NOW).map(|g| g.presets.flatten())
}

/// Why the grant is refused.
fn refusal(asked: GrantRequest<'_>) -> String {
    match saved(asked) {
        Err(ApiError::InvalidPayload(m)) => m.to_string(),
        other => format!("not refused: {other:?}"),
    }
}

#[test]
fn presets_that_fit_are_saved_for_create_and_update_and_cleared_when_empty() {
    let presets = json!({"status": "draft", "title": me(), "dateTime": now()});
    for privilege in ["insert", "update"] {
        let grant = GrantRequest {
            privilege,
            ..asked(presets.clone())
        };
        assert_eq!(saved(grant), Ok(presets.as_object().cloned()));
    }
    let change = |g: GrantRequest<'_>| GrantChange::check(&project(), g, NOW).map(|g| g.presets);
    // Not mentioned: said so, and the stored ones are kept (issue #1411). Null and an empty object clear them.
    let mut silent = asked(Value::Null);
    silent.presets = None;
    assert_eq!(change(silent), Ok(None));
    assert_eq!(change(asked(Value::Null)), Ok(Some(None)));
    assert_eq!(change(asked(json!({}))), Ok(Some(None)));
    let other = json!({"status": "live"});
    assert_eq!(
        change(asked(other.clone())),
        Ok(Some(other.as_object().cloned()))
    );
}

#[test]
fn presets_on_a_deny_are_refused() {
    let with = |effect, presets| GrantRequest {
        effect,
        ..asked(presets)
    };
    for effect in [Some("deny"), None] {
        let said = refusal(with(effect, json!({"status": "draft"})));
        assert_eq!(said, "Only a grant that allows can have presets.");
        assert_eq!(saved(with(effect, json!({}))), Ok(None));
    }
}

#[test]
fn presets_on_read_or_delete_are_refused() {
    for privilege in ["select", "delete"] {
        let said = refusal(GrantRequest {
            privilege,
            ..asked(json!({"status": "draft"}))
        });
        assert_eq!(
            said,
            format!("Presets fill in what is written, so a grant for \"{privilege}\" can't have them; only insert and update can.")
        );
    }
}

#[test]
fn presets_on_a_system_area_are_refused() {
    let said = refusal(GrantRequest {
        collection: "headla:users",
        ..asked(json!({"status": "active"}))
    });
    let want = "\"headla:users\" is a system area, so a grant on it can't have presets.";
    assert_eq!(said, want);
}

#[test]
fn a_preset_for_an_unknown_field_is_refused() {
    let said = refusal(asked(json!({"status": "draft", "gone": 1})));
    assert_eq!(said, "Field \"gone\" doesn't exist in \"articles\".");
}

/// The refusal of a preset on `field`, whatever its value.
fn never(field: &str, why: &str) {
    for value in [json!(1), Value::Null, me()] {
        let said = refusal(asked(json!({ field: value })));
        let want = format!("Field \"{field}\" {why}, so it can't have a preset.");
        assert_eq!(said, want);
    }
}

#[test]
fn a_preset_for_the_key_is_refused() {
    never("id", "is the key of the item");
}

#[test]
fn a_preset_for_a_server_filled_field_is_refused() {
    let kinds = [
        "date-created",
        "date-updated",
        "user-created",
        "user-updated",
    ];
    for kind in kinds {
        let mut snap = project();
        let made = snap.collections[0].fields.iter_mut();
        made.filter(|f| f.field == "made_at")
            .for_each(|f| f.kind = Some(kind.into()));
        let got = GrantChange::check(&snap, asked(json!({"made_at": now()})), NOW);
        assert!(
            matches!(&got, Err(ApiError::InvalidPayload(m)) if m.contains("filled in by Headla")),
            "{kind}: {got:?}"
        );
    }
    never("made_at", "is filled in by Headla");
    never("link_order", "is filled in by Headla");
    never("total", "is worked out by a formula");
}

#[test]
fn a_preset_for_a_field_without_a_column_is_refused() {
    let without = types::shared().all().iter().filter(|t| !t.has_column());
    let without: Vec<&str> = without.map(|t| t.id()).collect();
    assert!(
        without.contains(&"m2m") && without.contains(&"o2m"),
        "{without:?}"
    );
    for field in without {
        never(field, "has no column of its own");
    }
}

/// For the type `id`: a value a preset can have and one it can't, and which of `auth.uid` and `now` it takes.
fn examples(id: &str) -> Option<(Value, Value, [bool; 2])> {
    Some(match id {
        "string" | "text" => (json!("a"), json!(["a"]), [true, false]),
        "integer" => (json!(3), json!(2.5), [false, false]),
        "float" => (json!("19.99"), json!("much"), [false, false]),
        "boolean" => (json!(false), json!("maybe"), [false, false]),
        "dateTime" => (json!("2026-01-31"), json!("soon"), [false, true]),
        "uuid" => (json!(PERSON_ID), json!("a"), [true, false]),
        "json" => (json!({"a": [1]}), json!({"_fn": "nope"}), [false, false]),
        "m2o" | "o2o" => (json!(4), json!({"name": "new"}), [false, false]),
        _ => return None,
    })
}

#[test]
fn a_preset_value_of_the_wrong_type_is_refused() {
    for t in types::shared().all().iter().filter(|t| t.has_column()) {
        let id = t.id();
        let (good, bad, [person, time]) =
            examples(id).unwrap_or_else(|| panic!("no example: {id}"));
        let ok = |v: &Value| saved(asked(json!({ id: v }))).is_ok();
        assert!(ok(&good) && !ok(&bad), "{id}");
        assert_eq!((ok(&me()), ok(&now())), (person, time), "{id}");
        assert!(refusal(asked(json!({ id: bad }))).contains(id), "{id}");
    }
    // The words of the check of a written value, choices and "required" included.
    for (value, what) in [
        (json!("gone"), "must be one of: draft, live"),
        (Value::Null, "can't be null"),
    ] {
        let want = format!("Value for field \"status\" in collection \"articles\" {what}.");
        assert_eq!(refusal(asked(json!({ "status": value }))), want);
    }
    assert!(saved(asked(json!({"title": null}))).is_ok());
}

#[test]
fn a_variable_that_presets_do_not_take_or_that_does_not_fit_is_refused_and_named() {
    let takes = "The preset of \"title\" must be a fixed value, {\"_fn\": \"auth.uid\"} or {\"_fn\": \"now\"}.";
    for call in [
        json!({"_fn": "now", "offset": "-7d"}),
        json!({"_fn": "today"}),
        json!({"_fn": "auth.role"}),
        json!({"_fn": "auth.uid", "more": 1}),
        json!({"_fn": 1}),
    ] {
        assert_eq!(refusal(asked(json!({ "title": call }))), takes);
    }
    let said = refusal(asked(json!({"integer": now()})));
    assert_eq!(said, "\"now\" does not fit the type of field \"integer\".");
    // A field with choices can't hold an id, and a link takes one only when the keys of its items can be the id of a person.
    let said = refusal(asked(json!({"status": me()})));
    assert_eq!(
        said,
        "\"auth.uid\" does not fit the type of field \"status\"."
    );
    assert!(saved(asked(json!({"linked": me()}))).is_ok());
}

#[test]
fn a_person_variable_on_the_public_role_is_refused() {
    let public = |presets| GrantRequest {
        role: ANON_ROLE,
        ..asked(presets)
    };
    let want = "The public role has no signed-in person, so the preset of \"title\" can't be \"auth.uid\".";
    assert_eq!(refusal(public(json!({"title": me()}))), want);
    let others = json!({"dateTime": now(), "status": "draft"});
    assert!(saved(public(others)).is_ok());
}

#[test]
fn more_than_fifty_presets_are_refused() {
    let mut snap = project();
    let names: Vec<String> = (0..51).map(|n| format!("f{n}")).collect();
    let fields = names.iter().map(|n| Field::new(n, FieldType::Integer));
    snap.collections[0].fields.extend(fields);
    let first = |n: usize| {
        let presets: Map<String, Value> =
            names[..n].iter().map(|f| (f.clone(), json!(1))).collect();
        GrantChange::check(&snap, asked(Value::Object(presets)), NOW)
            .map(|g| g.presets.flatten().map(|p| p.len()))
    };
    assert_eq!(first(50), Ok(Some(50)));
    let refused = ApiError::invalid_payload("A grant can have at most 50 presets.");
    assert_eq!(first(51), Err(refused));
}

#[test]
fn changing_the_grant_to_deny_drops_the_presets() {
    let deny = GrantRequest {
        effect: Some("deny"),
        presets: None,
        ..asked(Value::Null)
    };
    let done = GrantChange::check(&project(), deny, NOW).map(|g| (g.effect, g.presets));
    assert_eq!(done, Ok((Some("deny"), None)));
}

#[path = "presets_dates_tests.rs"]
mod dates;
