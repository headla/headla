//! Tests of the module next to this file.

use super::*;
use crate::app::state::FieldInfo;

fn field(name: &str, kind: &str, primary: bool) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: kind.into(),
        primary,
        ..Default::default()
    }
}

#[test]
fn the_boxes_offer_the_fields_with_a_column_of_a_type_an_index_helps() {
    let info = CollectionInfo {
        name: "posts".into(),
        fields: vec![
            field("id", "integer", true),
            field("status", "string", false),
            field("body", "text", false),
            field("meta", "json", false),
            field("tags", "m2m", false),
            field("author", "m2o", false),
        ],
        ..Default::default()
    };
    let names: Vec<String> = choices(&info).into_iter().map(|c| c.0).collect();
    assert_eq!(names, ["status", "author"]);
}

#[test]
fn the_fields_picked_keep_their_order_and_skip_the_empty_boxes() {
    let boxes = ["views".to_string(), String::new(), "status".to_string()];
    assert_eq!(picked(&boxes), ["views", "status"]);
    assert!(picked(&[String::new(), String::new()]).is_empty());
}

#[test]
fn a_phone_draws_the_fields_and_not_the_long_database_name_column() {
    // Closest test: the Fields table's `hidden_on_phone` columns (columns_tests.rs of the data table); this one checks the Indexes card's own set (issue #468).
    let on_phone = |deletes| {
        columns(deletes)
            .iter()
            .map(|c| !c.hidden_on_phone)
            .collect::<Vec<_>>()
    };
    assert_eq!(on_phone(true), [true, false, true]);
    assert_eq!(on_phone(false), [true, false]);
}

#[test]
fn a_box_is_named_by_its_field_label_or_its_number_while_empty() {
    // Closest test: the ones above test the boxes' choices; this one is the name the drop button of a box gets.
    let all = vec![("status".to_string(), "Status".to_string())];
    assert_eq!(dropped_label(&all, "status", 1), "Status");
    assert_eq!(dropped_label(&all, "", 2), "Field 3");
}

#[test]
fn an_index_is_named_by_the_labels_of_its_fields_not_their_keys() {
    // In the order of the index (issue #1980). The test that read the keys went with the text of the keys.
    let field = |key: &str, label: &str| FieldInfo {
        field: key.into(),
        label: label.into(),
        ..Default::default()
    };
    let info = CollectionInfo {
        fields: vec![field("long_key_x", "Course"), field("view_count", "")],
        ..Default::default()
    };
    let index = Index {
        name: "i".into(),
        fields: vec!["long_key_x".into(), "view_count".into(), "gone".into()],
        unique: true,
    };
    assert_eq!(labels_text(&info, &index), "Course, View count, Gone");
}
