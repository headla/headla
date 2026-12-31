//! Tests of what the right panel shows of an activity entry.

use super::*;
use crate::app::state::FieldInfo;
use crate::features::items;
use serde_json::json;

/// The fields of an entry from a JSON object.
fn fields(v: Value) -> Option<Fields> {
    v.as_object().cloned()
}

#[test]
fn entries_link_to_what_they_are_about() {
    assert_eq!(
        link_of("articles", "7", "update"),
        Some(Route::Items(items::Route::Edit(
            "articles".into(),
            7.into()
        )))
    );
    assert_eq!(
        link_of("files", "7", "update").map(|r| r.path()),
        Some("/admin/files/7".to_string()),
        "a file is no item of the content (issue #1378)"
    );
    assert_eq!(
        link_of("users", "u1", "login"),
        Some(Route::Users(users::Route::User("u1".into())))
    );
    assert_eq!(
        link_of("collections", "pages", "create"),
        Some(Route::Model(model::Route::Collection("pages".into())))
    );
    assert_eq!(
        link_of("roles", "editor", "update"),
        Some(Route::Access(access::Route::Roles(Some("editor".into()))))
    );
    assert_eq!(
        link_of("access_policies", "p1", "update"),
        Some(Route::Access(access::Route::Policies(Some("p1".into()))))
    );
    assert_eq!(link_of("access_policies", "p1", "delete"), None);
    assert_eq!(
        link_of("webhooks", "w1", "update"),
        Some(Route::Automations(automations::Route::Webhook("w1".into())))
    );
}

#[test]
fn deleted_things_and_system_entries_have_no_link() {
    assert_eq!(link_of("articles", "7", "delete"), None);
    assert_eq!(link_of("settings", "appearance", "update"), None);
    // A system collection with no page of its own, whose item could be the key of a content item (issue #1241).
    for system in ["relations", "indexes", "project"] {
        assert_eq!(link_of(system, "setup", "create"), None, "{system}");
    }
    assert_eq!(link_of("webhooks", "w1", "delete"), None);
    assert_eq!(link_of("articles", "", "create"), None);
    // "not-a-number" is a text key since issue #509 and links to its item; text with spaces is no key.
    assert_eq!(link_of("articles", "not a key", "update"), None);
    assert!(link_of("pages", "about-us", "update").is_some());
}

#[test]
fn a_sign_in_names_its_method_and_a_dash_when_none_is_recorded() {
    let one = fields(json!({"factors": ["password"]}));
    assert_eq!(method_of(one.as_ref()), "Password");
    assert_eq!(method_of(None), "—");
    assert_eq!(method_of(fields(json!({"other": 1})).as_ref()), "—");
}

#[test]
fn values_are_shown_plainly() {
    assert_eq!(show(&Value::Null), "—");
    assert_eq!(show(&json!("")), "(empty)");
    assert_eq!(show(&json!("Hello")), "Hello");
    assert_eq!(show(&json!(42)), "42");
    assert_eq!(
        show(&json!([])),
        "(empty)",
        "an empty list is not shown as []"
    );
    assert_eq!(show(&json!(["a", "b"])), "[\"a\",\"b\"]");
    assert_eq!(show(&json!(true)), "true");
}

#[test]
fn timestamps_are_shown_in_the_readers_format() {
    assert_eq!(
        show(&json!("2026-11-25T09:17:59.818081+00:00")),
        "25 Nov 2026 at 09:17 UTC"
    );
    assert_eq!(
        show(&json!("2026-11-25")),
        "2026-11-25",
        "a date alone stays as it is"
    );
    assert_eq!(show(&json!("Not a time")), "Not a time");
}

#[test]
fn bookkeeping_fields_come_last_and_are_marked() {
    let before = fields(
        json!({"date_updated": "2026-11-25T09:00:00Z", "title": "A", "user_updated": "u1", "views": 1}),
    );
    let after = fields(
        json!({"date_updated": "2026-11-25T09:05:00Z", "title": "B", "user_updated": "u2", "views": 2}),
    );
    let c = changes_of(&before, &after, None);
    let order: Vec<(&str, bool)> = c.iter().map(|c| (c.field.as_str(), c.system)).collect();
    assert_eq!(
        order,
        vec![
            ("title", false),
            ("views", false),
            ("date_updated", true),
            ("user_updated", true)
        ]
    );
    assert_eq!(c[2].before, "25 Nov 2026 at 09:00 UTC");
    assert_eq!(c[2].after, "25 Nov 2026 at 09:05 UTC");
    assert!(
        changes_of(
            &fields(json!({"date_created": "x"})),
            &fields(json!({"date_created": "y"})),
            None
        )[0]
        .system
    );
}

