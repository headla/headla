//! The draft and the scheduled changes of a file (issue #1470), below `/files/{id}`: `/items` refuses the collection `files`, so this is the
//! only way to them. A change of a file through an item that links to it is here too (issues #1626 and #1699).
//!
//! The closest tests are `file_versions.rs`, which reads and restores the versions of a file and whose helpers want an answer 200, and
//! `revisions_http.rs` of `crates/server/tests`, which goes over the same operations of an article. Neither can be extended: what a file adds
//! (the facts Headla keeps, the name that is cleaned) is no part of an article, and the merge gate runs only the tests of the crate a change is in.

mod common;

use axum::Router;
use common::{as_admin, send, DOC};
use headla_services::files::Upload;
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};

/// The API with one file in it: the router, the administrator's token and the address of the file.
async fn with_file(env: &Env) -> (Router, String, String) {
    let (app, admin) = as_admin(env).await;
    let up = Upload {
        filename: "first.txt".into(),
        bytes: b"plain words".to_vec(),
        ..Upload::default()
    };
    let person = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    let file = env.offline_services().files.upload(up, &person).await;
    let path = format!("/files/{}", file.unwrap()["id"]);
    (app, admin, path)
}

/// The status of a request of the administrator and the `data` of its answer.
async fn ask((app, admin): (&Router, &str), method: &str, path: &str, body: Value) -> (u16, Value) {
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let (status, mut v) = send(app, method, path, Some(admin), &text).await;
    let data = v["data"].take();
    (status, if status < 300 { data } else { v })
}

#[tokio::test]
async fn a_draft_of_a_file_waits_and_is_published_or_thrown_away() {
    with_env(true, |env| async move {
        let (app, admin, path) = with_file(&env).await;
        let at = (&app, admin.as_str());
        let draft = format!("{path}/draft");
        assert_eq!(
            ask(at, "GET", &draft, Value::Null).await,
            (200, Value::Null)
        );
        for known in ["type", "size", "checksum", "storage"] {
            let (status, v) = ask(at, "PATCH", &draft, json!({"title": "Later", known: "x"})).await;
            assert_eq!(
                (status, &v["errors"][0]["field"]),
                (400, &json!(known)),
                "{v}"
            );
        }
        let later = json!({"title": " Later ", "filename": "../up/later.txt"});
        let (status, saved) = ask(at, "PATCH", &draft, later).await;
        assert_eq!(
            (status, &saved["data"]),
            (200, &json!({"title": "Later", "filename": "later.txt"}))
        );
        let (_, live) = ask(at, "GET", &path, Value::Null).await;
        assert_eq!(live["title"], "first", "the file is as it was");
        let publish = format!("{path}/publish");
        assert_eq!(ask(at, "POST", &publish, Value::Null).await.0, 400);
        let seen = json!({"version": saved["version"]});
        let (status, file) = ask(at, "POST", &publish, seen).await;
        assert_eq!(
            (status, &file["filename"]),
            (200, &json!("later.txt")),
            "{file}"
        );
        let (status, never) = ask(at, "PATCH", &draft, json!({"title": "Never"})).await;
        assert_eq!(status, 200);
        assert_ne!(never["version"], saved["version"]);
        let old = json!({"version": saved["version"]});
        assert_eq!(ask(at, "POST", &publish, old).await.0, 409);
        assert_eq!(ask(at, "DELETE", &draft, Value::Null).await.0, 204);
        assert_eq!(ask(at, "DELETE", &draft, Value::Null).await.0, 404);
    })
    .await;
}

#[tokio::test]
async fn a_change_of_a_file_is_scheduled_listed_and_cancelled() {
    with_env(true, |env| async move {
        let (app, admin, path) = with_file(&env).await;
        let at = (&app, admin.as_str());
        let schedules = format!("{path}/schedules");
        let change = |changes: Value| json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": changes});
        let (status, v) = ask(at, "POST", &schedules, change(json!({"type": "text/html"}))).await;
        assert_eq!((status, &v["errors"][0]["field"]), (400, &json!("type")), "{v}");
        let (status, set) = ask(at, "POST", &schedules, change(json!({"title": "Later"}))).await;
        assert_eq!((status, &set["changes"]), (200, &json!({"title": "Later"})));
        let (_, all) = ask(at, "GET", &schedules, Value::Null).await;
        assert_eq!(all.as_array().map(Vec::len), Some(1));
        let one = format!("{schedules}/{}", set["id"]);
        assert_eq!(ask(at, "DELETE", &one, Value::Null).await.0, 204);
        assert_eq!(ask(at, "DELETE", &one, Value::Null).await.0, 404);
    })
    .await;
}

