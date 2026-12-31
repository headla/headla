//! The data-loss lines of the delete confirmations: items, fields and the links that point at a collection.

use super::*;
use crate::app::state::{CollectionInfo, FieldInfo};
use std::collections::HashMap;

fn field(name: &str, related: Option<&str>) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        related: related.map(String::from),
        ..FieldInfo::default()
    }
}

fn collection(name: &str, single: bool, fields: Vec<FieldInfo>) -> CollectionInfo {
    CollectionInfo {
        name: name.into(),
        label: String::new(),
        icon: String::new(),
        color: String::new(),
        description: String::new(),
        is_single: single,
        id_type: String::new(),
        title_field: None,
        group: String::new(),
        sort: 0,
        singular: String::new(),
        plural: String::new(),
        search_language: String::new(),
        fields,
        indexes: vec![],
    }
}

fn schema() -> Schema {
    Schema {
        collections: vec![
            collection(
                "posts",
                false,
                vec![field("id", None), field("title", None)],
            ),
            collection(
                "posts_tags",
                false,
                vec![
                    field("id", None),
                    field("posts_id", Some("posts")),
                    field("tags_id", Some("tags")),
                ],
            ),
            collection("tags", false, vec![field("id", None)]),
            collection("site", true, vec![field("id", None)]),
        ],
        counts: HashMap::from([("posts".to_string(), 3), ("tags".to_string(), 1)]),
    }
}

#[test]
fn deleting_a_collection_lists_its_items_fields_and_the_links_that_point_at_it() {
    assert_eq!(
        collection_loss(&schema(), "posts"),
        [
            "3 items will be deleted.",
            "2 fields (columns) will be removed.",
            "posts_tags.posts_id will lose its link and become a plain number.",
            "It cannot be undone."
        ]
    );
    assert_eq!(
        collection_loss(&schema(), "tags")[0],
        "1 item will be deleted."
    );
    assert_eq!(
        collection_loss(&schema(), "site")[0],
        "Its one item will be deleted."
    );
    assert!(collection_loss(&schema(), "ghosts").is_empty());
}

#[test]
fn a_collection_nothing_points_at_names_no_link() {
    let lines = collection_loss(&schema(), "posts_tags");
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains("plain number")));
}

#[test]
fn deleting_a_field_lists_the_values_and_the_link_it_holds() {
    assert_eq!(
        field_loss(&schema(), "posts", "title"),
        [
            "The values of posts.title in 3 items will be lost.",
            "It cannot be undone."
        ]
    );
    assert_eq!(
        field_loss(&schema(), "posts_tags", "tags_id"),
        [
            "The values of posts_tags.tags_id in 0 items will be lost.",
            "The link to tags is removed; the items of tags stay.",
            "It cannot be undone."
        ]
    );
}
