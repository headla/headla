//! Tests of the layout a field patch sets: its width, its section heading and whether the section folds (issue #284).

use super::*;
use crate::model::patch::apply_field;
use crate::testing::articles;
use serde_json::json;

// The closest test is `a_field_is_put_in_the_main_column_or_the_details_rail_and_null_goes_back_to_its_control` (patch_tests); it cannot be
// extended, because that file is at its length limit and this checks three more settings of the same kind.
#[test]
fn a_field_gets_a_width_and_a_section_heading_that_may_fold_and_each_is_checked() {
    let old = Field::new("title", FieldType::String);
    let change = |f: &Field, p: FieldPatch| apply_field(&articles(), f, &p);
    let put = |p: FieldPatch| change(&old, p);
    let width = |v: Value| {
        put(FieldPatch {
            width: Some(v),
            ..Default::default()
        })
    };
    assert_eq!(width(json!("half")).map(|f| f.width), Ok(Some(Width::Half)));
    assert_eq!(width(json!("full")).map(|f| f.width), Ok(Some(Width::Full)));
    assert_eq!(width(Value::Null).map(|f| f.width), Ok(None));
    for bad in [json!("third"), json!(2), json!("")] {
        assert!(
            matches!(width(bad.clone()), Err(ApiError::Invalid(l)) if l[0].field == "width"),
            "{bad}"
        );
    }
    let section = |v: Value, fold: Option<bool>| {
        put(FieldPatch {
            section: Some(v),
            collapsible: fold,
            ..Default::default()
        })
    };
    let made = section(json!("  Contact  "), Some(true)).expect("a heading is accepted");
    assert_eq!(made.section.as_deref(), Some("Contact"), "trimmed");
    assert!(made.collapsible);
    assert_eq!(
        section(json!("   "), None).map(|f| f.section),
        Ok(None),
        "empty is no heading"
    );
    // A heading of 80 characters is the longest; control characters are refused.
    assert!(section(json!("x".repeat(80)), None).is_ok());
    for bad in [json!("x".repeat(81)), json!("a\nb"), json!(5)] {
        assert!(
            matches!(section(bad.clone(), None), Err(ApiError::Invalid(l)) if l[0].field == "section"),
            "{bad}"
        );
    }
    // A group folds only under a heading: asking for it with none is refused, and taking the heading away takes the fold with it.
    let fold_alone = put(FieldPatch {
        collapsible: Some(true),
        ..Default::default()
    });
    assert!(matches!(fold_alone, Err(ApiError::Invalid(l)) if l[0].field == "collapsible"));
    let cleared = change(
        &made,
        FieldPatch {
            section: Some(Value::Null),
            ..Default::default()
        },
    )
    .expect("a null heading is accepted");
    assert!(cleared.section.is_none() && !cleared.collapsible);
    let kept = change(&made, FieldPatch::default()).expect("an empty patch is accepted");
    assert_eq!(
        kept.section.as_deref(),
        Some("Contact"),
        "no patch, no change"
    );
}
