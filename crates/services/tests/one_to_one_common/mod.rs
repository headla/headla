//! Shared by the one-to-one integration tests: the collections of the people and their profiles, and a read of one item.

#![allow(dead_code)]

#[path = "../collections_common/mod.rs"]
mod collections_common;

use collections_common::collection_of;
use headla_core::model::recipes::RelationRequest;
use headla_core::{Caller, Key, Query};
use headla_services::NewCollection;
use headla_testkit::Env;
use serde_json::Value;

pub fn collection(name: &str, field: &str) -> NewCollection {
    collection_of(name, "number", field, false)
}

pub fn fields(list: &str) -> Query {
    Query::parse(&[("fields".to_string(), list.to_string())]).unwrap()
}

/// `members` and `profiles`, and the one-to-one: `profiles.member` holds the key, `members.profile` shows the profile.
pub async fn people(env: &Env, sys: &Caller, rule: Option<&str>, required: bool) {
    let schema = &env.services.schema;
    for (name, field) in [("members", "name"), ("profiles", "bio")] {
        schema
            .create_collection(collection(name, field), sys)
            .await
            .unwrap();
    }
    let request = RelationRequest {
        junction_id_type: None,
        collection: "profiles".into(),
        related: "members".into(),
        field: Some("member".into()),
        alias: Some("profile".into()),
        on_delete: rule.map(String::from),
        required,
        ..Default::default()
    };
    schema.create_relation("o2o", &request, sys).await.unwrap();
}

pub async fn read(env: &Env, coll: &str, id: Key, list: &str, who: &Caller) -> Value {
    env.services
        .items
        .get(coll, id, &fields(list), who)
        .await
        .unwrap()
}
