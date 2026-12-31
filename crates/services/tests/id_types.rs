//! The ID type of a collection (issue #286), against real PostgreSQL: a `uuid4` collection makes random UUIDs (version 4), a `uuid7`
//! collection time-ordered UUIDs (version 7) that grow over time, and a `number` collection numbers. The answers keep the key as the
//! API always wrote it. The closest test is `editor_creates_reads_updates_and_deletes` in `items.rs`: it works on the number collection
//! `articles` only, and one collection of each ID type needs its own set-up, so these are new cases.

mod collections_common;

use collections_common::titled as collection;
use headla_core::{Caller, Key, Query};
use headla_testkit::with_env;
use serde_json::json;

/// A collection of each ID type: `v4_items`, `v7_items` and `num_items`.
async fn one_of_each(env: &headla_testkit::Env, sys: &Caller) {
    for (name, id_type) in [
        ("v4_items", "uuid4"),
        ("v7_items", "uuid7"),
        ("num_items", "number"),
    ] {
        env.services
            .schema
            .create_collection(collection(name, id_type), sys)
            .await
            .unwrap();
    }
}

/// The activity log is a system table: every entry gets a time-ordered UUID (version 7) from Headla, besides the counter the log
/// export resumes from (issue #286).
async fn activity_keys_are_time_ordered(env: &headla_testkit::Env) {
    let logged: Vec<String> =
        sqlx::query_scalar("SELECT key::text FROM headla_activity ORDER BY id")
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
    let logged: Vec<uuid::Uuid> = logged.iter().map(|k| uuid_from_text(k)).collect();
    assert!(logged.len() >= 5, "every create is logged: {logged:?}");
    assert!(logged.iter().all(|u| u.get_version_num() == 7));
    assert!(logged.windows(2).all(|w| w[0] < w[1]), "{logged:?}");
}

#[tokio::test]
async fn each_id_type_makes_keys_of_its_own_kind() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        one_of_each(&env, &sys).await;
        let items = &env.services.items;
        let mut v7 = vec![];
        for n in 0..3 {
            v7.push(
                items
                    .create("v7_items", &json!({"title": format!("n{n}")}), &sys)
                    .await
                    .unwrap(),
            );
        }
        let v4 = items
            .create("v4_items", &json!({"title": "random"}), &sys)
            .await
            .unwrap();
        let number = items
            .create("num_items", &json!({"title": "counted"}), &sys)
            .await
            .unwrap();

        let random = v4.uuid().expect("a uuid4 collection makes UUID keys");
        assert_eq!(random.get_version_num(), 4, "a uuid4 key is version 4");
        assert!(
            v7.iter()
                .all(|k| k.uuid().is_some_and(|u| u.get_version_num() == 7)),
            "a uuid7 key is version 7: {v7:?}"
        );
        assert!(
            v7.windows(2).all(|w| w[0] < w[1]),
            "uuid7 keys grow over time: {v7:?}"
        );
        assert!(
            matches!(number, Key::Number(n) if n > 0),
            "a number collection makes numbers"
        );

        activity_keys_are_time_ordered(&env).await;

        // The key is written as the API always wrote it: a JSON string for a UUID, a JSON number for a number.
        let read = items
            .get("v7_items", v7[0], &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(read["id"], v7[0].to_value());
        assert!(read["id"].is_string());
        let read = items
            .get("num_items", number, &Query::default(), &sys)
            .await
            .unwrap();
        assert!(read["id"].is_number());

        // A key of the wrong kind names no item of the collection.
        let (number, random) = (number.to_string(), random.to_string());
        assert!(items.key("v4_items", &number, &sys).await.is_err());
        assert!(items.key("num_items", &random, &sys).await.is_err());
        assert_eq!(items.key("v4_items", &random, &sys).await, Ok(v4));
    })
    .await;
}

