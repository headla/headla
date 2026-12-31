//! Helpers of the recipe tests (issue #533): a small schema of titled collections, a request and a plan, shared by the tests
//! of the recipes, the alias and the one-to-one, so each test file keeps only its own cases.

use super::*;
use crate::model::{Collection, Field, FieldType};

/// A schema of the collections `names`, each with its key and a text field `title`.
pub(super) fn snapshot(names: &[&str]) -> Snapshot {
    let c = |name: &&str| Collection {
        collection: (*name).into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    Snapshot {
        collections: names.iter().map(c).collect(),
        ..Default::default()
    }
}

/// A request to relate `collection` to `related` through `field`, with the name of the alias on the other side.
pub(super) fn with_alias(
    collection: &str,
    related: &str,
    field: Option<&str>,
    alias: Option<&str>,
) -> RelationRequest {
    RelationRequest {
        alias: alias.map(String::from),
        ..request(collection, related, field)
    }
}

/// A request to relate `collection` to `related` through `field`, with the name of the junction of a many-to-many.
pub(super) fn with_junction(
    collection: &str,
    related: &str,
    field: Option<&str>,
    junction: Option<&str>,
) -> RelationRequest {
    RelationRequest {
        junction: junction.map(String::from),
        ..request(collection, related, field)
    }
}

/// A request to relate `collection` to `related` through `field`; the rest is left out.
fn request(collection: &str, related: &str, field: Option<&str>) -> RelationRequest {
    RelationRequest {
        junction_id_type: None,
        collection: collection.into(),
        related: related.into(),
        field: field.map(String::from),
        ..Default::default()
    }
}

/// What the recipe `id` plans for `req` on the blog: posts, tags and comments.
pub(super) fn on_blog(id: &str, req: &RelationRequest) -> ApiResult<Plan> {
    plan(id, req, &snapshot(&["posts", "tags", "comments"]))
}

/// What the recipe `id` plans for `req` on `snap`.
pub(super) fn plan(id: &str, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan> {
    kind(id).map_or_else(
        || Err(ApiError::invalid_payload("no such recipe")),
        |r| checked_plan(r, req, snap),
    )
}
