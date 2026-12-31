//! Tests of the activity table's rows and cells.

use super::super::system::SYSTEM;
use super::*;
use crate::router::Route;

#[test]
fn who_names_the_user_the_system_or_a_deleted_user() {
    let users = vec![User {
        id: "u1".into(),
        email: Some("a@b.c".into()),
        ..User::default()
    }];
    assert_eq!(who(Some(&users), Some("u1")), "a@b.c");
    assert_eq!(who(Some(&users), None), "system");
    assert_eq!(who(Some(&users), Some("gone")), "deleted user");
    // Issue #1574: people who could not be read are not deleted ones; what Headla did itself is known without them.
    assert_eq!(who(None, Some("u1")), "Unknown person");
    assert_eq!(who(None, None), "system");
    // Issue #1417: a person who is in the list and whose email and names may not be read is not a deleted user.
    let unread = vec![User {
        id: "u3".into(),
        ..User::default()
    }];
    assert_eq!(who(Some(&unread), Some("u3")), "Someone you cannot see");
    // The Item column names a person by email, shortens a long code and leaves a number as it is (issue #341).
    assert_eq!(item_label(&users, &[], "users", "u1"), "a@b.c");
    let named = vec![User {
        id: "u2".into(),
        email: Some("m@b.c".into()),
        first_name: Some("Mara".into()),
        last_name: Some("Lindqvist".into()),
        ..User::default()
    }];
    assert_eq!(item_label(&named, &[], "users", "u2"), "Mara Lindqvist");
    assert_eq!(
        who(Some(&named), Some("u2")),
        "Mara Lindqvist",
        "a name before an email"
    );
    let uuid = "09a7fa8e-adef-43b7-b8ca-8d8aa4290000";
    assert_eq!(item_label(&users, &[], "articles", uuid), "#09a7fa8e");
    assert_eq!(
        item_label(&users, &[], "users", uuid),
        "#09a7fa8e",
        "a person no longer there"
    );
    assert_eq!(item_label(&users, &[], "articles", "7"), "7");
    // The tooltip of the Item cell is the whole id only where the cell shortens it; a named item keeps its name (issue 409).
    assert_eq!(item_tip("#09a7fa8e", uuid), uuid);
    // A token whose name ends in "…" is a named item: its tooltip stays its name.
    assert_eq!(item_tip("Nightly…", uuid), "Nightly…");
    assert_eq!(item_tip("Demo content", uuid), "Demo content");
    assert_eq!(
        item_label(&users, &[], "project", "demo content"),
        "Demo content"
    );
    // The settings of the project are named, not shown by their key; a sign-in provider is not in the list (issue #1740).
    assert_eq!(item_label(&[], &[], "settings", "project"), "Project");
    assert_eq!(item_label(&[], &[], "settings", "github"), "github");
    assert_eq!(item_label(&[], &[], "articles", "project"), "project");
    // On a phone the collection and the item are told apart, so "Users Admin User" never reads as one name (issue #342).
    // The title names the person, then the action, then the item (issue 409); the old "Users: Admin User" line is gone.
    assert_eq!(
        entry_title("Admin User", "login", ""),
        "Admin User signed in"
    );
    assert_eq!(
        entry_title("Ana", "create", "Demo content"),
        "Ana created Demo content"
    );
    assert_eq!(entry_title("Ana", "create", ""), "Ana created");
}