#[tokio::test]
async fn a_uuid_item_can_be_read_changed_and_deleted_by_its_key() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        env.services
            .schema
            .create_collection(collection("pages", "uuid4"), &sys)
            .await
            .unwrap();
        let items = &env.services.items;
        let key = items
            .create("pages", &json!({"title": "Home"}), &sys)
            .await
            .unwrap();
        items
            .update("pages", key, &json!({"title": "Start"}), &sys)
            .await
            .unwrap();
        let read = items
            .get("pages", key, &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(read["title"], "Start");
        deleted_and_gone(items, key, &sys).await;
    })
    .await;
}

#[tokio::test]
async fn a_key_given_by_the_caller_must_be_of_the_collections_kind() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        env.services
            .schema
            .create_collection(collection("tags", "uuid7"), &sys)
            .await
            .unwrap();
        let wanted = Key::Uuid(uuid_from_text("0190c0de-0000-7000-8000-000000000042"));
        let made = env
            .services
            .items
            .create(
                "tags",
                &json!({"id": wanted.to_value(), "title": "kept"}),
                &sys,
            )
            .await
            .unwrap();
        assert_eq!(made, wanted);
        let refused = env
            .services
            .items
            .create("tags", &json!({"id": 9, "title": "number"}), &sys)
            .await;
        assert!(
            refused.is_err(),
            "a number is not a key of a uuid7 collection"
        );
    })
    .await;
}

/// The creates a text collection refuses: no key, a key with a space, a number, a key that is taken (`about-us` exists).
async fn refuses_bad_keys(env: &headla_testkit::Env, sys: &Caller) {
    for (bad, why) in [
        (json!({"title": "no key"}), "a text collection needs a key"),
        (
            json!({"id": "about us", "title": "x"}),
            "a space is not allowed",
        ),
        (
            json!({"id": 12, "title": "x"}),
            "a number is not a text key",
        ),
        (json!({"id": "about-us", "title": "x"}), "the key is taken"),
    ] {
        assert!(
            env.services.items.create("pages", &bad, sys).await.is_err(),
            "{why}"
        );
    }
}

// The closest test is `a_uuid_item_can_be_read_changed_and_deleted_by_its_key` above; a text collection needs the key in every create,
// refuses a missing, a badly written and a taken key, and is filtered by its key, so it is a case of its own (issue #509).
#[tokio::test]
async fn a_text_item_is_made_with_its_own_key_which_never_changes() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        env.services
            .schema
            .create_collection(collection("pages", "text"), &sys)
            .await
            .unwrap();
        let items = &env.services.items;
        let key = items
            .create("pages", &json!({"id": "about-us", "title": "About"}), &sys)
            .await
            .unwrap();
        assert_eq!(key.to_value(), json!("about-us"));
        refuses_bad_keys(&env, &sys).await;
        assert_eq!(items.key("pages", "about-us", &sys).await.unwrap(), key);
        assert!(
            items.key("pages", "7", &sys).await.is_err(),
            "a number names no text item"
        );
        // An update keeps the key, whatever the payload says.
        items
            .update(
                "pages",
                key,
                &json!({"id": "other", "title": "About us"}),
                &sys,
            )
            .await
            .unwrap();
        let read = items
            .get("pages", key, &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(
            (read["id"].clone(), read["title"].clone()),
            (json!("about-us"), json!("About us"))
        );
        items
            .create("pages", &json!({"id": "contact", "title": "Contact"}), &sys)
            .await
            .unwrap();
        let filter = collections_common::query(&[("filter[id][_eq]", "contact")]);
        let (rows, _) = items.list("pages", &filter, &sys).await.unwrap();
        assert_eq!(rows, json!([{"id": "contact", "title": "Contact"}]));
        deleted_and_gone(items, key, &sys).await;
    })
    .await;
}

/// Delete the item `key` of `pages`; it can't be read after.
async fn deleted_and_gone(items: &headla_services::ItemService, key: Key, sys: &Caller) {
    items.delete("pages", key, sys).await.unwrap();
    assert!(items
        .get("pages", key, &Query::default(), sys)
        .await
        .is_err());
}

fn uuid_from_text(text: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(text).expect("a UUID in the test")
}
