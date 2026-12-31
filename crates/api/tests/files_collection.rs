//! The collection `files` over HTTP: the fields a project adds to it are read and written through `/files` (issue #1436), its pages go by
//! cursor (issue #1470), and what Headla gives every file stays as uploads need it (issues #1447 and #1522).
//!
//! The closest test is `system_collections.rs`, which goes over the routes of every system collection and has no room for these.

mod common;

use axum::Router;
use common::{as_admin, send};
use headla_core::files::OWN_FIELDS;
use headla_services::files::Upload;
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};

/// A small text file of this name the administrator uploads.
async fn uploaded(env: &Env, name: &str) -> Value {
    let up = Upload {
        filename: name.into(),
        bytes: format!("the words of {name}").into_bytes(),
        ..Upload::default()
    };
    let person = env
        .caller("admin@example.com", headla_testkit::ADMIN_PW)
        .await;
    let services = env.offline_services();
    services.files.upload(up, &person.unwrap()).await.unwrap()
}

/// A field the project added to `files` is read and written through `/files`, the only way to it, with the fields and the rights asked for.
#[tokio::test]
async fn the_route_of_the_files_reads_and_writes_a_field_the_project_added() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let token = Some(admin.as_str());
        let field = r#"{"field": "alt_text", "type": "string"}"#;
        let (status, v) = send(&app, "POST", "/fields/files", token, field).await;
        assert_eq!(status, 200, "{v}");
        let file = uploaded(&env, "notes.txt").await;
        let path = format!("/files/{}", file["id"]);
        let (status, v) = send(&app, "PATCH", &path, token, r#"{"alt_text": "A note"}"#).await;
        assert_eq!(
            (status, &v["data"]["alt_text"]),
            (200, &json!("A note")),
            "{v}"
        );
        let asked = format!("{path}?fields=alt_text&rights=update,delete");
        let (status, v) = send(&app, "GET", &asked, token, "").await;
        let wanted =
            json!({"data": {"alt_text": "A note"}, "rights": {"update": true, "delete": true}});
        assert_eq!((status, &v), (200, &wanted));
        let (status, _) = send(&app, "GET", &format!("{path}?rights=publish"), token, "").await;
        assert_eq!(status, 400);
        uploaded(&env, "second.txt").await;
        pages_by_cursor(&app, token).await;
        let (status, v) = send(&app, "PATCH", &path, token, r#"{"nonsense": 1}"#).await;
        assert_eq!(status, 400, "{v}");
        // The name of the collection stays, so its routes and its refusal below `/items` do too.
        let to = r#"{"to": "media"}"#;
        let (status, v) = send(&app, "POST", "/collections/files/rename", token, to).await;
        assert_eq!(status, 400, "{v}");
    })
    .await;
}

/// The two text files (the demo has pictures too), read by cursor (issue #1470): each answer names the next page, null after the last, and says the count asked for.
async fn pages_by_cursor(app: &Router, token: Option<&str>) {
    let texts = "/files?fields=filename&sort=id&limit=1&filter[filename][_ends_with]=.txt";
    let mut next = Some("start".to_string());
    let mut read = vec![];
    while let Some(after) = next.filter(|_| read.len() < 5) {
        let page = format!("{texts}&count=matching&after={after}");
        let (status, v) = send(app, "GET", &page, token, "").await;
        assert_eq!((status, &v["count"]), (200, &json!({"matching": 2})), "{v}");
        read.push(v["data"].clone());
        assert!(v["next"].is_string() || v["next"].is_null(), "{v}");
        next = v["next"].as_str().map(String::from);
    }
    let one = |name: &str| json!([{"filename": name}]);
    assert_eq!(read, [one("notes.txt"), one("second.txt"), json!([])]);
    // A list that is not read by cursor says nothing of a next page.
    let (_, v) = send(app, "GET", texts, token, "").await;
    assert_eq!(v, json!({"data": one("notes.txt")}));
}

