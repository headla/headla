//! The key of a single item (issue #1015), against real PostgreSQL: its collection has a generated key, never one a person types,
//! because nobody is asked for a key when the one item is saved for the first time.
//!
//! The closest test is `a_text_item_is_made_with_its_own_key_which_never_changes` in `id_types.rs`: it makes the items of a collection
//! of many, and that file has no room left under the 300-line limit for the cases of a single item, so they have a file of their own.

mod collections_common;

use collections_common::titled;
use headla_core::{Caller, Query};
use headla_services::{CollectionPatch, NewCollection};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// A new collection of one item.
fn single(name: &str, id_type: &str) -> NewCollection {
    NewCollection {
        is_single: true,
        ..titled(name, id_type)
    }
}

/// The field at which a change of the collection `name` is refused; None: the change went through.
async fn refused_at(env: &Env, name: &str, patch: CollectionPatch) -> Option<String> {
    let sys = Caller::system(None);
    let changed = env.services.schema.update_collection(name, &patch, &sys);
    let fields = changed.await.err()?.field_errors();
    Some(fields.first().map(|f| f.field.clone()).unwrap_or_default())
}

#[tokio::test]
async fn the_item_of_a_single_collection_saves_with_each_generated_key() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let items = &env.services.items;
        for (name, id_type) in [("num_home", "number"), ("v7_home", "uuid7")] {
            let new = single(name, id_type);
            env.services
                .schema
                .create_collection(new, &sys)
                .await
                .unwrap();
            for title in ["Hello", "Changed"] {
                let body = json!({ "title": title });
                let key = items.upsert_single(name, &body, &sys).await.unwrap();
                let read = items.get(name, key, &Query::default(), &sys).await.unwrap();
                assert_eq!(read["title"], title, "{id_type}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn a_single_collection_never_has_a_key_a_person_types() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        let refused = schema.create_collection(single("home", "text"), &sys).await;
        let fields = refused.expect_err("refused").field_errors();
        assert_eq!(fields[0].field, "is_single");
        assert!(schema.find("home").await.is_err(), "nothing is made");

        let codes = titled("codes", "text");
        schema.create_collection(codes, &sys).await.unwrap();
        let one = CollectionPatch {
            is_single: Some(true),
            ..Default::default()
        };
        assert_eq!(
            refused_at(&env, "codes", one).await.as_deref(),
            Some("is_single")
        );
        assert!(!schema.find("codes").await.unwrap().is_single);

        // The other way round: the ID type of a single item does not become the one a person types.
        let home = single("home", "number");
        schema.create_collection(home, &sys).await.unwrap();
        let typed = CollectionPatch {
            id_type: Some("text".into()),
            ..Default::default()
        };
        assert_eq!(
            refused_at(&env, "home", typed).await.as_deref(),
            Some("is_single")
        );
        assert_eq!(schema.find("home").await.unwrap().id_type, "number");
    })
    .await;
}