// Issue #1626. The closest test is `a_file_changed_through_a_relation_field_gets_a_clean_name_that_fits_its_type` of `headla-services`; it cannot be
// extended: its rows are in memory, and this one holds that PostgreSQL gives the type of the file to a caller who changes it through an article.
#[tokio::test]
async fn a_file_changed_through_an_article_keeps_the_rules_of_a_file() {
    with_env(true, |env| async move {
        let (app, admin, path) = with_file(&env).await;
        let at = (&app, admin.as_str());
        let kind =
            json!({"kind": "o2o", "collection": "articles", "related": "files", "field": "banner"});
        let (status, v) = ask(at, "POST", "/relations", kind).await;
        assert!(status < 300, "{status} {v}");
        let id: i64 = path.trim_start_matches("/files/").parse().unwrap();
        let banner = |change: Value| {
            let mut file = json!({ "id": id });
            let fields = change.as_object().cloned().unwrap();
            file.as_object_mut().unwrap().extend(fields);
            json!({ "banner": file })
        };
        let change = banner(json!({"filename": "../up/x.exe", "title": " Later "}));
        let (status, v) = ask(at, "PATCH", "/items/articles/1", change).await;
        assert_eq!(status, 200, "{v}");
        let (_, file) = ask(at, "GET", &path, Value::Null).await;
        let kept = (&file["filename"], &file["title"]);
        assert_eq!(kept, (&json!("x.exe.txt"), &json!("Later")));
        for known in ["type", "size", "checksum", "storage"] {
            let change = banner(json!({"title": "Never", known: "x"}));
            let (status, v) = ask(at, "PATCH", "/items/articles/1", change).await;
            let said = (status, &v["errors"][0]["field"]);
            assert_eq!(said, (400, &json!(known)), "{v}");
        }
        assert_eq!(ask(at, "GET", &path, Value::Null).await.1, file);
        // A new file comes from an upload only (issue #1699): the refusal names the relation field, and no file is made.
        let files = "/files?fields=id&limit=1000";
        let before = ask(at, "GET", files, Value::Null).await;
        let new = json!({"title": "Never", "banner": {"filename": "a.png"}});
        for (method, to) in [("PATCH", "/items/articles/1"), ("POST", "/items/articles")] {
            let (status, v) = ask(at, method, to, new.clone()).await;
            let said = (status, &v["errors"][0]["field"]);
            assert_eq!(said, (400, &json!("banner")), "{method}: {v}");
        }
        assert_eq!(ask(at, "GET", files, Value::Null).await, before);
    })
    .await;
}

/// The document describes each of these routes as it does the one of an item, without the collection and among the files.
#[test]
fn the_document_describes_the_versions_of_a_file_beside_the_file() {
    let paths = DOC.doc()["paths"].as_object().unwrap();
    let mut found = 0;
    for (path, item) in paths {
        let Some(rest) = path.strip_prefix("/items/{collection}/{id}/") else {
            continue;
        };
        let file = &paths[&format!("/files/{{id}}/{rest}")];
        for (method, op) in item.as_object().unwrap() {
            let own = &file[method];
            let named = |op: &Value| -> Vec<String> {
                let all = op["parameters"].as_array().unwrap().iter();
                all.map(|p| p["name"].as_str().unwrap().to_string())
                    .collect()
            };
            let mut wanted = named(op);
            wanted.retain(|name| name != "collection");
            assert_eq!(named(own), wanted, "{method} {path}");
            assert_eq!(own["tags"], json!(["files"]), "{method} {path}");
            assert_eq!(own["requestBody"], op["requestBody"], "{method} {path}");
            found += 1;
        }
    }
    assert_eq!(found, 10);
}