#[test]
fn changes_pair_the_values_before_and_after() {
    let c = changes_of(
        &fields(json!({"title": "Old", "views": 1})),
        &fields(json!({"title": "New", "views": 2, "slug": "s"})),
        None,
    );
    let got: Vec<(&str, &str, &str)> = c
        .iter()
        .map(|c| (c.field.as_str(), c.before.as_str(), c.after.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("title", "Old", "New"),
            ("views", "1", "2"),
            ("slug", "—", "s")
        ]
    );
    assert!(changes_of(&None, &None, None).is_empty());
    let created = changes_of(&None, &fields(json!({"title": "T"})), None);
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].before, "—");
}

// Closest existing test: `changes_pair_the_values_before_and_after` (same function); it keeps the plain pairs, this one is about
// what a creation leaves out (issue #512), which needs its own entry.
#[test]
fn a_creation_lists_only_the_fields_that_have_a_value() {
    let created = changes_of(
        &None,
        &fields(
            json!({"id": 7, "title": "T", "body": null, "tags": [], "views": 0, "featured": false, "slug": ""}),
        ),
        None,
    );
    let names: Vec<&str> = created.iter().map(|c| c.field.as_str()).collect();
    assert_eq!(
        names,
        ["title", "views", "featured"],
        "no id, no empty value; a 0 and a false the person set stay"
    );
    assert!(created[0].label, "a field reads as a word, not as a key");
    // An update keeps a field that went to zero: the change is the news.
    let update = changes_of(
        &fields(json!({"views": 3})),
        &fields(json!({"views": 0})),
        None,
    );
    assert_eq!(update.len(), 1);
    assert!(
        created[0].fresh && !update[0].fresh,
        "only a new entry has no before side"
    );
    // A change from nothing to a value still has its before side: it is a dash, not a missing side.
    let filled = changes_of(
        &fields(json!({"views": null})),
        &fields(json!({"views": 3})),
        None,
    );
    assert!(!filled[0].fresh && filled[0].before == "—");
}

// Closest existing test: `changes_pair_the_values_before_and_after` (same function); a choice needs a field of the schema, which
// that test has none of.
#[test]
fn a_choice_is_shown_by_its_label_not_by_the_stored_word() {
    let mut status = FieldInfo::of_kinds("status", "string", &[]);
    status.choices = vec!["draft".into(), "live".into()];
    status.choice_texts = vec!["Draft".into(), "Published".into()];
    let info = CollectionInfo {
        fields: vec![status],
        ..Default::default()
    };
    let c = changes_of(
        &fields(json!({"status": "draft"})),
        &fields(json!({"status": "live"})),
        Some(&info),
    );
    assert_eq!(
        (c[0].before.as_str(), c[0].after.as_str()),
        ("Draft", "Published")
    );
}

/// An entry made by a person: who, what, when, from where (shared with `words_tests.rs`).
pub(super) fn sample_entry() -> Entry {
    Entry {
        id: 1,
        action: "create".into(),
        user: Some("u1".into()),
        timestamp: "2026-11-24T09:30:15.123Z".into(),
        collection: "articles".into(),
        item: "7".into(),
        ip_address: Some("203.0.113.7".into()),
        user_agent: Some(
            "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0".into(),
        ),
        request_id: None,
        before: None,
        after: None,
    }
}

#[test]
fn the_panel_names_who_which_item_when_to_the_second_and_from_where() {
    let a = sample_entry();
    let pairs = panel_pairs(
        &a,
        "Ana",
        Some("ana@x.io".into()),
        "Articles",
        "7",
        when_full(&a),
    );
    let labels: Vec<&str> = pairs.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        labels,
        [
            "By",
            "Email",
            "Collection",
            "Item",
            "When",
            "IP address",
            "Client"
        ]
    );
    assert_eq!(
        (pairs[0].1.as_str(), pairs[1].1.as_str()),
        ("Ana", "ana@x.io")
    );
    assert_eq!(pairs[4].1, "24 Nov 2026, 09:30:15 UTC");
    assert_eq!(pairs[6].1, "Firefox on Linux");
    let none = Entry {
        user_agent: None,
        ..a
    };
    assert_eq!(
        panel_pairs(&none, "Ana", None, "Articles", "7", String::new())[5].1,
        "—"
    );
    assert_eq!(item_in_title("Articles", "7", "7"), "Articles #7");
    assert_eq!(item_in_title("Users", "Ana", "u1"), "Ana");
}
