//! The order of the collections over the fakes: who may change it, what is refused, and that it is recorded once.
//! Closest test: `fields_are_put_in_a_new_order_that_names_every_field_once` in `relations_tests.rs`, which is about the fields.

use super::*;
use crate::testing::{actions, services};

fn snap() -> Snapshot {
    let c = |name: &str, group: Option<&str>| Collection {
        collection: name.into(),
        group: group.map(String::from),
        ..Default::default()
    };
    Snapshot {
        collections: vec![
            c("posts", Some("Writing")),
            c("tags", None),
            c("pages", None),
        ],
        ..Default::default()
    }
}

fn place(name: &str, group: Option<&str>) -> Place {
    Place {
        collection: name.into(),
        group: group.map(String::from),
    }
}

fn all(have: &[Collection]) -> Vec<String> {
    have.iter().map(|c| c.collection.clone()).collect()
}

#[test]
fn a_collection_the_caller_cannot_see_keeps_its_place_and_is_not_named_in_the_error() {
    let have = snap().collections;
    let seen = vec!["posts".to_string(), "pages".to_string()];
    let order = [place("pages", None), place("posts", None)];
    let out = placed(&have, &seen, &order).unwrap();
    let got: Vec<_> = out
        .iter()
        .map(|c| (c.collection.as_str(), c.sort))
        .collect();
    assert_eq!(
        got,
        vec![("pages", 0), ("tags", 1), ("posts", 2)],
        "the two seen collections swap, the hidden one stays in the middle"
    );
    let hidden_named = [
        place("pages", None),
        place("posts", None),
        place("tags", None),
    ];
    let Err(ApiError::InvalidPayload(why)) = placed(&have, &seen, &hidden_named) else {
        panic!("a hidden collection in the order is refused");
    };
    assert!(!why.contains("tags"), "{why}");
}

#[test]
fn a_place_is_its_position_and_a_folder_that_is_named() {
    let have = snap().collections;
    let order = [
        place("pages", Some("Writing")),
        place("posts", Some("")),
        place("tags", None),
    ];
    let out = placed(&have, &all(&have), &order).unwrap();
    let got: Vec<_> = out
        .iter()
        .map(|c| (c.collection.as_str(), c.sort, c.group.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("pages", 0, Some("Writing")),
            ("posts", 1, None),
            ("tags", 2, None)
        ],
        "a named folder is set, an empty one clears it, a missing one is kept"
    );
}

#[test]
fn an_order_that_misses_repeats_or_invents_a_collection_is_refused() {
    let have = snap().collections;
    for bad in [
        vec![place("posts", None), place("tags", None)],
        vec![
            place("posts", None),
            place("tags", None),
            place("tags", None),
        ],
        vec![
            place("posts", None),
            place("tags", None),
            place("ghosts", None),
        ],
        vec![],
    ] {
        assert!(
            matches!(
                placed(&have, &all(&have), &bad),
                Err(ApiError::InvalidPayload(_))
            ),
            "{bad:?}"
        );
    }
    let long = "x".repeat(61);
    let named = [
        place("posts", Some(&long)),
        place("tags", None),
        place("pages", None),
    ];
    assert!(
        placed(&have, &all(&have), &named).is_err(),
        "a folder name is at most 60 characters"
    );
}

#[tokio::test]
async fn only_someone_who_may_change_the_schema_puts_collections_in_order() {
    let (s, f) = services(snap());
    let order = [
        place("tags", None),
        place("posts", None),
        place("pages", None),
    ];
    let sys = Caller::system(None);
    assert!(s.schema.order_collections(&order, &sys).await.is_ok());
    assert_eq!(actions(&f.log), vec!["update collections order"]);
    let refused = s.schema.order_collections(&order, &Caller::anon()).await;
    assert!(matches!(refused, Err(ApiError::Forbidden)), "{refused:?}");
    let bad = s.schema.order_collections(&order[..2], &sys).await;
    assert!(matches!(bad, Err(ApiError::InvalidPayload(_))));
    assert_eq!(
        actions(&f.log).len(),
        1,
        "only the good change was recorded"
    );
}
