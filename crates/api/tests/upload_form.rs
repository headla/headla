//! The form of `POST /files`, field by field (issue #1489): what it may hold, how long each field may be, and what the file is given.
//!
//! New file: the closest tests are `bad_forms` in `crates/server/tests/files_refused.rs`, which the merge gate does not run for a change in this
//! crate, and `reference_examples.rs`, which sends the forms of the documentation only and has no limit of its own.

mod common;

use axum::http::header::{HeaderValue, CONTENT_TYPE};
use axum::Router;
use headla_api::{AppState, Edge};
use headla_core::files::Limits;
use headla_services::files::storage::Memory;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// A file of ten bytes, the most the project of these tests accepts.
const TEN: (&str, &str) = ("file\"; filename=\"notes.txt", "ten bytes!");

/// The answer to a form of these fields.
async fn sent(app: &Router, token: &str, fields: &[(&str, &str)]) -> (u16, Value) {
    let part = |(name, value): &(&str, &str)| {
        format!("--b\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
    };
    let form = fields.iter().map(part).collect::<String>() + "--b--\r\n";
    let mut req = request("POST", "/files", Some(token), &form);
    let kind = HeaderValue::from_static("multipart/form-data; boundary=b");
    req.headers_mut().insert(CONTENT_TYPE, kind);
    common::call(app, req).await
}

#[tokio::test]
async fn each_field_of_an_upload_is_kept_up_to_its_limit_and_a_wrong_form_is_refused() {
    with_env(true, |env| async move {
        let limits = Limits {
            max_bytes: 10,
            ..Limits::default()
        };
        let services = env.offline_services();
        let services = Arc::new(services.with_files(Arc::new(Memory::default()), limits));
        let edge = Edge::standard(&services);
        let app = headla_api::router(AppState { services, edge }, Router::new());
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;

        let long = "d".repeat(8192);
        let words = [("title", " My notes "), TEN, ("description", long.as_str())];
        let (status, v) = sent(&app, &admin, &words).await;
        assert_eq!(status, 200, "{v}");
        let file = &v["data"];
        assert_eq!(
            [&file["filename"], &file["title"], &file["size"]],
            [&json!("notes.txt"), &json!("My notes"), &json!(10)]
        );
        assert_eq!(file["description"], json!(long));
        let (_, v) = sent(&app, &admin, &[TEN, ("description", "  ")]).await;
        assert_eq!(v["data"]["description"], Value::Null, "{v}");

        let longer = "d".repeat(8193);
        let eleven = (TEN.0, "elevenbytes");
        let text = "The text is longer than the 8192 bytes this field can have.";
        let file = "The file is larger than the 10 bytes this project accepts.";
        let missing = "Send the file in the field \"file\".";
        for (fields, wrong, message) in [
            (
                vec![TEN, ("description", longer.as_str())],
                "description",
                text,
            ),
            (vec![TEN, ("title", longer.as_str())], "title", text),
            (vec![eleven], "file", file),
            (vec![("title", "No file")], "file", missing),
        ] {
            let (status, v) = sent(&app, &admin, &fields).await;
            let said = &v["errors"][0];
            assert_eq!((status, &said["field"]), (400, &json!(wrong)), "{v}");
            assert_eq!(said["message"], json!(message), "{v}");
        }
        for fields in [vec![TEN, TEN], vec![TEN, ("other", "x")]] {
            let (status, v) = sent(&app, &admin, &fields).await;
            assert_eq!((status, &v["code"]), (400, &json!("INVALID_BODY")), "{v}");
        }
    })
    .await;
}
