//! The versions and the export of files (issue #1436): `/files/{id}/revisions` lists, reads and restores what a file said before, with the
//! rules of an item's versions, and `/files/export` is the one address of the export.
//!
//! The closest test is `the_route_of_the_files_reads_and_writes_a_field_the_project_added` (`files_collection.rs`). It cannot be extended:
//! it is about one read and one write as the administrator, and this one needs several versions of a file and callers without the right.

mod common;

use axum::Router;
use common::{as_admin, send};
use headla_core::{ApiError, Caller};
use headla_services::files::Upload;
use headla_testkit::http::{answer_bytes, request};
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use tower::ServiceExt;

/// A text file called "Notes", uploaded by the administrator; its id.
async fn notes(env: &Env) -> i64 {
    let person = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    let up = Upload {
        filename: "notes.txt".into(),
        title: Some("Notes".into()),
        bytes: b"plain words".to_vec(),
        ..Upload::default()
    };
    let services = env.offline_services();
    let file = services.files.upload(up, &person).await.unwrap();
    file["id"].as_i64().unwrap()
}

/// The answer to a request the server has to carry out.
async fn done(app: &Router, method: &str, path: &str, token: &str, body: &str) -> Value {
    let (status, v) = send(app, method, path, Some(token), body).await;
    assert_eq!(status, 200, "{method} {path}: {v}");
    v["data"].clone()
}

#[tokio::test]
async fn a_changed_title_is_a_version_of_the_file_and_is_put_back() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        let (app, admin) = as_admin(&env).await;
        let file = format!("/files/{id}");
        let versions = format!("{file}/revisions");
        done(&app, "PATCH", &file, &admin, r#"{"title": "Renamed"}"#).await;
        let all = done(&app, "GET", &versions, &admin, "").await;
        assert_eq!(all.as_array().map(Vec::len), Some(2), "{all}");
        let change = (&all[0]["before"]["title"], &all[0]["after"]["title"]);
        assert_eq!(change, (&json!("Notes"), &json!("Renamed")));
        // The list is paged as that of an item, and one version is read by its number.
        let second = done(
            &app,
            "GET",
            &format!("{versions}?limit=1&page=2"),
            &admin,
            "",
        )
        .await;
        assert_eq!(second, json!([all[1]]));
        let first = done(&app, "GET", &format!("{versions}/1"), &admin, "").await;
        assert_eq!(first, all[1]);
        let restore = format!("{versions}/1/restore");
        let restored = done(&app, "POST", &restore, &admin, "").await;
        assert_eq!(
            (&restored["id"], &restored["title"]),
            (&json!(id), &json!("Notes"))
        );
        let all = done(&app, "GET", &versions, &admin, "").await;
        assert_eq!(
            (&all[0]["version"], &all[0]["after"]["title"]),
            (&json!(3), &json!("Notes"))
        );
        for (method, path) in [
            ("GET", format!("{versions}/99")),
            ("GET", format!("{versions}/first")),
            ("POST", format!("{versions}/99/restore")),
            ("POST", format!("{versions}/first/restore")),
            ("GET", "/files/987654321/revisions".to_string()),
        ] {
            let (status, v) = send(&app, method, &path, Some(&admin), "").await;
            assert_eq!(status, 404, "{method} {path}: {v}");
        }
    })
    .await;
}

/// The visitor holds no grant on the files; the author of the demo reads this file and may change only their own, and is told so in the
/// words of a refused change of the file (issue #1465).
#[tokio::test]
async fn a_caller_who_may_not_change_the_file_sees_and_restores_no_version() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        let (app, admin) = as_admin(&env).await;
        let file = format!("/files/{id}");
        done(&app, "PATCH", &file, &admin, r#"{"title": "Renamed"}"#).await;
        let author = common::sign_in(&app, "author@example.com", AUTHOR_PW).await;
        done(&app, "GET", &file, &author, "").await;
        let not_theirs =
            "Not allowed by the row policies: your role may change only files that are yours.";
        let (status, v) = send(&app, "PATCH", &file, Some(&author), r#"{"title": "Taken"}"#).await;
        assert_eq!((status, &v["detail"]), (403, &json!(not_theirs)));
        let ordinary = ApiError::forbidden().to_string();
        for (token, refusal) in [
            (None, ordinary.as_str()),
            (Some(author.as_str()), not_theirs),
        ] {
            for (method, rest) in [
                ("GET", "revisions"),
                ("GET", "revisions/1"),
                ("POST", "revisions/1/restore"),
            ] {
                let (status, v) = send(&app, method, &format!("{file}/{rest}"), token, "").await;
                assert_eq!(
                    (status, &v["detail"]),
                    (403, &json!(refusal)),
                    "{method} {rest}: {v}"
                );
            }
        }
        let after = done(&app, "GET", &file, &admin, "").await;
        assert_eq!(after["title"], "Renamed");
    })
    .await;
}

#[tokio::test]
async fn the_files_are_exported_at_their_own_route() {
    with_env(true, |env| async move {
        notes(&env).await;
        let (app, admin) = as_admin(&env).await;
        let get = |path: &'static str, token: Option<&str>| {
            app.clone().oneshot(request("GET", path, token, ""))
        };
        let path = "/files/export?fields=filename,title&filter[title][_eq]=Notes&format=csv";
        let answer = get(path, Some(&admin)).await.unwrap();
        let saved_as = answer.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            saved_as.starts_with("attachment") && saved_as.contains("files.csv"),
            "{saved_as}"
        );
        let (status, kind, bytes) = answer_bytes(answer).await;
        assert_eq!((status, kind.as_str()), (200, "text/csv; charset=utf-8"));
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            "filename,title\r\nnotes.txt,Notes\r\n"
        );
        let (status, _, _) = answer_bytes(
            get("/files/export?format=sheet", Some(&admin))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(status, 400, "the format is read");
        let (status, _, _) = answer_bytes(get("/files/export", None).await.unwrap()).await;
        assert_eq!(status, 403, "a visitor holds no grant on the files");
    })
    .await;
}

/// What Headla knows from the bytes stays as it is when a version is put back, also when an old version says something else (a project could
/// change these fields as an item's before issue #1378).
#[tokio::test]
async fn a_restore_leaves_the_facts_of_the_file_alone() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        let services = env.offline_services();
        let system = Caller::system(None);
        let other = json!({"title": "Renamed", "type": "text/x-later", "size": 5});
        services
            .items
            .update("files", id.into(), &other, &system)
            .await
            .unwrap();
        let (app, admin) = as_admin(&env).await;
        let restore = format!("/files/{id}/revisions/1/restore");
        let restored = done(&app, "POST", &restore, &admin, "").await;
        let now = (&restored["title"], &restored["type"], &restored["size"]);
        assert_eq!(now, (&json!("Notes"), &json!("text/x-later"), &json!(5)));
    })
    .await;
}
