//! Tests of the item values as form text and back (`values.rs`).

use super::*;
use crate::util::option_label::option_label;
use headla_core::model::id_types::KeyKind;
use serde_json::json;

fn many(kind: &str) -> FieldInfo {
    FieldInfo {
        field: "tags".into(),
        kind: kind.into(),
        kinds: vec![kind.into()],
        ..FieldInfo::default()
    }
}

/// A field of `kind` that links to a collection whose keys are of `key` (issue #977).
fn linked(kind: &str, key: KeyKind) -> FieldInfo {
    FieldInfo {
        related_key: Some(key),
        ..many(kind)
    }
}

#[test]
fn the_keys_of_a_field_that_holds_many_are_a_list_in_the_form_and_a_list_of_numbers_in_the_body() {
    for kind in ["o2m", "m2m"] {
        let f = many(kind);
        assert_eq!(to_text(&f, &json!([2, 5])), r#"["2","5"]"#);
        assert_eq!(to_text(&f, &json!([])), "[]");
        assert_eq!(value_of(&f, r#"["2","5"]"#.into()), Ok(json!([2, 5])));
        assert_eq!(
            value_of(&f, "[]".into()),
            Ok(json!([])),
            "no items names the empty set"
        );
        assert_eq!(value_of(&f, String::new()), Ok(json!([])));
        assert!(value_of(&f, r#"["x y"]"#.into()).is_err());
        // A key of a text collection (issue #509) is kept as its text, in the form and in the body.
        assert_eq!(to_text(&f, &json!(["hall-a"])), r#"["hall-a"]"#);
        assert_eq!(value_of(&f, r#"["hall-a"]"#.into()), Ok(json!(["hall-a"])));
        assert!(value_of(&f, "7".into()).is_err());
        // The keys of a field linked to a text collection are text keys only (issue #977).
        let text = linked(kind, headla_core::model::key_kinds::text::kind());
        assert_eq!(value_of(&text, r#"["acme"]"#.into()), Ok(json!(["acme"])));
        assert!(value_of(&text, r#"["a b"]"#.into()).is_err());
        assert!(value_of(&text, r#"["acme","2"]"#.into()).is_err());
        assert!(value_of(
            &linked(kind, headla_core::model::key_kinds::number::kind()),
            r#"["acme"]"#.into()
        )
        .is_err());
    }
}

// The closest test is the one above, which is about the keys of linked items; these values are the field's own.
#[test]
fn a_decimal_is_written_out_in_the_form_and_a_json_value_stays_the_json_it_is() {
    assert_eq!(to_text(&many("float"), &json!(2e-6)), "0.000002");
    assert_eq!(to_text(&many("json"), &json!(2e-6)), "2e-6");
    assert_eq!(
        to_text(&many("json"), &json!([1, "a"])),
        "[\n  1,\n  \"a\"\n]"
    );
    // A value of another kind, on one line.
    assert_eq!(to_text(&many("string"), &json!([1, "a"])), r#"[1,"a"]"#);
}

#[test]
fn a_one_to_one_is_saved_as_its_key_an_item_to_make_or_nothing() {
    for kind in ["o2o", "o2o-inverse"] {
        let f = many(kind);
        assert_eq!(value_of(&f, "4".into()), Ok(json!(4)));
        assert_eq!(value_of(&f, String::new()), Ok(json!(null)));
        assert_eq!(
            value_of(&f, r#"{"bio":"x"}"#.into()),
            Ok(json!({"bio": "x"}))
        );
        assert!(value_of(&f, "x y".into()).is_err());
        assert!(value_of(&f, "{broken".into()).is_err());
        assert_eq!(value_of(&f, "hall-a".into()), Ok(json!("hall-a")));
        assert!(!f.automatic());
    }
    assert_eq!(to_text(&many("o2o-inverse"), &json!(5)), "5");
    assert_eq!(to_text(&many("o2o-inverse"), &json!(null)), "");
    // A link to one item of a text collection is its text key (issue #509).
    assert_eq!(value_of(&many("m2o"), "hall-a".into()), Ok(json!("hall-a")));
    // A link takes a key of the kind of its collection only (issue #977): `acme` is a key of a text collection, not of a number one.
    for kind in ["m2o", "o2o", "o2o-inverse"] {
        let text = linked(kind, headla_core::model::key_kinds::text::kind());
        assert_eq!(value_of(&text, "acme".into()), Ok(json!("acme")));
        assert!(value_of(&text, "a b".into()).is_err());
        assert!(
            value_of(&text, "7".into()).is_err(),
            "a number is not a text key"
        );
        assert!(value_of(
            &linked(kind, headla_core::model::key_kinds::number::kind()),
            "acme".into()
        )
        .is_err());
        assert_eq!(
            value_of(
                &linked(kind, headla_core::model::key_kinds::number::kind()),
                "7".into()
            ),
            Ok(json!(7))
        );
    }
}

#[test]
fn a_field_that_holds_many_is_saved_with_the_item_and_never_filled_in_by_the_server() {
    let f = many("m2m");
    assert!(!f.automatic() && f.holds_many());
    let info = CollectionInfo {
        name: "posts".into(),
        fields: vec![f],
        ..CollectionInfo::default()
    };
    let form = HashMap::from([("tags".to_string(), r#"["1"]"#.to_string())]);
    assert_eq!(
        payload(&info, &form, true, &[]),
        Ok(Item::of([("tags", json!([1]))]))
    );
    // A key of a UUID collection goes as its text, a number as a number (issue #286).
    let uuid = "0190c0de-0000-7000-8000-000000000042";
    let form = HashMap::from([("tags".to_string(), format!(r#"["2","{uuid}"]"#))]);
    assert_eq!(
        payload(&info, &form, true, &[]),
        Ok(Item::of([("tags", json!([2, uuid]))]))
    );
    assert_eq!(
        keys_text(&[json!(2), json!(uuid)]),
        format!(r#"["2","{uuid}"]"#)
    );
}

/// A text field with the rights of the person on it.
fn with_rights(name: &str, read: bool, create: bool, update: bool) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: "string".into(),
        rights: crate::app::state::FieldRights {
            read,
            create,
            update,
        },
        ..FieldInfo::default()
    }
}

// The closest test is `a_save_sends_only_the_fields_the_person_may_write_and_an_unread_one_only_when_typed`; it is about which fields
// go, and this one about a number between two steps of a slider that was in the item before (issue #270).
#[test]
fn a_number_off_the_scale_is_sent_back_untouched_and_refused_when_typed() {
    let level = FieldInfo {
        kind: "integer".into(),
        control: "slider".into(),
        control_options: json!({"step": 5.0}),
        ..with_rights("level", true, true, true)
    };
    let info = CollectionInfo {
        name: "articles".into(),
        fields: vec![level],
        ..CollectionInfo::default()
    };
    let form = HashMap::from([("level".to_string(), "42".to_string())]);
    let sent = |new, changed: &[String]| payload(&info, &form, new, changed);
    assert_eq!(
        sent(false, &[]),
        Ok(Item::of([("level", json!(42))])),
        "the item held it"
    );
    assert!(sent(false, &["level".to_string()]).is_err());
    assert!(sent(true, &[]).is_err());
}

// The closest test is `a_field_that_holds_many_is_saved_with_the_item_and_never_filled_in_by_the_server`; it sends every field of a
// form the person may write in full, and this one turns on the rights of the person and what was typed (issue #589).
#[test]
fn a_save_sends_only_the_fields_the_person_may_write_and_an_unread_one_only_when_typed() {
    let info = CollectionInfo {
        name: "articles".into(),
        fields: vec![
            with_rights("title", true, true, true),
            with_rights("note", false, true, true),
            with_rights("slug", true, true, false),
        ],
        ..CollectionInfo::default()
    };
    let form = HashMap::from([
        ("title".to_string(), "Hi".to_string()),
        ("note".to_string(), String::new()),
        ("slug".to_string(), "hi".to_string()),
    ]);
    // A saved item: the note left empty is not sent, nor the slug the person may not change.
    let saved = payload(&info, &form, false, &["title".to_string()]);
    assert_eq!(saved, Ok(Item::of([("title", json!("Hi"))])));
    // Typed text in the note is sent.
    let typed = HashMap::from([("note".to_string(), "Check".to_string())]);
    let both = payload(&info, &typed, false, &["note".to_string()]);
    assert_eq!(
        both,
        Ok(Item::of([("title", json!(null)), ("note", json!("Check"))]))
    );
    // A new item sends what the person may fill in; the slug may be filled in on a new item.
    let made = payload(
        &info,
        &form,
        true,
        &["title".to_string(), "slug".to_string()],
    );
    assert_eq!(
        made,
        Ok(Item::of([("title", json!("Hi")), ("slug", json!("hi"))]))
    );
    let refused = with_rights("title", true, false, true);
    let only = CollectionInfo {
        fields: vec![refused],
        ..info
    };
    assert_eq!(payload(&only, &form, true, &[]), Ok(Item::of([])));
}

// The closest test is `a_field_that_holds_many_is_saved_with_the_item_and_never_filled_in_by_the_server`; it is about what is saved, and this is
// about the words of an option in the list of a relation (issue #316).
#[test]
fn a_name_in_a_relation_list_has_a_number_only_when_another_item_has_the_same_name() {
    let names = vec!["Ada".to_string(), "Bo".to_string(), "Bo".to_string()];
    assert_eq!(option_label("Ada", "1", &names), "Ada");
    assert_eq!(option_label("Bo", "3", &names), "Bo (#3)");
}
