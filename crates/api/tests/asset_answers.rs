//! `GET /assets/{id}` of a resized picture (issue #1579). A file of its own: the closest test of this crate,
//! `the_files_are_exported_at_their_own_route` (file_versions.rs), has a text file and a store it cannot look into.

mod common;

use axum::Router;
use headla_api::{AppState, Edge};
use headla_core::files::Limits;
use headla_services::files::owner::MARKER;
use headla_services::files::storage::{Memory, Storage};
use headla_services::files::Upload;
use headla_testkit::http::{answer_bytes, header_pairs, request};
use headla_testkit::{with_env, ADMIN_PW};
use std::sync::Arc;
use tower::ServiceExt;

/// The status, the tag, what became of the transform and the bytes of a request that has the bytes tagged `has`.
async fn asked(app: &Router, path: &str, token: &str, has: &str) -> (u16, [String; 2], Vec<u8>) {
    let mut req = request("GET", path, Some(token), "");
    let has = has.parse().unwrap();
    req.headers_mut().insert("if-none-match", has);
    let resp = app.clone().oneshot(req).await.unwrap();
    let headers = header_pairs(resp.headers());
    let said = ["etag", "x-headla-transform"].map(|name| {
        let found = headers.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.clone()).unwrap_or_default()
    });
    let (status, _, bytes) = answer_bytes(resp).await;
    (status, said, bytes)
}

#[tokio::test]
async fn no_copy_is_made_for_a_request_that_has_its_bytes() {
    with_env(true, |env| async move {
        let store = Arc::new(Memory::default());
        let services = env.offline_services();
        let services = Arc::new(services.with_files(store.clone(), Limits::default()));
        let up = Upload {
            filename: "stripes.png".into(),
            bytes: headla_testkit::pictures::striped(),
            ..Upload::default()
        };
        let person = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let file = services.files.upload(up, &person).await.unwrap();
        let path = format!("/assets/{}?width=4", file["id"]);
        let edge = Edge::standard(&services);
        let app = headla_api::router(AppState { services, edge }, Router::new());
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        // The marker of the project (issue #1863) is no file.
        let kept = || async {
            let keys = store.keys().await.unwrap();
            keys.iter().filter(|k| k.key != MARKER).count()
        };

        let (status, said, bytes) = asked(&app, &path, &admin, "\"another\"").await;
        assert_eq!((status, said[1].as_str()), (200, "applied"));
        assert!(bytes.starts_with(b"\x89PNG"));
        let copies = store.keys().await.unwrap();
        for copy in copies.iter().filter(|k| k.key.contains('.')) {
            store.forget(&copy.key).await.unwrap();
        }
        assert_eq!(kept().await, 1, "the picture alone");
        let again = asked(&app, &path, &admin, &said[0]).await;
        assert_eq!(again, (304, said.clone(), vec![]));
        assert_eq!(kept().await, 1, "no copy was made");
        // `*` names no bytes, so it does not show that this copy was ever sent: one that cannot be made is refused as without it.
        let outside = format!("/assets/{}?crop=0,0,999,999", file["id"]);
        assert_eq!(asked(&app, &outside, &admin, "*").await.0, 400);
        assert_eq!(asked(&app, &path, &admin, "*").await, (304, said, vec![]));
        assert_eq!(kept().await, 2, "and the copy");
    })
    .await;
}
