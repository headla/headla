//! Versions of items put back against PostgreSQL after the data model changed: a field that became links to many items (issue #1470) and a field
//! that was deleted since (issue #1539) stay out, and everything else of the version comes back.

mod revision_helpers;

use headla_core::model::recipes::RelationRequest;
use headla_core::model::types;
use headla_core::{Caller, Field, FieldType, Key};
use headla_services::Upload;
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use revision_helpers::{rename, title_of, ITEM};
use serde_json::json;

// A new test: `every_change_saves_a_version_that_is_compared_and_put_back` puts versions back in a data model that did not change since.
#[tokio::test]
async fn a_version_is_put_back_after_a_field_of_it_became_links_to_many_items() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        let words = Field::new("editors", types::string::TYPE);
        schema.create_field("articles", words, &sys).await.unwrap();
        let change = json!({"title": "With words", "editors": "Ada, Grace"});
        let items = &env.services.items;
        items
            .update("articles", ITEM, &change, &admin)
            .await
            .unwrap();
        let revisions = &env.services.revisions;
        let page = revisions.list("articles", ITEM, (1, 0), &admin).await;
        let version = page.unwrap()[0].version;
        schema
            .delete_field("articles", "editors", &sys)
            .await
            .unwrap();
        let links = RelationRequest {
            collection: "articles".into(),
            related: "authors".into(),
            alias: Some("editors".into()),
            ..Default::default()
        };
        schema.create_relation("m2m", &links, &sys).await.unwrap();
        rename(&env, &admin, "Later").await;
        // The words are no links, so they stay out; everything else of the version comes back.
        revisions
            .restore("articles", ITEM, version, &admin)
            .await
            .unwrap();
        assert_eq!(title_of(&env, &admin).await, "With words");
    })
    .await;
}

/// A new field `codename` of `collection`, written to its item `id`; the version that holds it.
async fn version_with_codename(env: &Env, collection: &str, id: Key, admin: &Caller) -> i32 {
    let (services, system) = (&env.services, Caller::system(None));
    let field = Field::new("codename", FieldType::String);
    let made = services
        .schema
        .create_field(collection, field, &system)
        .await;
    made.unwrap();
    let data = json!({"title": "With a codename", "codename": "Falcon"});
    let written = services.items.update(collection, id, &data, admin).await;
    written.unwrap();
    let newest = services.revisions.list(collection, id, (1, 0), admin).await;
    let newest = newest.unwrap().remove(0);
    assert_eq!(newest.data["codename"], "Falcon");
    newest.version
}

/// Issue #1539. The closest tests are `every_change_saves_a_version_that_is_compared_and_put_back` and
/// `a_version_of_a_file_is_put_back_without_the_facts_of_its_bytes`. They cannot be extended: they count or number the versions of an item
/// whose fields stay, the first is over the length of a function, and this one restores an article and a file by one rule.
#[tokio::test]
async fn a_version_with_a_field_that_was_deleted_since_is_put_back_without_it() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let (services, system) = (&env.services, Caller::system(None));
        let up = Upload {
            filename: "notes.txt".into(),
            bytes: b"plain words".to_vec(),
            ..Upload::default()
        };
        let file = services.files.upload(up, &admin).await.unwrap()["id"]
            .as_i64()
            .unwrap();
        let of_article = version_with_codename(&env, "articles", ITEM, &admin).await;
        let of_file = version_with_codename(&env, "files", file.into(), &admin).await;
        for collection in ["articles", "files"] {
            let gone = services
                .schema
                .delete_field(collection, "codename", &system)
                .await;
            gone.unwrap();
        }
        for who in [&admin, &editor] {
            rename(&env, &admin, "Renamed").await;
            let restored = services
                .revisions
                .restore("articles", ITEM, of_article, who)
                .await;
            assert_eq!(restored, Ok(()));
            assert_eq!(title_of(&env, &admin).await, "With a codename");
        }
        let renamed = services
            .files
            .update(file, &json!({"title": "Renamed"}), &admin)
            .await;
        assert_eq!(renamed.unwrap()["title"], "Renamed");
        let restored = services.files.restore(file, of_file, &admin).await.unwrap();
        assert_eq!(restored["title"], "With a codename");
        assert_eq!(restored.get("codename"), None);
    })
    .await;
}