/// What Headla gives every file can be neither renamed nor deleted (issue #1447), so uploads go on; a field the project added can. The test
/// above writes such a field and keeps it; this one sends two requests for each field of `files`.
#[tokio::test]
async fn the_fields_every_file_has_stay_and_those_of_the_project_change() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let token = Some(admin.as_str());
        let to = r#"{"to": "renamed"}"#;
        for own in OWN_FIELDS {
            let path = format!("/fields/files/{own}");
            let (renamed, v) = send(&app, "POST", &format!("{path}/rename"), token, to).await;
            assert_eq!(renamed, 400, "{own}: {v}");
            let (deleted, v) = send(&app, "DELETE", &path, token, "").await;
            assert_eq!(deleted, 400, "{own}: {v}");
            let why = v["detail"].as_str().unwrap_or_default();
            assert!(why.contains("deleted"), "{own}: {v}");
        }
        let (status, v) = send(&app, "DELETE", "/collections/files", token, "").await;
        assert_eq!(status, 400, "{v}");
        let file = uploaded(&env, "notes.txt").await;
        let path = format!("/files/{}", file["id"]);
        let (status, v) = send(&app, "GET", &path, token, "").await;
        assert_eq!((status, &v["data"]["filename"]), (200, &json!("notes.txt")));

        let field = r#"{"field": "alt_text", "type": "string"}"#;
        let steps = [
            ("POST", "/fields/files", field, 200),
            ("POST", "/fields/files/alt_text/rename", to, 200),
            ("DELETE", "/fields/files/renamed", "", 204),
        ];
        for (method, path, body, want) in steps {
            let (status, v) = send(&app, method, path, token, body).await;
            assert_eq!(status, want, "{method} {path}: {v}");
        }
    })
    .await;
}

/// The options of the fields every file has that would stop uploads are refused with a 400 (issue #1522), and so is a collection of one
/// file. The test above renames and deletes; this one changes options.
#[tokio::test]
async fn an_option_that_would_stop_uploads_is_refused() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let token = Some(admin.as_str());
        let refused = [
            (
                "/collections/files",
                json!({"meta": {"is_single": true}}),
                "is_single",
            ),
            (
                "/fields/files/type",
                json!({"schema": {"is_unique": true}}),
                "unique",
            ),
            ("/fields/files/size", json!({"unique": true}), "unique"),
            (
                "/fields/files/title",
                json!({"meta": {"formula": "'x'"}}),
                "formula",
            ),
            (
                "/fields/files/title",
                json!({"meta": {"options": {"choices": ["a"]}, "control_options": {}, "format_options": {}}}),
                "choices",
            ),
            (
                "/fields/files/type",
                json!({"meta": {"control": "color"}}),
                "control",
            ),
        ];
        for (path, body, option) in refused {
            let (status, v) = send(&app, "PATCH", path, token, &body.to_string()).await;
            assert_eq!(status, 400, "{path} {body}: {v}");
            assert_eq!(v["errors"][0]["field"], option, "{path} {body}: {v}");
        }
    })
    .await;
}

/// Each field every file has is taken as it was read, which is no change, and with new words and a new look, and a second upload of the same
/// kind still goes through (issue #1522). The closest test, the one above, has the changes that are refused.
#[tokio::test]
async fn the_look_of_the_files_changes_and_uploads_go_on() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let token = Some(admin.as_str());
        for own in OWN_FIELDS {
            let path = format!("/fields/files/{own}");
            let (_, read) = send(&app, "GET", &path, token, "").await;
            let same = read["data"].to_string();
            let (status, v) = send(&app, "PATCH", &path, token, &same).await;
            assert_eq!((status, &v["data"]), (200, &read["data"]), "{own}: {v}");
            let look = r#"{"meta": {"label": "Fact", "help_text": "Told", "width": "full"}}"#;
            let (status, v) = send(&app, "PATCH", &path, token, look).await;
            assert_eq!(
                (status, &v["data"]["meta"]["label"]),
                (200, &json!("Fact")),
                "{own}: {v}"
            );
        }
        let first = uploaded(&env, "first.txt").await;
        let second = uploaded(&env, "second.txt").await;
        assert_eq!(first["type"], second["type"]);
        assert_ne!(first["id"], second["id"]);
    })
    .await;
}