#[test]
fn a_phone_row_says_who_did_what_over_the_time_and_the_badge_has_its_own_cell() {
    // On a phone the When cell says the title and the time on lines of their own; the action's badge is in its own cell, which the phone
    // stacks above them at the row's width, so no pinned column covers it (issues #380, 409).
    let users = vec![User {
        id: "u1".into(),
        email: Some("mara@example.com".into()),
        first_name: Some("Mara".into()),
        last_name: Some("Lindqvist".into()),
        ..User::default()
    }];
    let entry = Entry {
        action: "login".into(),
        user: Some("u1".into()),
        collection: "users".into(),
        item: "u1".into(),
        ..entry()
    };
    assert_eq!(when(&entry), "24 Nov 2026 at 09:30 UTC");
    let row = rows(&[entry], Some(&users), &[], None).remove(0);
    let (texts, components) = said(&row.cells[0]);
    assert_eq!(texts, ["Mara Lindqvist signed in"]);
    // The time is drawn by the shared component that isolates it from the text around it (issue #1834), and no badge is inside the cell.
    assert_eq!(components, ["MomentText"]);
    assert_eq!(
        said(&row.cells[1]).1,
        ["StatusBadge"],
        "the badge's own cell"
    );
}

/// The texts and the components a cell holds, in order (what a browser would show, without one).
fn said(cell: &Element) -> (Vec<String>, Vec<String>) {
    use dioxus::dioxus_core::{DynamicNode, VNode};
    fn walk(node: &VNode, texts: &mut Vec<String>, components: &mut Vec<String>) {
        for d in node.dynamic_nodes.iter() {
            match d {
                DynamicNode::Text(t) => texts.push(t.value.clone()),
                DynamicNode::Component(c) => {
                    components.push(c.name.rsplit("::").next().unwrap_or_default().to_string())
                }
                DynamicNode::Fragment(list) => list.iter().for_each(|n| walk(n, texts, components)),
                DynamicNode::Placeholder(_) => {}
            }
        }
    }
    let (mut texts, mut components) = (vec![], vec![]);
    if let Ok(node) = cell {
        walk(node, &mut texts, &mut components);
    }
    (texts, components)
}

fn entry() -> Entry {
    Entry {
        id: 1,
        action: "update".into(),
        user: None,
        timestamp: "2026-11-24T09:30:15.123Z".into(),
        collection: "c".into(),
        item: "1".into(),
        ip_address: None,
        user_agent: None,
        request_id: None,
        before: None,
        after: None,
    }
}

#[test]
fn an_api_token_is_named_by_its_name_and_its_collection_is_not_a_key() {
    // The activity says "Website build" for a token, not its id, and "API tokens" for the collection, not its key (issue #262).
    let tokens = vec![ApiToken {
        id: "t1".into(),
        name: "Website build".into(),
        ..ApiToken::default()
    }];
    assert_eq!(
        item_label(&[], &tokens, "api_tokens", "t1"),
        "Website build"
    );
    assert_eq!(item_label(&[], &tokens, "api_tokens", "gone"), "gone");
    assert_eq!(collection_label("api_tokens"), "API tokens");
    assert_eq!(collection_label("articles"), "Articles");
    // Headla's own `files` collection is named in the language of the admin, as in the filter of the page (issue #995).
    crate::i18n::set_language("ar");
    assert_eq!(collection_label("files"), "الملفات");
    crate::i18n::set_language("en");
    // Every system collection has its words from the one list, none is a title-cased key (issue #438), in every language, and no entry of
    // one opens an item (issue #1241).
    let named: Vec<(&str, String)> = SYSTEM.map(|(key, _)| (key, collection_label(key))).into();
    let words = [
        ("users", "Users"),
        ("roles", "Roles"),
        ("collections", "Collections"),
        ("fields", "Fields"),
        ("relations", "Relations"),
        ("indexes", "Indexes"),
        ("access_policies", "Access policies"),
        ("row_policies", "Row policies"),
        ("grants", "Permissions"),
        ("settings", "Settings"),
        ("project", "Project"),
        ("sessions", "Sessions"),
        ("api_tokens", "API tokens"),
        ("webhooks", "Webhooks"),
        ("jobs", "Background jobs"),
    ];
    assert_eq!(named, words.map(|(key, name)| (key, name.to_string())));
    for (key, english) in words {
        assert!(
            !matches!(link_of(key, "7", "update"), Some(Route::Items(_))),
            "{key} opens an item"
        );
        let language = "ar";
        crate::i18n::set_language(language);
        let name = collection_label(key);
        crate::i18n::set_language("en");
        assert!(
            name != english && !name.starts_with("common-"),
            "{key} in {language}: {name}"
        );
    }
}

