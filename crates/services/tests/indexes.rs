//! Indexes on a real database (issue #222): a field's own index, an index on several fields, what the data model reads back, what a
//! rename and a dropped field do to them, what is refused, and that the planner uses an index for a list with a filter and a sort.

use headla_core::model::rename::Change;
use headla_core::{Caller, Field, FieldType};
use headla_services::{FieldPatch, NewCollection, RenameRequest};
use headla_testkit::{with_env, Env};

fn posts() -> NewCollection {
    let mut status = Field::new("status", FieldType::String);
    status.index = true;
    let mut body = Field::new("body", FieldType::Text);
    body.full_text = true;
    NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "posts".into(),
        is_single: false,
        icon: String::new(),
        color: String::new(),
        description: String::new(),
        fields: vec![status, Field::new("views", FieldType::Integer), body],
    }
}

/// The definitions of the indexes of `table` that a person manages: not the primary key, and not the indexes of the search (the trigram indexes
/// of issue #105 and the full-text indexes of issue #29), which Headla makes for every text field.
async fn indexes_of(env: &Env, table: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = $1 AND indexname NOT LIKE '%_pkey' AND indexname NOT LIKE 'headla_trgm_%' AND indexname NOT LIKE 'headla_fts_%' ORDER BY indexdef",
    )
    .bind(table)
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default()
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn index(on: bool) -> FieldPatch {
    FieldPatch {
        index: Some(on),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_field_and_several_fields_are_indexed_and_read_back() {
    with_env(false, |env| async move {
        let (sys, schema) = (Caller::system(None), &env.services.schema);
        schema.create_collection(posts(), &sys).await.unwrap();
        let c = schema.find("posts").await.unwrap();
        assert!(c.field("status").is_some_and(|f| f.index));
        assert!(!c.field("views").is_some_and(|f| f.index));
        let own = indexes_of(&env, "posts").await;
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].contains("(status NULLS FIRST)"), "{own:?}");
        let made = schema
            .create_index("posts", names(&["status", "views"]), &sys)
            .await
            .unwrap();
        assert_eq!(schema.find("posts").await.unwrap().indexes, vec![made]);
        let all = indexes_of(&env, "posts").await;
        assert!(
            all.iter()
                .any(|d| d.contains("(status NULLS FIRST, views NULLS FIRST)")),
            "{all:?}"
        );
        schema
            .update_field("posts", "views", &index(true), &sys)
            .await
            .unwrap();
        assert_eq!(indexes_of(&env, "posts").await.len(), 3);
        // An index that asks to be unique is made unique, not only recorded as unique (issue #286: the pair of a junction).
        let pair = headla_core::Index {
            name: "posts_views_body_u".into(),
            fields: names(&["views", "body"]),
            unique: true,
        };
        let audit = headla_core::Audit::new(&sys, "create", "indexes", "posts");
        env.repos
            .schema
            .add_index("posts", &pair, audit)
            .await
            .unwrap();
        let all = indexes_of(&env, "posts").await;
        assert!(
            all.iter()
                .any(|d| d.starts_with("CREATE UNIQUE INDEX posts_views_body_u")),
            "{all:?}"
        );
        schema
            .delete_index("posts", "posts_views_body_u", &sys)
            .await
            .unwrap();
        for field in ["views", "status"] {
            schema
                .update_field("posts", field, &index(false), &sys)
                .await
                .unwrap();
        }
        let left = indexes_of(&env, "posts").await;
        assert_eq!(left.len(), 1, "{left:?}");
        let c = schema.find("posts").await.unwrap();
        assert!(!c.field("status").is_some_and(|f| f.index));
    })
    .await;
}

