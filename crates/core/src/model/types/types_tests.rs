//! Tests of the field type registry: every type has its entry, the names and aliases of the API, relations.

use super::fixture_tests::ALL;
use super::*;

// The closest test is `every_type_has_one_entry_and_the_ids_are_the_stored_names`; it cannot be extended because it is about names, and this is
// about how the filter builder treats the values of each type (issue #40).
#[test]
fn each_type_says_how_the_filter_builder_treats_its_values() {
    use FilterClass::*;
    let class = |name: &str| FieldType::from_api(name).map(FieldType::filter_class);
    for (name, want) in [
        ("string", Text),
        ("text", Text),
        ("uuid", Text),
        ("integer", Number),
        ("float", Number),
        ("dateTime", Date),
        ("boolean", Bool),
        ("m2o", Relation),
        ("o2o", Relation),
    ] {
        assert_eq!(class(name), Some(want), "{name}");
    }
}

#[test]
fn aliases_and_api_names() {
    assert_eq!(FieldType::from_api("bigInteger"), Some(FieldType::Integer));
    assert_eq!(FieldType::from_api("date"), Some(FieldType::DateTime));
    assert_eq!(FieldType::from_api("blob"), None);
    assert_eq!(FieldType::M2o.api_name(), "integer");
}

#[test]
fn every_type_has_one_entry_and_the_ids_are_the_stored_names() {
    assert!(shared().duplicate_ids().is_empty());
    for kind in ALL {
        let stored = serde_json::to_value(kind).unwrap_or_default();
        assert_eq!(Some(of(kind).id()), stored.as_str(), "{kind:?}");
        assert_eq!(of(kind).field_type(), kind);
    }
    assert_eq!(shared().all().len(), ALL.len());
    let listed: Vec<FieldType> = shared().all().iter().map(|t| t.field_type()).collect();
    assert_eq!(
        listed, ALL,
        "the list puts the relation types last, in their own order"
    );
}

#[test]
fn every_alias_of_the_api_is_read_as_its_type() {
    for (name, want) in [
        ("string", FieldType::String),
        ("csv", FieldType::String),
        ("hash", FieldType::String),
        ("text", FieldType::Text),
        ("integer", FieldType::Integer),
        ("bigInteger", FieldType::Integer),
        ("float", FieldType::Float),
        ("decimal", FieldType::Float),
        ("boolean", FieldType::Boolean),
        ("dateTime", FieldType::DateTime),
        ("timestamp", FieldType::DateTime),
        ("date", FieldType::DateTime),
        ("time", FieldType::DateTime),
        ("json", FieldType::Json),
        ("uuid", FieldType::Uuid),
        ("m2o", FieldType::M2o),
        ("o2m", FieldType::O2m),
        ("m2m", FieldType::M2m),
        ("o2o", FieldType::O2o),
        ("o2o-inverse", FieldType::O2oInverse),
    ] {
        assert_eq!(FieldType::from_api(name), Some(want), "{name}");
    }
}

#[test]
fn the_three_relation_types_are_relations_and_an_integer_can_become_a_many_to_one() {
    for kind in ALL {
        let relation = !matches!(
            kind,
            FieldType::String
                | FieldType::Text
                | FieldType::Integer
                | FieldType::Float
                | FieldType::Boolean
                | FieldType::DateTime
                | FieldType::Json
                | FieldType::Uuid
        );
        assert_eq!(kind.is_relation(), relation, "{kind:?}");
    }
    assert_eq!(FieldType::Integer.as_relation(), Some(FieldType::M2o));
    assert_eq!(FieldType::String.as_relation(), None);
}

#[test]
fn only_a_field_read_from_other_items_has_no_column() {
    for kind in ALL {
        let none = matches!(
            kind,
            FieldType::O2m | FieldType::M2m | FieldType::O2oInverse
        );
        assert_eq!(kind.has_column(), !none, "{kind:?}");
        assert_eq!(Field::new("x", kind).has_column(), !none, "{kind:?}");
    }
    assert_eq!(FieldType::O2m.api_name(), "alias");
    assert_eq!(FieldType::M2m.api_name(), "alias");
    assert_eq!(FieldType::O2oInverse.api_name(), "alias");
    assert_eq!(FieldType::O2o.api_name(), "integer");
}

// Closest test: `each_type_says_how_the_filter_builder_treats_its_values`; it is about the filter builder, and this is which types a hit of the
// global search shows a line of (issue #29 review: the line came from a hand-made list of types).
#[test]
fn a_hit_shows_a_line_of_its_text_only_for_the_text_types() {
    for kind in ALL {
        let text = matches!(kind, FieldType::String | FieldType::Text);
        assert_eq!(kind.shown_as_text(), text, "{kind:?}");
        // Only a long text may be found by its words through a full-text index (issue #293): a short text keeps its trigram index.
        assert_eq!(kind.by_words(), kind == FieldType::Text, "{kind:?}");
    }
}
