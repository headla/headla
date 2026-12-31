//! Links to and from collections of UUID keys (issue #286), against real PostgreSQL: a many-to-one link holds the keys of the
//! collection it points at and can be filtered by them, and a junction makes time-ordered keys, links one pair once and reads its
//! targets back in the order they were linked. These cases were in `id_types.rs`, which reached the 300-line limit.

mod collections_common;

use collections_common::{query, titled as collection};
use headla_core::model::recipes::RelationRequest;
use headla_core::{Caller, Key, Query};
use headla_testkit::with_env;
use serde_json::json;

/// The `fields` query of a read (a link is expanded with `author.title`).
fn fields(list: &str) -> Query {
    query(&[("fields", list)])
}

// The closest test is `a_one_to_many_links_and_reads_back_both_sides` in `relation_fields.rs`: its collections all have number keys, and a
// link to a UUID collection is a new case (the link column changes type), so it is a test of its own.
#[tokio::test]
async fn a_link_to_a_uuid_collection_holds_its_keys() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        schema.create_collection(collection("authors", "uuid4"), &sys).await.unwrap();
        schema.create_collection(collection("books", "number"), &sys).await.unwrap();
        let request = RelationRequest {
            collection: "books".into(),
            related: "authors".into(),
            field: Some("author".into()),
            ..Default::default()
        };
        schema.create_relation("m2o", &request, &sys).await.unwrap();

        let items = &env.services.items;
        let ada = items.create("authors", &json!({"title": "Ada"}), &sys).await.unwrap();
        let book = items
            .create("books", &json!({"title": "Notes", "author": ada.to_value()}), &sys)
            .await
            .unwrap();
        let column: (String,) = sqlx::query_as(
            "SELECT data_type::text FROM information_schema.columns WHERE table_name = 'books' AND column_name = 'author'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(column.0, "uuid", "the link to a uuid4 collection is a uuid column");
        let read = items.get("books", book, &fields("title,author.title"), &sys).await.unwrap();
        assert_eq!(read["author"]["title"], "Ada", "the link reads back the author: {read}");
        // A filter on the link takes the author's key: one value, a list, and the negation (issue #286 review).
        items.create("books", &json!({"title": "Alone"}), &sys).await.unwrap();
        let text = ada.to_string();
        for (param, value, want) in [
            ("filter[author][_eq]", text.clone(), 1),
            ("filter[author][_in]", text.clone(), 1),
            ("filter[author][_neq]", text.clone(), 1),
        ] {
            let (rows, _) = items.list("books", &query(&[(param, &value)]), &sys).await.unwrap();
            assert_eq!(rows.as_array().map(Vec::len), Some(want), "{param}: {rows}");
        }
        assert!(items.list("books", &query(&[("filter[author][_eq]", "7")]), &sys).await.is_err());
        assert!(items
            .create("books", &json!({"title": "Bad", "author": 5}), &sys)
            .await
            .is_err());
    })
    .await;
}

// The closest test is `a_link_to_a_uuid_collection_holds_its_keys` above; extending it would bring it past 50 lines, so the link to a
// collection of text keys (issue #509) is a case of its own: a `text` column, read back, filtered and checked by its key.
#[tokio::test]
async fn a_link_to_a_text_collection_holds_its_keys() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        schema.create_collection(collection("brands", "text"), &sys).await.unwrap();
        schema.create_collection(collection("shoes", "uuid7"), &sys).await.unwrap();
        let request = RelationRequest {
            collection: "shoes".into(),
            related: "brands".into(),
            field: Some("brand".into()),
            ..Default::default()
        };
        schema.create_relation("m2o", &request, &sys).await.unwrap();
        let items = &env.services.items;
        let acme = items.create("brands", &json!({"id": "acme", "title": "Acme"}), &sys).await.unwrap();
        let shoe = items
            .create("shoes", &json!({"title": "Runner", "brand": "acme"}), &sys)
            .await
            .unwrap();
        items.create("shoes", &json!({"title": "Plain"}), &sys).await.unwrap();
        let column: (String,) = sqlx::query_as(
            "SELECT data_type::text FROM information_schema.columns WHERE table_name = 'shoes' AND column_name = 'brand'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(column.0, "text", "the link to a text collection is a text column");
        let read = items.get("shoes", shoe, &fields("title,brand.title"), &sys).await.unwrap();
        assert_eq!(read["brand"]["title"], "Acme", "{read}");
        let filter = query(&[("filter[brand][_eq]", "acme")]);
        let (rows, _) = items.list("shoes", &filter, &sys).await.unwrap();
        assert_eq!(rows.as_array().map(Vec::len), Some(1), "{rows}");
        for bad in [json!(5), json!("no such brand"), json!("nobody")] {
            let made = items.create("shoes", &json!({"title": "Bad", "brand": bad}), &sys).await;
            assert!(made.is_err(), "{bad} is not a brand");
        }
        items.delete("shoes", shoe, &sys).await.unwrap();
        items.delete("brands", acme, &sys).await.unwrap();
    })
    .await;
}