#[tokio::test]
async fn a_rename_and_a_dropped_field_take_the_indexes_along() {
    with_env(false, |env| async move {
        let (sys, schema) = (Caller::system(None), &env.services.schema);
        schema.create_collection(posts(), &sys).await.unwrap();
        schema
            .create_index("posts", names(&["status", "views"]), &sys)
            .await
            .unwrap();
        let change = Change::Field {
            collection: "posts".into(),
            old: "status".into(),
            new: "state".into(),
        };
        schema
            .rename(change, RenameRequest { alias_days: 0 }, &sys)
            .await
            .unwrap();
        let c = schema.find("posts").await.unwrap();
        assert!(
            c.field("state").is_some_and(|f| f.index),
            "the field's own index follows its key"
        );
        assert_eq!(c.indexes[0].fields, names(&["state", "views"]));
        schema.delete_field("posts", "views", &sys).await.unwrap();
        let c = schema.find("posts").await.unwrap();
        assert!(
            c.indexes.is_empty(),
            "an index on a dropped column is gone: {:?}",
            c.indexes
        );
        assert_eq!(
            indexes_of(&env, "posts").await.len(),
            1,
            "only the index of `state` is left"
        );
        let long = schema
            .create_index("posts", names(&["state", "body"]), &sys)
            .await;
        assert!(long.is_err(), "long text cannot be indexed");
        schema.delete_field("posts", "state", &sys).await.unwrap();
        assert!(indexes_of(&env, "posts").await.is_empty());
        schema.delete_collection("posts", &sys).await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn an_index_that_cannot_be_made_is_refused_and_a_list_uses_one_that_helps() {
    with_env(false, |env| async move {
        let (sys, schema) = (Caller::system(None), &env.services.schema);
        schema.create_collection(posts(), &sys).await.unwrap();
        let mut notes = Field::new("notes", FieldType::Text);
        notes.index = true;
        assert!(schema.create_field("posts", notes, &sys).await.is_err());
        let mut slug = Field::new("slug", FieldType::String);
        slug.unique = true;
        slug.index = true;
        assert!(schema.create_field("posts", slug, &sys).await.is_err());
        let fields = names(&["status", "views"]);
        assert!(schema.create_index("posts", fields.clone(), &sys).await.is_ok());
        assert!(schema.create_index("posts", fields, &sys).await.is_err());
        sqlx::query(
            "INSERT INTO posts (status, views, body) SELECT CASE WHEN g % 3 = 0 THEN 'draft' ELSE 'published' END, (g * 7919) % 100000, 'x' FROM generate_series(1, 30000) g",
        )
        .execute(&env.db.pool)
        .await
        .unwrap();
        sqlx::query("ANALYZE posts").execute(&env.db.pool).await.unwrap();
        let plan: Vec<String> = sqlx::query_scalar(
            "EXPLAIN SELECT id FROM posts WHERE status = 'published' ORDER BY views DESC NULLS LAST, id ASC LIMIT 20",
        )
        .fetch_all(&env.db.pool)
        .await
        .unwrap();
        let plan = plan.join("\n");
        assert!(plan.contains("Index") && plan.contains("posts_status_views_"), "{plan}");
    })
    .await;
}

/// The definitions of the full-text indexes of `posts` (issue #29).
async fn full_text_of_posts(env: &Env) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'posts' AND indexname LIKE 'headla_fts_%'",
    )
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default()
}

// Closest test: `a_field_and_several_fields_are_indexed_and_read_back`, which counts the indexes a person manages and leaves the search's out;
// this one reads the search's own index of a long text, which that test would take over 50 lines.
#[tokio::test]
async fn a_long_text_field_gets_its_full_text_index_when_it_is_made_and_a_short_one_does_not() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        env.services
            .schema
            .create_collection(posts(), &sys)
            .await
            .unwrap();
        let defs = full_text_of_posts(&env).await;
        assert_eq!(defs.len(), 1, "{defs:?}");
        assert!(
            defs[0]
                .contains(r#"USING gin (to_tsvector('simple'::regconfig, "left"(body, 50000)))"#),
            "{defs:?}"
        );
        // A long text whose words would make a `tsvector` over 1 MB, which PostgreSQL refuses, still saves and is still found (review round 3 of
        // #29): the words are read from its first 50,000 letters, and a word after them is still found by its letters.
        let words: Vec<String> = (0..200_000).map(|i| format!("w{i}")).collect();
        let body = words.join(" ");
        assert!(body.len() > 1_000_000);
        let saved = env
            .services
            .items
            .create("posts", &serde_json::json!({"body": body}), &sys)
            .await;
        assert!(saved.is_ok(), "{saved:?}");
        for word in ["w12", "w199999"] {
            let q = headla_core::Query {
                fields: vec!["id".into()],
                search: Some(word.into()),
                ..Default::default()
            };
            let found = env
                .services
                .items
                .list("posts", &q, &sys)
                .await
                .map(|(data, _)| data);
            assert_eq!(found.ok(), Some(serde_json::json!([{"id": 1}])), "{word}");
        }
    })
    .await;
}

// Closest test: `a_long_text_field_gets_its_full_text_index_when_it_is_made_and_a_short_one_does_not` above, which makes the field with its
// switch on; with a save of a text over 1 MB it is at 35 lines, and the switch changed both ways (issue #293) takes it past 50.
#[tokio::test]
async fn the_full_text_switch_drops_and_makes_the_index_and_is_refused_on_a_short_text() {
    with_env(false, |env| async move {
        let (sys, schema) = (Caller::system(None), &env.services.schema);
        schema.create_collection(posts(), &sys).await.unwrap();
        let switch = |on: bool| FieldPatch {
            full_text: Some(on),
            ..Default::default()
        };
        let read = || async {
            schema
                .find("posts")
                .await
                .ok()
                .and_then(|c| c.field("body").map(|f| f.full_text))
        };
        schema
            .update_field("posts", "body", &switch(false), &sys)
            .await
            .unwrap();
        assert_eq!(read().await, Some(false));
        assert!(
            full_text_of_posts(&env).await.is_empty(),
            "no index where the switch is off"
        );
        schema
            .update_field("posts", "body", &switch(true), &sys)
            .await
            .unwrap();
        assert_eq!(read().await, Some(true));
        assert_eq!(full_text_of_posts(&env).await.len(), 1);
        let refused = schema
            .update_field("posts", "status", &switch(true), &sys)
            .await;
        let names_switch =
            |e: &headla_core::ApiError| e.field_errors().iter().any(|f| f.field == "full_text");
        assert!(refused.as_ref().is_err_and(names_switch), "{refused:?}");
        let mut title = Field::new("title", FieldType::String);
        title.full_text = true;
        assert!(
            schema.create_field("posts", title, &sys).await.is_err(),
            "a new short text cannot have it either"
        );
    })
    .await;
}