#[test]
fn an_id_with_a_multibyte_character_in_its_first_bytes_is_not_cut_and_the_panel_keeps_the_whole_item(
) {
    // `é` is two bytes and sits across byte 8: 36 bytes and four dashes, but not an id, and `&item[..8]` would panic (issue #438).
    let odd = "aaaaaaaé-aaaa-bbbb-cccc-ddddddddddd";
    assert_eq!(odd.len(), 36);
    assert_eq!(item_label(&[], &[], "articles", odd), odd);
    // An id no name stands for is not shown by the panel either: its Item row is its short id, never the whole id (issue #512); the export keeps the id.
    let uuid = "09a7fa8e-adef-43b7-b8ca-8d8aa4290000";
    let row = rows(
        &[Entry {
            item: uuid.into(),
            collection: "articles".into(),
            ..entry()
        }],
        Some(&[]),
        &[],
        None,
    )
    .remove(0);
    assert!(
        row.details
            .contains(&("Item".to_string(), "Articles #09a7fa8e".to_string())),
        "{:?}",
        row.details
    );
    assert_eq!(
        row.text[3], uuid,
        "the export and the search keep the whole id"
    );
    // The When tooltip is the exact time with its zone (review of #109: another zone adds its offset, see `exact_text`).
    assert_eq!(row.text[0], "24 Nov 2026, 09:30:15 UTC");
    // Tokens are fetched only for a page with a row about one.
    assert!(!names_tokens(&[entry()]));
    assert!(names_tokens(&[
        entry(),
        Entry {
            collection: "api_tokens".into(),
            ..entry()
        }
    ]));
}

#[test]
fn timestamps_show_the_day_at_the_minute_and_the_tooltip_adds_the_zone() {
    let a = entry();
    assert_eq!(when(&a), "24 Nov 2026 at 09:30 UTC");
    assert_eq!(when_full(&a), "24 Nov 2026, 09:30:15 UTC");
}

#[test]
fn an_item_with_no_name_is_told_by_its_short_id_and_a_named_one_keeps_its_name() {
    // Closest test: the row test above (`who_names_the_user…`), which sets up the same unnamed id; it checks `item_label`, this one the
    // finished row (title, cell and panel), which it cannot do without building a row.
    let uuid = "399ec1d3-feba-4fd5-9b69-137ea3e08e97";
    let gone = Entry {
        id: 9,
        action: "delete".into(),
        collection: "users".into(),
        item: uuid.into(),
        timestamp: "2026-12-19T22:47:00.000Z".into(),
        ..entry()
    };
    let r = row_of(&gone, Some(&[]), &[], None);
    // Issue #1574: the sentence reads as one, and the id stands in the Item row of the panel.
    assert_eq!(r.title, "system deleted a user");
    assert!(r.details.iter().all(|(_, v)| !v.contains("399ec1d3-")));
    assert!(r
        .details
        .contains(&("Item".to_string(), "Users #399ec1d3".to_string())));
    assert!(r.title.find('…').is_none());
    // A token that still exists and whose name ends in "…" is told by that name, not as an unnamed id.
    let tokens = vec![ApiToken {
        id: uuid.into(),
        name: "Nightly…".into(),
        ..ApiToken::default()
    }];
    let named = Entry {
        collection: "api_tokens".into(),
        ..gone
    };
    let r = row_of(&named, Some(&[]), &tokens, None);
    assert_eq!(r.title, "system deleted Nightly…");
    assert!(r
        .details
        .contains(&("Item".to_string(), "Nightly…".to_string())));
}
