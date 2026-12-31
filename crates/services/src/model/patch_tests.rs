//! Tests of the changes a patch may make to collections and fields.

use super::super::fields::fill_value;
use super::*;
use crate::testing::articles;
use serde_json::json;

#[test]
fn primary_key_stays_fixed() {
    let p = FieldPatch {
        required: Some(true),
        unique: Some(true),
        ..Default::default()
    };
    let f = apply_field(&articles(), &Field::primary_key(), &p).expect("the key is patched");
    assert!(!f.required && f.readonly && !f.unique);
    let t = apply_field(
        &articles(),
        &Field::new("tags", FieldType::Json),
        &FieldPatch {
            hidden: Some(true),
            choices: Some(json!("a, b")),
            ..Default::default()
        },
    )
    .expect("a hidden json field is patched");
    assert!(t.hidden);
    assert_eq!(t.choices, vec!["a", "b"]);
    // Review of #239: the pk's help sent back translated is saved in English; a person's own field keeps the same words, also
    // when its help until now equals the English text (issue #1240), and the pk's own help is known when a person changed it.
    let pk = Field::primary_key();
    let arabic =
        headla_core::i18n::builtin::field_help("ar", Some("field-help-primary-key"), &pk.help_text);
    let help = FieldPatch {
        help_text: Some(arabic.clone()),
        ..Default::default()
    };
    let saved = |f: &Field| {
        let patched = apply_field(&articles(), f, &help);
        patched.map(|f| f.help_text).ok()
    };
    assert_eq!(saved(&pk), Some(pk.help_text.clone()));
    let mut note = Field::new("note", FieldType::String);
    assert_eq!(saved(&note), Some(arabic.clone()));
    note.help_text = pk.help_text.clone();
    assert_eq!(saved(&note), Some(arabic));
    let mut changed = Field::primary_key();
    changed.help_text = "The number of the article".into();
    assert_eq!(saved(&changed), Some(pk.help_text));
}

