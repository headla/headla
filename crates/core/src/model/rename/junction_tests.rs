//! The order of a junction's links keeps its key (issue #1840). The closest test is
//! `a_key_that_is_not_a_name_is_taken_or_is_the_same_is_refused_with_what_is_wrong` in `check_tests.rs`: that file is at the 300-line
//! limit, and the junction of its project has no unique pair and no `link_order`.

use super::fixture_tests::*;
use super::*;
use crate::model::{Field, FieldType, Index};

#[test]
fn the_link_order_of_a_junction_keeps_its_key_and_any_other_field_of_that_name_may_go() {
    let mut s = snap();
    let order = || Field::new("link_order", FieldType::Uuid);
    for c in &mut s.collections {
        if c.collection == "articles_tags" {
            c.indexes.push(Index {
                name: "pair".into(),
                fields: vec!["articles_id".into(), "tags_id".into()],
                unique: true,
            });
        }
        c.fields.push(order());
    }
    let refused = check(
        &s,
        &field_change("articles_tags", "link_order", "position"),
        0,
    );
    let said =
        "\"link_order\" keeps the order of the links of \"articles_tags\" and cannot be renamed.";
    assert_eq!(refused, Err(ApiError::invalid_payload(said)));
    for change in [
        field_change("articles", "link_order", "position"),
        field_change("articles_tags", "tags_id", "tag"),
        collection_change("articles_tags", "labels"),
    ] {
        assert_eq!(check(&s, &change, 0), Ok(()), "{change:?}");
    }
    // It keeps its key because Headla fills it in, as it does a field with a kind in any collection, and no other field.
    let filled =
        |collection: &str, f: &Field| f.filled_by_headla(s.collection(collection).unwrap());
    let mut stamp = Field::new("made", FieldType::DateTime);
    stamp.kind = Some("date-created".into());
    for (collection, f, by_headla) in [
        ("articles_tags", &order(), true),
        ("articles", &order(), false),
        ("articles", &stamp, true),
        (
            "articles_tags",
            &Field::new("other", FieldType::Uuid),
            false,
        ),
    ] {
        assert_eq!(
            filled(collection, f),
            by_headla,
            "{collection}: {}",
            f.field
        );
    }
}
