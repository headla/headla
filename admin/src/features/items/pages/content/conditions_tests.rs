//! Tests of what the filter builder offers: the conditions that fit a field, how many values each takes, and when a condition can be added.

use super::*;

fn field(kind: &str, choices: &[&str]) -> FieldInfo {
    FieldInfo {
        field: "f".into(),
        kind: kind.into(),
        choices: choices.iter().map(|c| c.to_string()).collect(),
        ..FieldInfo::default()
    }
}

fn ops(class: Class) -> Vec<&'static str> {
    conditions(class).iter().map(|c| c.op).collect()
}

#[test]
fn the_conditions_depend_on_what_the_values_of_the_field_are() {
    assert_eq!(class_of(&field("string", &[])), Class::Text);
    assert_eq!(class_of(&field("string", &["draft"])), Class::Choice);
    assert_eq!(class_of(&field("integer", &[])), Class::Number);
    assert_eq!(class_of(&field("float", &[])), Class::Number);
    assert_eq!(class_of(&field("dateTime", &[])), Class::Date);
    assert_eq!(class_of(&field("boolean", &[])), Class::Bool);
    assert_eq!(class_of(&field("m2o", &[])), Class::Relation(None));
    // A one-to-one is a link to one item too (issue #1165).
    assert_eq!(class_of(&field("o2o", &[])), Class::Relation(None));
    // Words are not compared with < or >, and a number is not "contained" in; a yes or no has no "starts with".
    assert!(ops(Class::Text).contains(&"_contains_any_case") && !ops(Class::Text).contains(&"_gt"));
    assert!(
        ops(Class::Number).contains(&"_between")
            && !ops(Class::Number).contains(&"_contains_any_case")
    );
    assert!(ops(Class::Date).contains(&LAST_DAYS) && ops(Class::Date).contains(&"_lt"));
    assert_eq!(ops(Class::Choice)[..3], ["_eq", "_neq", "_in"]);
    assert_eq!(ops(Class::Bool), ["_eq", "_is_null"]);
    assert_eq!(ops(Class::Relation(None)), ["_eq", "_in", "_is_null"]);
    // Every condition is an operator the filter language has, or "in the last days".
    for class in [
        Class::Text,
        Class::Number,
        Class::Date,
        Class::Choice,
        Class::Bool,
        Class::Relation(None),
    ] {
        for c in conditions(class) {
            let known = headla_core::items::operators::shared().get(c.op).is_some();
            assert!(known || c.op == LAST_DAYS, "{}", c.op);
            assert!(
                !c.label().is_empty() && !c.label().starts_with("items-filter-"),
                "{}",
                c.op
            );
        }
    }
}

#[test]
fn a_condition_can_be_added_only_with_the_values_it_needs_and_of_the_kind_of_the_field() {
    let v = |items: &[&str]| -> Vec<String> { items.iter().map(|s| s.to_string()).collect() };
    assert!(!is_valid(Class::Text, "_contains_any_case", &v(&[])));
    assert!(!is_valid(Class::Text, "_contains_any_case", &v(&["  "])));
    assert!(is_valid(Class::Text, "_contains_any_case", &v(&["api"])));
    assert!(
        is_valid(Class::Text, "_is_null", &v(&[])),
        "is empty needs no value"
    );
    assert!(!is_valid(Class::Number, "_lt", &v(&["abc"])));
    assert!(is_valid(Class::Number, "_lt", &v(&["12.5"])));
    assert!(!is_valid(Class::Number, "_between", &v(&["1"])));
    assert!(is_valid(Class::Number, "_between", &v(&["1", "9"])));
    assert!(!is_valid(Class::Date, "_gt", &v(&["tomorrow"])));
    assert!(is_valid(Class::Date, "_gt", &v(&["2026-11-30"])));
    assert!(!is_valid(Class::Date, LAST_DAYS, &v(&["0"])));
    assert!(is_valid(Class::Date, LAST_DAYS, &v(&["7"])));
    assert!(!is_valid(Class::Choice, "_in", &v(&[])));
    assert!(is_valid(Class::Choice, "_in", &v(&["draft", "archived"])));
    assert!(!is_valid(Class::Bool, "_eq", &v(&["maybe"])));
    assert!(is_valid(Class::Bool, "_eq", &v(&["true"])));
    assert!(!is_valid(Class::Relation(None), "_eq", &v(&["x y"])));
    // A link to an item of a text collection is filtered by its text key (issue #509).
    assert!(is_valid(Class::Relation(None), "_eq", &v(&["hall-a"])));
    assert!(is_valid(Class::Relation(None), "_eq", &v(&["3"])));
    // A link whose collection's kind of key is known takes only keys of that kind, as the server does.
    use headla_core::model::id_types::KeyKind;
    let uuid = "0190c0de-0000-7000-8000-000000000001";
    let fits = |k: KeyKind, s: &str| is_valid(Class::Relation(Some(k)), "_in", &v(&[s]));
    assert!(
        fits(headla_core::model::key_kinds::text::kind(), "hall-a")
            && !fits(headla_core::model::key_kinds::text::kind(), "3")
    );
    assert!(
        fits(headla_core::model::key_kinds::text::kind(), "acme")
            && !fits(headla_core::model::key_kinds::text::kind(), "a b"),
        "issue #977"
    );
    assert!(
        fits(headla_core::model::key_kinds::number::kind(), "3")
            && !fits(headla_core::model::key_kinds::number::kind(), "hall-a")
    );
    assert!(
        fits(headla_core::model::key_kinds::uuid::kind(), uuid)
            && !fits(headla_core::model::key_kinds::uuid::kind(), "hall-a")
            && !fits(headla_core::model::key_kinds::uuid::kind(), "3")
    );
}

