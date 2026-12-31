//! The shared relation suite: every registered relation kind goes through the same scenario against real
//! PostgreSQL: make the relation with the recipe of the kind (the same id), write an item that links a target, read it
//! deep, change the link, unlink it, remove the target (the delete rule of the kind), and read through a role that may or
//! may not read the target (and, for a kind that links through other rows, those rows). A field that holds one target is
//! written with its key and a field that holds many with a list of keys. A kind that is added to the registry is run here
//! without a line being added to this file.

mod collections_common;

use collections_common::query;
use headla_core::model::recipes::{self, RelationRequest};
use headla_core::model::relations::{self, DeleteRule, RelationKind, Shape};
use headla_core::{Caller, Key};
use headla_services::NewCollection;
use headla_testkit::{with_env, Env, EDITOR_PW};
use serde_json::{json, Value};

fn collection(name: &str) -> NewCollection {
    let mut title = headla_core::Field::new("title", headla_core::model::types::string::TYPE);
    title.required = true;
    NewCollection {
        description: "Relation suite".into(),
        ..NewCollection::numbered(name, vec![title])
    }
}

/// `targets` and `owners`, then the relation of the kind: the owners get a field `link` that reads the targets.
async fn define(env: &Env, kind: &dyn RelationKind, sys: &Caller) {
    let schema = &env.services.schema;
    for name in ["targets", "owners"] {
        schema
            .create_collection(collection(name), sys)
            .await
            .unwrap();
    }
    // The collection the recipe starts at: the owners, or (for the side of a one-to-one without the key) the targets.
    let (recipe, reversed) = kind.made_by();
    let (collection, related) = if reversed {
        ("targets", "owners")
    } else {
        ("owners", "targets")
    };
    // A many-to-one refuses the name of a field on the other side (issue #2033); its `link` is the field that holds the key.
    let takes_alias = recipes::kind(recipe).is_some_and(|r| r.takes_alias());
    let request = RelationRequest {
        junction_id_type: None,
        collection: collection.into(),
        related: related.into(),
        field: Some("link".into()),
        alias: takes_alias.then(|| "link".into()),
        ..Default::default()
    };
    schema.create_relation(recipe, &request, sys).await.unwrap();
}

/// What is written to link `key`: the key, or a list of keys for a field that holds many.
fn link_to(shape: Shape, key: Key) -> Value {
    match shape {
        Shape::One => json!(key),
        Shape::Many => json!([key]),
    }
}

/// What is written to unlink everything.
fn unlink_all(shape: Shape) -> Value {
    match shape {
        Shape::One => Value::Null,
        Shape::Many => json!([]),
    }
}

/// Is the field empty: no target, or an empty list.
fn is_empty(shape: Shape, value: &Value) -> bool {
    match shape {
        Shape::One => value.is_null(),
        Shape::Many => value.as_array().is_some_and(Vec::is_empty),
    }
}

/// The collection that holds the rows linking `owners.link` to its targets (the targets, or a junction).
async fn link_collection(env: &Env, sys: &Caller) -> String {
    let owners = env
        .services
        .schema
        .model_view_of("owners", sys)
        .await
        .unwrap();
    let field = owners.field("link").cloned().unwrap();
    let link = relations::of(&field).and_then(|kind| kind.link(&field));
    link.map(|l| l.collection)
        .unwrap_or_else(|| "targets".into())
}

async fn target(env: &Env, title: &str, sys: &Caller) -> Key {
    let body = json!({ "title": title });
    env.services
        .items
        .create("targets", &body, sys)
        .await
        .unwrap()
}

async fn read(env: &Env, id: Key, who: &Caller) -> Value {
    let q = query(&[("fields", "title,link.*")]);
    env.services.items.get("owners", id, &q, who).await.unwrap()
}

/// What a field of this shape holds when it has a target (`one`) in it.
fn holds(shape: Shape, value: &Value, title: &str) -> bool {
    match shape {
        Shape::One => value["title"] == title,
        Shape::Many => value
            .as_array()
            .is_some_and(|list| list.iter().any(|t| t["title"] == title)),
    }
}

async fn scenario(env: std::sync::Arc<Env>, kind: &'static dyn RelationKind) {
    let sys = Caller::system(None);
    let (items, shape) = (&env.services.items, kind.shape());
    define(&env, kind, &sys).await;
    let (first, second) = (
        target(&env, "First", &sys).await,
        target(&env, "Second", &sys).await,
    );
    let body = json!({"title": "Owner", "link": link_to(shape, first)});
    let owner = items.create("owners", &body, &sys).await.unwrap();
    // A deep read gives the target through the ordinary read.
    assert!(holds(
        shape,
        &read(&env, owner, &sys).await["link"],
        "First"
    ));
    // Changing the link.
    let change = json!({"link": link_to(shape, second)});
    items.update("owners", owner, &change, &sys).await.unwrap();
    let now = read(&env, owner, &sys).await["link"].clone();
    assert!(holds(shape, &now, "Second"));
    assert!(
        shape == Shape::One || !holds(shape, &now, "First"),
        "the old link is gone"
    );
    // Unlinking.
    let none = json!({"link": unlink_all(shape)});
    items.update("owners", owner, &none, &sys).await.unwrap();
    assert!(is_empty(shape, &read(&env, owner, &sys).await["link"]));
    // The delete rule of the kind: a removed target leaves the field empty.
    let again = json!({"link": link_to(shape, first)});
    items.update("owners", owner, &again, &sys).await.unwrap();
    items.delete("targets", first, &sys).await.unwrap();
    match kind.delete_rule() {
        DeleteRule::SetNull => {
            assert!(is_empty(shape, &read(&env, owner, &sys).await["link"]));
        }
        DeleteRule::Cascade => {
            assert!(items.get("owners", owner, &query(&[]), &sys).await.is_err());
        }
        DeleteRule::Restrict => panic!("a target that is kept is not removed here"),
    }
    permissions_on_the_target(&env, kind, (owner, second)).await;
}

/// A role that may read the owners but not the targets gets no target; with the grant on the targets (and on the rows that
/// link them, when those are other rows) it does.
async fn permissions_on_the_target(
    env: &Env,
    kind: &dyn RelationKind,
    (owner, second): (Key, Key),
) {
    let sys = Caller::system(None);
    let (items, shape) = (&env.services.items, kind.shape());
    let relink = json!({"link": link_to(shape, second)});
    items.update("owners", owner, &relink, &sys).await.unwrap();
    let roles = &env.services.roles;
    roles
        .set_grant("editor", "owners", "select", Some("allow"), None, &sys)
        .await
        .unwrap();
    let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
    assert!(is_empty(shape, &read(env, owner, &editor).await["link"]));
    roles
        .set_grant("editor", "targets", "select", Some("allow"), None, &sys)
        .await
        .unwrap();
    let carrier = link_collection(env, &sys).await;
    if carrier != "targets" {
        let seen = read(env, owner, &editor).await["link"].clone();
        assert!(is_empty(shape, &seen), "the targets alone are not enough");
        roles
            .set_grant("editor", &carrier, "select", Some("allow"), None, &sys)
            .await
            .unwrap();
    }
    assert!(holds(
        shape,
        &read(env, owner, &editor).await["link"],
        "Second"
    ));
}

#[tokio::test]
async fn every_registered_relation_kind_passes_the_shared_suite() {
    assert!(!relations::shared().all().is_empty());
    for kind in relations::shared().all().iter().copied() {
        with_env(true, move |env| async move { scenario(env, kind).await }).await;
    }
}
