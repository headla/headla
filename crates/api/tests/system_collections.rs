//! System collections over HTTP (issue #1378): `/collections` marks them, and every route below `/items`, and the export (issue #1436),
//! refuses them with the route that answers for them.
//!
//! The closest tests are `collection_order.rs`, which reads `/collections` and writes the order of the demo, and `files.rs` of
//! `crates/server/tests`, which uploads real files. Neither can be extended: this one goes over every operation of the OpenAPI document for
//! every system collection, and the merge gate runs only the tests of the crate a change is in.

mod common;

use axum::Router;
use common::{as_admin, send, DOC};
use headla_api::{AppState, Edge};
use headla_core::model::system::SYSTEM_COLLECTIONS;
use headla_core::{Audit, Caller, Collection, Field};
use headla_testkit::with_env;
use serde_json::{json, Value};
use std::sync::Arc;

/// Every operation below `/items/{collection}` of the document and the export, as (method, path), with `collection` in its place.
fn item_operations(collection: &str) -> Vec<(String, String)> {
    let doc = DOC.doc();
    let mut found = vec![("GET".to_string(), format!("/export/{collection}"))];
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        let Some(rest) = path.strip_prefix("/items/{collection}") else {
            continue;
        };
        let rest = ["{id}", "{version}", "{schedule}"]
            .iter()
            .fold(rest.to_string(), |r, name| r.replace(name, "1"));
        for method in item.as_object().into_iter().flatten().map(|(m, _)| m) {
            found.push((method.to_uppercase(), format!("/items/{collection}{rest}")));
        }
    }
    found
}

/// Every operation below `/items`, and the export, refuses the collection `name` through `app`, and says which route answers for it.
async fn refused(app: &Router, (name, route): (&str, &str), token: Option<&str>) {
    let operations = item_operations(name);
    assert!(operations.len() >= 18, "{operations:?}");
    for (method, path) in operations {
        let (status, v) = send(app, &method, &path, token, "{}").await;
        let code = v["code"].as_str();
        assert_eq!(
            (status, code),
            (404, Some("UNKNOWN_ROUTE")),
            "{method} {path}: {v}"
        );
        let told = v["detail"].as_str().unwrap_or_default();
        let route = format!("through {route}.");
        assert!(told.contains(&route), "{method} {path}: {told}");
    }
}

#[tokio::test]
async fn every_route_of_items_refuses_a_system_collection_and_names_its_route() {
    with_env(true, |env| async move {
        // The routes without the layers around them: the general rate limit counts fewer requests than there are operations here.
        let services = Arc::new(env.offline_services());
        let edge = Edge::standard(&services);
        let items = headla_api::items::routes().with_state(AppState { services, edge });
        for own in SYSTEM_COLLECTIONS {
            let read = &DOC.doc()["paths"][own.1]["get"];
            assert!(read.is_object(), "{own:?} is not a route that is read");
            refused(&items, own, None).await;
        }
        // Through the whole API, for the administrator too.
        let (app, admin) = as_admin(&env).await;
        let token = Some(admin.as_str());
        let files = SYSTEM_COLLECTIONS.into_iter().find(|c| c.0 == "files");
        refused(&app, files.unwrap(), token).await;
        // A name written in percent signs is the same name; a collection of the project answers as before.
        let (status, _) = send(&app, "GET", "/items/%66iles", token, "").await;
        assert_eq!(status, 404);
        let (status, v) = send(&app, "GET", "/items/articles?limit=1", token, "").await;
        assert_eq!(status, 200, "{v}");
        // The route of the files counts them, as the sidebar of the admin asks: the demo has a cover picture for each of its six articles.
        let (status, v) = send(&app, "GET", "/files?aggregate[count]=*", token, "").await;
        assert_eq!((status, &v["data"]), (200, &json!([{"count": 6}])), "{v}");
    })
    .await;
}

#[tokio::test]
async fn the_collections_say_which_belong_to_headla() {
    with_env(true, |env| async move {
        // A collection of the project that got its name before the name was reserved is the project's (issue #1470).
        let old = Collection {
            collection: "settings".into(),
            id_type: "number".into(),
            fields: vec![Field::primary_key()],
            ..Collection::default()
        };
        let audit = Audit::new(&Caller::system(None), "create", "collections", "settings");
        let made = env.repos.schema.create_collection(&old, audit).await;
        assert!(made.is_ok(), "{made:?}");
        let (app, admin) = as_admin(&env).await;
        let (status, v) = send(&app, "GET", "/collections", Some(&admin), "").await;
        assert_eq!(status, 200, "{v}");
        let marked: Vec<(&str, bool)> = v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| Some((c["collection"].as_str()?, c["system"].as_bool()?)))
            .collect();
        assert_eq!(
            marked,
            [
                ("articles", false),
                ("authors", false),
                ("site_settings", false),
                ("files", true),
                ("settings", false)
            ]
        );
        for (name, system) in marked {
            let path = format!("/collections/{name}");
            let (_, one) = send(&app, "GET", &path, Some(&admin), "").await;
            assert_eq!(one["data"]["system"], json!(system), "{name}");
        }
    })
    .await;
}

/// The operations below `/items` and the export say in the document that a system collection is refused, and no other route does.
#[test]
fn the_document_says_that_items_refuses_a_system_collection() {
    let doc = DOC.doc();
    let told = |path: &str, method: &str| -> String {
        let answers = &doc["paths"][path][method]["responses"];
        answers["404"]["description"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        for method in item.as_object().into_iter().flatten().map(|(m, _)| m) {
            assert_eq!(
                told(path, method).contains("system collection"),
                path.starts_with("/items/") || path == "/export/{collection}",
                "{method} {path}"
            );
        }
    }
    let flag: &Value = &doc["components"]["schemas"]["Collection"]["properties"]["system"];
    assert_eq!(flag["type"], "boolean", "{flag}");
}
