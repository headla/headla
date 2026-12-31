//! A collection that links to another one, for the tests of what a deletion takes with it.

use headla_core::{Audit, Caller, Collection, Field, FieldType};
use headla_db::{PgSchemaRepository, SchemaRepository};

fn audit() -> Audit {
    Audit::new(&Caller::system(None), "create", "collections", "comments")
}

/// The comments with a link to their article, and the field of the articles that shows its comments.
pub async fn add_comments(model: &PgSchemaRepository) {
    let mut article = Field::new("article", FieldType::M2o);
    article.related_collection = Some("articles".into());
    let comments = Collection {
        collection: "comments".into(),
        fields: vec![Field::primary_key(), article],
        ..Default::default()
    };
    let made = model.create_collection(&comments, audit()).await;
    made.expect("the comments");
    let mut replies = Field::new("replies", FieldType::O2m);
    replies.related_collection = Some("comments".into());
    replies.related_field = Some("article".into());
    let added = model.add_field("articles", &replies, None, 9, audit());
    added.await.expect("the field that shows them");
}