#[test]
fn a_collection_gets_a_folder_and_a_place_in_the_sidebar_and_both_are_checked() {
    let c = Collection {
        collection: "articles".into(),
        ..Default::default()
    };
    let patch = |group: Option<&str>, sort: Option<i64>| CollectionPatch {
        group: group.map(String::from),
        sort,
        ..Default::default()
    };
    let made = apply_collection(&c, &patch(Some("  Writing "), Some(7))).unwrap_or_default();
    assert_eq!((made.group.as_deref(), made.sort), (Some("Writing"), 7));
    let cleared = apply_collection(&made, &patch(Some(" "), None)).unwrap_or_default();
    assert_eq!(
        (cleared.group, cleared.sort),
        (None, 7),
        "an empty name is no folder, and a patch without a place leaves it"
    );
    // The names of one item and of several (issue #316) are trimmed text; empty is none.
    let names = |one: &str, many: &str| CollectionPatch {
        singular: Some(one.into()),
        plural: Some(many.into()),
        ..Default::default()
    };
    let named = apply_collection(&c, &names(" Article ", "Articles")).unwrap_or_default();
    assert_eq!(
        (named.singular.as_deref(), named.plural.as_deref()),
        (Some("Article"), Some("Articles"))
    );
    let unnamed = apply_collection(&named, &names(" ", "")).unwrap_or_default();
    assert_eq!((unnamed.singular, unnamed.plural), (None, None));
    // The longest noun, folder and label are accepted (the closest cases, below, are one character longer).
    assert!(apply_collection(&c, &names(&"x".repeat(40), "")).is_ok());
    assert!(apply_collection(&c, &patch(Some(&"x".repeat(60)), None)).is_ok());
    assert!(check_label(&"x".repeat(100)).is_ok() && check_label(&"x".repeat(101)).is_err());
    for (bad, field) in [
        (names(&"x".repeat(41), ""), "singular"),
        (names("", "a\nb"), "plural"),
        (patch(Some(&"x".repeat(61)), None), "group"),
        (patch(Some("a\nb"), None), "group"),
        (patch(None, Some(-1)), "sort"),
        (patch(None, Some(10_001)), "sort"),
    ] {
        match apply_collection(&c, &bad) {
            Err(ApiError::Invalid(list)) => assert_eq!(list[0].field, field),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn collection_title_field_must_exist() {
    let c = Collection {
        collection: "articles".into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    let ok = apply_collection(
        &c,
        &CollectionPatch {
            title_field: Some(Some(" title ".into())),
            ..Default::default()
        },
    );
    assert_eq!(
        ok.ok().and_then(|c| c.title_field).as_deref(),
        Some("title")
    );
    let bad = apply_collection(
        &c,
        &CollectionPatch {
            title_field: Some(Some("nope".into())),
            ..Default::default()
        },
    );
    assert!(bad.is_err());
    let cleared = apply_collection(
        &c,
        &CollectionPatch {
            title_field: Some(None),
            ..Default::default()
        },
    );
    assert_eq!(cleared.ok().map(|c| c.title_field), Some(None));
}

#[test]
fn new_columns_are_filled() {
    let mut made = Field::new("made", FieldType::DateTime);
    made.kind = Some("date-created".into());
    assert_eq!(fill_value(&made), Some(ColumnValue::Now));
    let mut views = Field::new("views", FieldType::Integer);
    assert_eq!(fill_value(&views), None);
    views.default_value = json!(0);
    assert_eq!(
        fill_value(&views),
        Some(ColumnValue::Value(json!(0).into()))
    );
}

#[test]
fn a_patch_sets_icon_and_colour_or_is_refused() {
    let c = Collection {
        collection: "articles".into(),
        ..Default::default()
    };
    let p = CollectionPatch {
        icon: Some("book-open".into()),
        color: Some("#E8590C".into()),
        ..Default::default()
    };
    let out = apply_collection(&c, &p).unwrap_or_default();
    assert_eq!(
        (out.icon.as_str(), out.color.as_str()),
        ("book-open", "#E8590C")
    );
    let bad = CollectionPatch {
        color: Some("red".into()),
        ..Default::default()
    };
    assert!(apply_collection(&c, &bad).is_err());
    // The search language (issue #293): a plain name is kept, empty is `simple`, anything else is refused under its own key.
    let lang = |l: &str| CollectionPatch {
        search_language: Some(l.into()),
        ..Default::default()
    };
    let english = apply_collection(&c, &lang(" english ")).unwrap_or_default();
    assert_eq!(
        (english.search_language.as_str(), english.icon.as_str()),
        ("english", "")
    );
    let back = apply_collection(&english, &lang("")).unwrap_or_default();
    assert_eq!(back.search_language, "simple");
    let refused = apply_collection(&c, &lang("English; DROP"))
        .err()
        .map(|e| e.field_errors())
        .unwrap_or_default();
    assert_eq!(
        refused.first().map(|e| e.field.as_str()),
        Some("search_language")
    );
}

#[test]
fn an_index_is_turned_on_and_off_by_a_patch_and_refused_where_it_cannot_be() {
    let views = Field::new("views", FieldType::Integer);
    let on = apply_field(
        &articles(),
        &views,
        &FieldPatch {
            index: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(on.index);
    let off = apply_field(
        &articles(),
        &on,
        &FieldPatch {
            index: Some(false),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!off.index);
    let kept = apply_field(&articles(), &on, &FieldPatch::default()).unwrap();
    assert!(kept.index, "a patch that does not name it leaves it");
    for (kind, name) in [(FieldType::Text, "body"), (FieldType::Json, "meta")] {
        let bad = apply_field(
            &articles(),
            &Field::new(name, kind),
            &FieldPatch {
                index: Some(true),
                ..Default::default()
            },
        );
        assert!(bad.is_err(), "{name}");
    }
    let id = apply_field(
        &articles(),
        &Field::primary_key(),
        &FieldPatch {
            index: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!id.index, "the primary key has its own index");
}

#[test]
fn a_field_that_becomes_unique_gives_up_its_index_unless_both_are_asked_for() {
    let mut indexed = Field::new("slug", FieldType::String);
    indexed.index = true;
    let unique = apply_field(
        &articles(),
        &indexed,
        &FieldPatch {
            unique: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(unique.unique && !unique.index);
    let both = apply_field(
        &articles(),
        &indexed,
        &FieldPatch {
            unique: Some(true),
            index: Some(true),
            ..Default::default()
        },
    );
    assert!(both.is_err());
}

// The closest test is `a_collection_gets_a_folder_and_a_place_in_the_sidebar_and_both_are_checked`; it cannot be extended, because
// that one patches a collection and this patches the place of a field in the item form (issue #495).
#[test]
fn a_field_is_put_in_the_main_column_or_the_details_rail_and_null_goes_back_to_its_control() {
    let old = Field::new("status", FieldType::String);
    let put = |v: Value| FieldPatch {
        place: Some(v),
        ..Default::default()
    };
    let made = apply_field(&articles(), &old, &put(json!("details"))).expect("details is a place");
    assert_eq!(made.place, Some(Place::Details));
    let cleared = apply_field(&articles(), &made, &put(Value::Null)).expect("null is accepted");
    assert_eq!(cleared.place, None, "null is the place of the control");
    assert_eq!(check_place(&Value::Null), Ok(None));
    assert_eq!(check_place(&json!("main")), Ok(Some(Place::Main)));
    let control = FieldPatch {
        control: Some(json!("")), // the control of the type, as null is
        ..Default::default()
    };
    let own = apply_field(&articles(), &made, &control).map(|f| f.control);
    assert_eq!(own, Ok(None));
    let kept = apply_field(&articles(), &made, &FieldPatch::default())
        .expect("an empty patch is accepted");
    assert_eq!(kept.place, Some(Place::Details), "no patch, no change");
    for bad in [json!("side"), json!(3), json!("")] {
        match apply_field(&articles(), &old, &put(bad.clone())) {
            Err(ApiError::Invalid(list)) => assert_eq!(list[0].field, "place", "{bad}"),
            other => panic!("{bad}: {other:?}"),
        }
    }
}
