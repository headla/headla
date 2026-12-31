//! Tests of how the activity tells the things of Headla's own that have no name: a permission, and "a user" in a sentence (issue #1574).

use super::*;

fn entry() -> Entry {
    let shape = serde_json::json!({"id": 1, "action": "update", "timestamp": "", "collection": "c", "item": "1"});
    serde_json::from_value(shape).expect("the entry")
}

// The closest test is `an_item_with_no_name_is_told_by_its_short_id_and_a_named_one_keeps_its_name` (`rows_tests.rs`, full at its 300 lines); it is
// about an id that has no name, and the item of a permission is three parts in one text (issue #1574).
#[test]
fn a_permission_is_told_by_its_area_and_action_and_the_export_keeps_the_whole_item() {
    let item = "067323fe-85dd-4999-b049-189a581b4814:headla:settings:update";
    let grant = |item: &str| Entry {
        collection: "grants".into(),
        item: item.into(),
        ..entry()
    };
    let r = row_of(&grant(item), None, &[], None);
    assert_eq!(r.title, "system updated a permission");
    let in_panel = ("Item".to_string(), "Project settings: Edit".to_string());
    assert!(r.details.contains(&in_panel), "{:?}", r.details);
    assert_eq!(r.text[3], item, "the export names the role too");
    let of_content = grant("067323fe-85dd-4999-b049-189a581b4814:site_settings:select");
    let r = row_of(&of_content, None, &[], None);
    let in_panel = ("Item".to_string(), "Site settings: See".to_string());
    assert!(r.details.contains(&in_panel), "{:?}", r.details);
}

// Closest test: `an_item_with_no_name_is_told_by_its_short_id_and_a_named_one_keeps_its_name`; it is at one collection, this one goes over
// all that are told as one of their kind, and the actions whose sentence does not take one (issue #1574).
#[test]
fn an_unnamed_thing_of_headla_is_told_as_one_of_its_kind() {
    let id = "399ec1d3-feba-4fd5-9b69-137ea3e08e97";
    let title = |action: &str, collection: &str, item: &str| {
        let e = Entry {
            action: action.into(),
            user: Some("u1".into()),
            collection: collection.into(),
            item: item.into(),
            ..entry()
        };
        row_of(&e, None, &[], None).title
    };
    for (collection, one) in [
        ("users", "a user"),
        ("roles", "a role"),
        ("access_policies", "an access policy"),
        ("api_tokens", "an API token"),
        ("webhooks", "a webhook"),
        ("jobs", "a background job"),
    ] {
        let said = title("create", collection, id);
        assert_eq!(said, format!("Unknown person created {one}"));
    }
    assert_eq!(
        title("update", "row_policies", "12"),
        "Unknown person updated a row policy"
    );
    assert_eq!(
        title("password_changed", "users", id),
        "Unknown person password changed Users #399ec1d3"
    );
    assert_eq!(
        title("create", "articles", "7"),
        "Unknown person created Articles #7"
    );
}
