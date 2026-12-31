//! Tests of the list of a collection: its counts, the question before a delete and what an empty list says.

use super::*;

#[test]
fn the_counts_come_from_the_answer_and_fall_back_to_the_page() {
    let items = vec![Item::with_id(1), Item::with_id(2)];
    let counted = Count {
        all: Some(10),
        matching: Some(4),
        estimate: None,
    };
    assert_eq!(
        counts(&Some((items.clone(), counted))),
        (items.clone(), 4, 10)
    );
    let bare = Some((items.clone(), Count::default()));
    assert_eq!(
        counts(&bare),
        (items, 2, 2),
        "no counts: what the page holds"
    );
    assert_eq!(counts(&None), (vec![], 0, 0));
}

#[test]
fn the_question_before_a_delete_says_how_many_items_it_is() {
    let plain = CollectionInfo::default();
    assert_eq!(delete_title(&plain, 1), "Delete 1 item?");
    assert_eq!(delete_title(&plain, 82), "Delete 82 items?");
    // A collection that names its items is asked about by those names (issue #316).
    let articles = CollectionInfo {
        singular: "Article".into(),
        plural: "Articles".into(),
        ..CollectionInfo::default()
    };
    assert_eq!(delete_title(&articles, 1), "Delete 1 article?");
    assert_eq!(delete_title(&articles, 82), "Delete 82 articles?");
}

#[test]
fn an_empty_collection_invites_the_first_item() {
    let plain = CollectionInfo::default();
    assert!(empty_text(&plain, 0, true).starts_with("No items yet"));
    assert!(empty_text(&plain, 3, true).contains("search or filters"));
    let authors = CollectionInfo {
        plural: "Authors".into(),
        ..CollectionInfo::default()
    };
    assert_eq!(
        empty_text(&authors, 0, true),
        "No authors yet. Create the first one."
    );
    // A person who may not add one is not asked to (issue #545).
    assert_eq!(empty_text(&authors, 0, false), "No authors yet.");
    assert!(empty_text(&authors, 3, false).contains("search or filters"));
}

// The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` (`rights.rs`); it cannot be extended, because it knows the
// rights and not the bulk bar of the list that is drawn from them (issue #545 review).
#[test]
fn the_bulk_delete_is_offered_only_to_a_person_who_may_delete() {
    let reader = Rights {
        create: true,
        change: true,
        delete: false,
    };
    assert!(bulk_of(reader).is_empty(), "no delete in the bulk bar");
    assert!(bulk_of(Rights::default()).is_empty());
    let deleter = Rights {
        delete: true,
        ..Rights::default()
    };
    let offered: Vec<(String, bool)> = bulk_of(deleter)
        .into_iter()
        .map(|b| (b.key, b.danger))
        .collect();
    assert_eq!(offered, [("delete".to_string(), true)]);
}
