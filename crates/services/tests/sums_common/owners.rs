//! The collection `sums` with a relation to `owners`: how it is made, and how its fields get formulas and rules.

use super::collections_common::collection_of;
use super::world;
use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiError, Caller};
use headla_services::FieldPatch;
use headla_testkit::Env;
use serde_json::json;

/// `sums` with a relation of the kind `kind` to `owners`: a one-to-many `owners.sums` over the key `sums.owner`, a one-to-one with the
/// same two fields, or a many-to-many `owners.sums` through the junction `owners_sums`.
pub async fn owned(env: &Env, kind: &str) -> Caller {
    let sys = world(env, vec![]).await;
    let schema = &env.services.schema;
    let owners = collection_of("owners", "number", "name", false);
    schema.create_collection(owners, &sys).await.unwrap();
    let held_by_sums = kind == "o2o";
    let (collection, related) = if held_by_sums {
        ("sums", "owners")
    } else {
        ("owners", "sums")
    };
    let request = RelationRequest {
        collection: collection.into(),
        related: related.into(),
        field: (kind != "m2m").then(|| "owner".into()),
        alias: Some("sums".into()),
        ..Default::default()
    };
    schema.create_relation(kind, &request, &sys).await.unwrap();
    sys
}

/// Give `field` of `coll` a formula or rules.
pub async fn change(env: &Env, (coll, field): (&str, &str), patch: FieldPatch, sys: &Caller) {
    let schema = &env.services.schema;
    schema.update_field(coll, field, &patch, sys).await.unwrap();
}

/// `c` reads the key of the owner, so it changes with each move.
pub async fn c_reads_the_owner(env: &Env, sys: &Caller) {
    let formula = Some(json!("coalesce(owner, 0) * 10 + a"));
    let patch = FieldPatch {
        formula,
        ..Default::default()
    };
    change(env, ("sums", "c"), patch, sys).await;
}

/// One rule that does `action` while `when` is true.
pub fn rule(action: &str, when: &str) -> FieldPatch {
    FieldPatch {
        rules: Some(json!([{"action": action, "when": when}])),
        ..Default::default()
    }
}

/// The field a refused write names.
pub fn refused_at<T: std::fmt::Debug>(done: Result<T, ApiError>) -> String {
    match done {
        Err(ApiError::Invalid(bad)) => bad.iter().map(|b| b.field.as_str()).collect(),
        other => panic!("not refused at a field: {other:?}"),
    }
}