/// Link `post` and `tag` through the junction `posts_tags`; the key of the link row.
async fn link(
    env: &headla_testkit::Env,
    (post, tag): (Key, Key),
    sys: &Caller,
) -> headla_core::ApiResult<Key> {
    let pair = json!({"posts_id": post.to_value(), "tags_id": tag.to_value()});
    env.services.items.create("posts_tags", &pair, sys).await
}

// The closest test is `a_many_to_many_field_reads_its_targets_through_the_junction` in `relation_fields.rs`; it has no junction of its own
// ID type or unique pair, so the junction rules are a case of their own.
#[tokio::test]
async fn a_junction_makes_random_keys_links_one_pair_once_and_keeps_link_order() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        schema
            .create_collection(collection("posts", "number"), &sys)
            .await
            .unwrap();
        schema
            .create_collection(collection("tags", "uuid4"), &sys)
            .await
            .unwrap();
        let request = RelationRequest {
            collection: "posts".into(),
            related: "tags".into(),
            alias: Some("tags".into()),
            ..Default::default()
        };
        schema.create_relation("m2m", &request, &sys).await.unwrap();
        let items = &env.services.items;
        let post = items
            .create("posts", &json!({"title": "One"}), &sys)
            .await
            .unwrap();
        let mut tags = vec![];
        for title in ["a", "b", "c", "d"] {
            tags.push(
                items
                    .create("tags", &json!({"title": title}), &sys)
                    .await
                    .unwrap(),
            );
        }
        // Linked in the order d, c, b, a: random tag keys and random junction keys, so only the junction's `link_order` keeps that
        // order, also for links made as items of the junction itself.
        let mut made = vec![];
        for tag in tags.iter().rev() {
            made.push(link(&env, (post, *tag), &sys).await.unwrap());
        }
        assert!(
            made.iter()
                .all(|k| k.uuid().is_some_and(|u| u.get_version_num() == 4)),
            "the junction gets the default, random keys: {made:?}"
        );
        assert!(
            link(&env, (post, tags[0]), &sys).await.is_err(),
            "the same pair of items is linked once"
        );
        let read = items
            .get("posts", post, &fields("tags.title"), &sys)
            .await
            .unwrap();
        let want = json!([{"title": "d"}, {"title": "c"}, {"title": "b"}, {"title": "a"}]);
        assert_eq!(
            read["tags"], want,
            "the targets read back in the order they were linked"
        );
    })
    .await;
}

// The closest test is `a_junction_makes_random_keys_links_one_pair_once_and_keeps_link_order` above; extending it would bring it past 50
// lines, and it links through the junction itself, never with a nested change (issue #996).
#[tokio::test]
async fn a_nested_change_takes_keys_of_the_related_collections_kind_only() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let (schema, items) = (&env.services.schema, &env.services.items);
        schema
            .create_collection(collection("posts", "number"), &sys)
            .await
            .unwrap();
        for (name, id_type, bad) in [
            ("counted", "number", json!("abc")),
            ("timed", "uuid7", json!("abc")),
            ("named", "text", json!(7)),
        ] {
            schema
                .create_collection(collection(name, id_type), &sys)
                .await
                .unwrap();
            let request = RelationRequest {
                collection: "posts".into(),
                related: name.into(),
                alias: Some(name.into()),
                ..Default::default()
            };
            schema.create_relation("m2m", &request, &sys).await.unwrap();
            let mut target = json!({"title": "T"});
            if id_type == "text" {
                target["id"] = json!("acme");
            }
            let key = items.create(name, &target, &sys).await.unwrap().to_value();
            let post = items
                .create("posts", &json!({"title": "P", name: [key]}), &sys)
                .await
                .unwrap();
            for change in [
                json!({"link": [bad]}),
                json!({"unlink": [bad]}),
                json!({"update": [{"id": bad, "title": "x"}]}),
            ] {
                let refused = items
                    .update("posts", post, &json!({ name: change }), &sys)
                    .await;
                let error = refused.expect_err("a key of another kind");
                assert_eq!(error.status(), 400, "{id_type}: {change}: {error:?}");
                assert_eq!(error.field_errors()[0].field, name, "{id_type}: {change}");
            }
            let read = items.get("posts", post, &fields(name), &sys).await.unwrap();
            assert_eq!(
                read[name],
                json!([key]),
                "the right key links and stays linked"
            );
        }
    })
    .await;
}
