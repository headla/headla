//! A deleted collection takes its grants with it, and a field that goes because it read what was deleted leaves the grants too (issue #1458).
//!
//! The closest test is `a_deleted_field_leaves_the_column_lists_and_the_presets` in `grant_presets.rs`, whose collection stays and has no
//! links; that file is near the length limit.

#[path = "common/comments.rs"]
mod comments;
mod common;
#[path = "common/schema.rs"]
mod schema;

use comments::add_comments;
use headla_core::{Audit, Caller, Collection, Field, FieldType, Grant, PresetSource, ANON_ROLE};
use headla_db::{Db, PgRoleRepository, PgSchemaRepository, RoleRepository, SchemaRepository};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "collections", "comments")
}

fn collection(name: &str, field: Field) -> Collection {
    Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), field],
        ..Default::default()
    }
}

/// Let the public read `coll`, limited to `columns`.
async fn grant(db: &Db, coll: &str, columns: Option<&[&str]>) {
    let grant = Grant {
        columns: columns.map(|c| c.iter().map(|f| f.to_string()).collect()),
        ..Grant::whole(ANON_ROLE, coll, "select", "allow")
    };
    let roles = PgRoleRepository { db: db.clone() };
    let saved = roles.replace_grant(&grant, Some("allow"), PresetSource::Given, audit("update"));
    saved.await.expect("the grant");
}

/// The grants as `collection: columns`, in the order of the collections.
async fn grants(db: &Db) -> Vec<String> {
    let mut all = db.load_snapshot().await.expect("the data model").grants;
    all.sort_by(|a, b| a.collection.cmp(&b.collection));
    let shown = |g: &Grant| match &g.columns {
        Some(columns) => format!("{}: {}", g.collection, columns.join(", ")),
        None => format!("{}: all", g.collection),
    };
    all.iter().map(shown).collect()
}

#[tokio::test]
async fn a_deleted_collection_takes_its_grants_and_the_names_of_the_fields_that_read_it() {
    let Some(db) = schema::schema("deleted_collection").await else {
        return;
    };
    let model = PgSchemaRepository { db: db.clone() };
    let articles = collection("articles", Field::new("title", FieldType::String));
    let made = model.create_collection(&articles, audit("create")).await;
    made.expect("the articles");
    add_comments(&model).await;
    grant(&db, "articles", Some(&["title", "replies"])).await;
    grant(&db, "comments", None).await;
    let gone = model.delete_field("comments", "article", audit("delete"));
    gone.await
        .expect("the link is deleted, and the field that shows it");
    let without_link = grants(&db).await;
    let gone = model.delete_collection("comments", audit("delete"));
    gone.await.expect("the comments are deleted");
    let without_grant = grants(&db).await;
    // The same with the link still there: the collection takes the field that shows it.
    add_comments(&model).await;
    let again = grants(&db).await;
    grant(&db, "articles", Some(&["replies"])).await;
    grant(&db, "comments", Some(&["article"])).await;
    let gone = model.delete_collection("comments", audit("delete"));
    gone.await.expect("the comments are deleted again");
    let without_both = grants(&db).await;
    db.drop_schema().await;
    assert_eq!(without_link, ["articles: title", "comments: all"]);
    assert_eq!(without_grant, ["articles: title"]);
    assert_eq!(again, ["articles: title"]);
    assert_eq!(without_both, ["articles: "]);
}