// The closest test is `a_condition_can_be_added_only_with_the_values_it_needs_and_of_the_kind_of_the_field`; it cannot be extended
// because it is at the 50-line limit, and this check builds its field from a server answer instead of a hand-made class.
#[test]
fn a_link_whose_server_names_its_kind_of_key_is_filtered_by_keys_of_that_kind_only() {
    // Every link the server answers names its kind (issue #1028), also for a collection the admin does not see, so its filter takes
    // keys of that kind only: the any-key fallback is left for a server that names none.
    let mut wire = headla_wire::model::Field {
        field_type: "m2o".into(),
        ..Default::default()
    };
    wire.meta.kind = Some(vec!["m2o".into()]);
    wire.schema.foreign_key_table = Some("halls".into());
    wire.schema.related_key = Some("number".into());
    let hall = class_of(&FieldInfo::from_wire(&wire));
    let one = |s: &str| vec![s.to_string()];
    assert!(!is_valid(hall, "_eq", &one("hall-a")));
    assert!(is_valid(hall, "_eq", &one("3")));
}

// The closest test is `a_link_whose_server_names_its_kind_of_key_is_filtered_by_keys_of_that_kind_only`; it cannot be extended, because it
// asks whether a value may be added, and this reads the values of a filter that is there already (issue #1165).
#[test]
fn the_keys_of_a_filter_on_a_link_have_one_spelling_and_a_list_names_each_once() {
    let on = |kind: &str, op: &str, values: &[&str]| {
        let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
        values_on(&Filter::of("f", op, &values, 0), &field(kind, &[]))
    };
    assert_eq!(on("m2o", "_eq", &["007"]), ["7"]);
    assert_eq!(on("o2o", "_eq", &[" 7 "]), ["7"]);
    let upper = "0190C0DE-0000-7000-8000-00000000000A";
    assert_eq!(
        on("m2o", "_in", &["7", upper, "007", "hall-a"]),
        ["7", "0190c0de-0000-7000-8000-00000000000a", "hall-a"]
    );
    assert_eq!(on("m2o", "_between", &["7", "007"]), ["7", "7"]);
    assert_eq!(on("m2o", "_eq", &["no key!"]), ["no key!"]);
    // Only a link has keys: a number or a text is what was typed.
    assert_eq!(on("integer", "_in", &["007", "007"]), ["007", "007"]);
    assert_eq!(on("string", "_eq", &[" 7 "]), [" 7 "]);
}

#[test]
fn a_new_filter_starts_on_a_field_that_is_not_the_key_and_not_hidden() {
    let mut stamp = field("dateTime", &[]);
    stamp.field = "date_created".into();
    stamp.hidden = true;
    let mut key = field("integer", &[]);
    key.field = "id".into();
    key.primary = true;
    let mut title = field("string", &[]);
    title.field = "title".into();
    let info = CollectionInfo {
        fields: vec![key, stamp, title],
        ..CollectionInfo::default()
    };
    assert_eq!(first_field(&info).map(|f| f.field.as_str()), Some("title"));
    let offered: Vec<&str> = filterable(&info).iter().map(|f| f.field.as_str()).collect();
    assert_eq!(offered, ["id", "title"]);
}

// The closest test is `the_conditions_depend_on_what_the_values_of_the_field_are`; it cannot be extended because it holds one field, and this
// needs a list with a field the person may not read (issue #586).
#[test]
fn a_filter_offers_no_field_the_person_may_not_read() {
    let blocked = FieldInfo {
        field: "secret".into(),
        kind: "string".into(),
        rights: crate::app::state::FieldRights {
            read: false,
            ..Default::default()
        },
        ..FieldInfo::default()
    };
    let open = FieldInfo {
        field: "title".into(),
        kind: "string".into(),
        ..FieldInfo::default()
    };
    let info = CollectionInfo {
        fields: vec![blocked, open],
        ..Default::default()
    };
    assert_eq!(first_field(&info).map(|f| f.field.as_str()), Some("title"));
    let names: Vec<&str> = filterable(&info).iter().map(|f| f.field.as_str()).collect();
    assert_eq!(names, ["title"]);
}
