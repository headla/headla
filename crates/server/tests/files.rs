//! Files through the API (issue #3): a picture is uploaded, used by an item through a relation, read back resized, and the grants and row policies of
//! the collection `files` decide who may do what.

mod common;
#[path = "common/tampering.rs"]
mod tampering;

use common::api::{ok, person_in_new_role};
use common::uploads::yellow_picture;
use common::uploads::{
    decode, get_asset, green_picture, held, on_every_store, picture, upload, upload_parts,
};
use common::{access_token, send, Services};
use headla::libs::core::{files::Limits, Caller};
use headla_services::files::storage::Storage;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tampering::{file_targets_hold, file_targets_refuse, Ids};

/// A picture is uploaded: the metadata says what the bytes are. Returns its key and the bytes that were sent.
async fn uploaded(s: &Services, admin: &str) -> (i64, Vec<u8>) {
    let sent = picture();
    let up = upload(s, admin, "Holiday photo.png", &sent).await;
    assert_eq!(up.status, 200, "{:?}", up.json());
    let file = up.json()["data"].clone();
    let kind = (
        file["type"].as_str(),
        file["width"].as_i64(),
        file["height"].as_i64(),
    );
    assert_eq!(kind, (Some("image/png"), Some(8), Some(4)));
    let names = (
        file["filename"].as_str(),
        file["title"].as_str(),
        file["size"].as_u64(),
    );
    let wanted = (
        Some("Holiday photo.png"),
        Some("Holiday photo"),
        Some(sent.len() as u64),
    );
    assert_eq!(names, wanted);
    assert!(
        file["uploaded_by"].is_string() && file["checksum"].as_str().is_some_and(|c| c.len() == 64)
    );
    (file["id"].as_i64().unwrap(), sent)
}

/// The file is in an item through a relation, and the item reads its file's fields.
async fn used_by_an_item(s: &Services, admin: &str, id: i64) {
    let relation =
        json!({"kind": "m2o", "collection": "articles", "related": "files", "field": "banner"});
    ok(s, "POST", "/relations", admin, relation).await;
    let body = json!({"title": "With a cover", "status": "draft", "banner": id});
    let article = ok(s, "POST", "/items/articles", admin, body).await;
    let uri = format!(
        "/items/articles/{}?fields=title,banner.filename,banner.width",
        article["id"]
    );
    let read = ok(s, "GET", &uri, admin, Value::Null).await;
    let wanted =
        json!({"title": "With a cover", "banner": {"filename": "Holiday photo.png", "width": 8}});
    assert_eq!(read, wanted);
    // A filter through the link (issue #1378: only the address `/items/files` is closed), and the link taken away and set again.
    let through = "/items/articles?fields=id&filter[banner][filename][_eq]=Holiday%20photo.png";
    let mine = json!([{"id": article["id"]}]);
    for (banner, wanted) in [(json!(null), json!([])), (json!(id), mine)] {
        let path = format!("/items/articles/{}", article["id"]);
        ok(s, "PATCH", &path, admin, json!({"banner": banner})).await;
        assert_eq!(ok(s, "GET", through, admin, Value::Null).await, wanted);
    }
}

/// The original comes back as it went in, shown in the page, with the headers that keep it from running.
async fn original_comes_back_safely(s: &Services, admin: &str, id: i64, sent: &[u8]) {
    let original = get_asset(s, Some(admin), &format!("/assets/{id}"), &[]).await;
    assert_eq!((original.status, original.bytes.as_slice()), (200, sent));
    assert_eq!(original.header("content-type"), "image/png");
    assert!(original
        .header("content-disposition")
        .starts_with("inline;"));
    assert_eq!(original.header("x-content-type-options"), "nosniff");
    assert!(original
        .header("content-security-policy")
        .contains("sandbox"));
    let saved = get_asset(s, Some(admin), &format!("/assets/{id}?download"), &[]).await;
    assert!(saved
        .header("content-disposition")
        .starts_with("attachment;"));
}

/// A resized copy: half the width, the proportions kept; the same request is answered from the copy kept, with the same ETag.
async fn resized_copies(s: &Services, admin: &str, id: i64) {
    let at = |query: &str| format!("/assets/{id}{query}");
    let small = get_asset(s, Some(admin), &at("?width=4&format=png"), &[]).await;
    let picture = decode(&small.bytes).unwrap();
    assert_eq!((small.status, picture.width, picture.height), (200, 4, 2));
    assert_eq!(small.header("x-headla-transform"), "applied");
    let again = get_asset(s, Some(admin), &at("?width=4"), &[]).await;
    assert_eq!(
        (&again.bytes, again.header("etag")),
        (&small.bytes, small.header("etag"))
    );
    let original = get_asset(s, Some(admin), &at(""), &[]).await;
    assert_ne!(small.header("etag"), original.header("etag"));
    let etag = small.header("etag");
    let sent = [("if-none-match", etag.as_str())];
    let unchanged = get_asset(s, Some(admin), &at("?width=4"), &sent).await;
    assert_eq!((unchanged.status, unchanged.bytes.len()), (304, 0));
    let square = get_asset(s, Some(admin), &at("?width=4&height=4&fit=cover"), &[]).await;
    let square = decode(&square.bytes).unwrap();
    assert_eq!((square.width, square.height), (4, 4));
}

/// What a transform that cannot be done answers.
async fn bad_transforms(s: &Services, admin: &str, id: i64) {
    let bad = get_asset(s, Some(admin), &format!("/assets/{id}?width=99999"), &[]).await;
    assert_eq!(
        (bad.status, bad.json()["code"].clone()),
        (400, json!("INVALID_QUERY_PARAMETER"))
    );
    let outside = get_asset(s, Some(admin), &format!("/assets/{id}?crop=6,0,4,4"), &[]).await;
    assert_eq!(outside.status, 400);
}

/// The list, one file and the library's search (by name or title; a word that is in neither finds none).
async fn listed_and_searched(s: &Services, admin: &str, id: i64) {
    let only = json!([{"filename": "Holiday photo.png"}]);
    // The library holds the demo's six cover pictures too (issue #1379): the list has the upload among them.
    let listed = read(s, admin, "/files?fields=filename&limit=100").await;
    let listed = listed.as_array().unwrap();
    assert!(listed.len() == 7 && listed.contains(&only[0]), "{listed:?}");
    for (word, found) in [("holiday", only), ("zebra", json!([]))] {
        let path = format!("/files?search={word}&fields=filename");
        assert_eq!(read(s, admin, &path).await, found);
    }
    assert_eq!(read(s, admin, &format!("/files/{id}")).await["id"], id);
}

async fn read(s: &Services, admin: &str, path: &str) -> Value {
    ok(s, "GET", path, admin, Value::Null).await
}

#[tokio::test]
async fn a_picture_is_uploaded_used_by_an_item_and_read_back_resized() {
    on_every_store(|env, store| async move {
        let s: Services = Arc::new(env.offline_services().with_files(store, Limits::default()));
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (id, sent) = uploaded(&s, &admin).await;
        used_by_an_item(&s, &admin, id).await;
        original_comes_back_safely(&s, &admin, id, &sent).await;
        resized_copies(&s, &admin, id).await;
        bad_transforms(&s, &admin, id).await;
        listed_and_searched(&s, &admin, id).await;
    })
    .await;
}

async fn id_of(s: &Services, token: &str, name: &str, bytes: &[u8]) -> i64 {
    upload(s, token, name, bytes).await.json()["data"]["id"]
        .as_i64()
        .unwrap()
}

async fn status(s: &Services, token: Option<&str>, method: &str, path: &str) -> u16 {
    match method {
        "GET" if path.starts_with("/assets") => get_asset(s, token, path, &[]).await.status,
        _ => send(s, method, path, token, Value::Null).await.status,
    }
}

/// A visitor does nothing; the author uploads and reads but may not remove (the grants).
async fn by_grants(s: &Services, admin: &str, author: &str) -> (i64, i64) {
    let visitor = upload_parts(s, None, &[("file", Some("a.png"), &picture())]).await;
    assert_eq!(visitor.status, 403, "a visitor has no grant on files");
    let admins = id_of(s, admin, "admin.png", &picture()).await;
    assert_eq!(
        status(s, None, "GET", &format!("/assets/{admins}")).await,
        403
    );
    let mine = id_of(s, author, "mine.png", &green_picture()).await;
    let asset = format!("/assets/{mine}");
    assert_eq!(status(s, Some(author), "GET", &asset).await, 200);
    let file = format!("/files/{mine}");
    assert_eq!(status(s, Some(author), "DELETE", &file).await, 403);
    (admins, mine)
}

/// A row policy: the author reads only the files the author uploaded; the other file is as if it was not there. ID tampering
/// (issue #579): on `/files/{id}` and `/assets/{id}` the author first reaches their own file (200), then the administrator's file answers exactly like an ID that never existed.
async fn by_row_policy(s: &Services, (admin, author): (&str, &str), (admins, mine): (i64, i64)) {
    let policy = json!({"role": "author", "collection": "files", "privilege": "select", "name": "own files",
        "using": {"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}});
    ok(s, "POST", "/policies", admin, policy).await;
    file_targets_hold(s, Some(author), Ids::of(mine, admins), &green_picture()).await;
    let resized = format!("/assets/{mine}?width=4");
    assert_eq!(status(s, Some(author), "GET", &resized).await, 200);
    let seen = ok(s, "GET", "/files?fields=id", author, Value::Null).await;
    assert_eq!(seen, json!([{"id": mine}]));
}

/// Issue #746: an anonymous caller and a person whose role has no grant on files reach only what the public role reads, a
/// file titled "Public" under a row policy; the administrator's file answers like an ID that never existed. Issue #769:
/// before the grant both are refused every file alike, and a person in a role made after the grant reads the same.
async fn by_public_grant(s: &Services, admin: &str, admins: i64) {
    let public = id_of(s, admin, "Public.png", &yellow_picture()).await;
    let ids = Ids::of(public, admins);
    let before = person_in_new_role(s, admin, "No files").await;
    for token in [None, Some(before.as_str())] {
        file_targets_refuse(s, token, ids).await;
    }
    let grant =
        json!({"role": "anon", "collection": "files", "privilege": "select", "effect": "allow"});
    ok(s, "POST", "/permissions", admin, grant).await;
    let policy = json!({"role": "anon", "collection": "files", "privilege": "select", "name": "public files",
        "using": {"title": {"_eq": "Public"}}});
    ok(s, "POST", "/policies", admin, policy).await;
    let after = person_in_new_role(s, admin, "Still no files").await;
    for token in [None, Some(before.as_str()), Some(after.as_str())] {
        file_targets_hold(s, token, ids, &yellow_picture()).await;
    }
}

/// Issue #288: a file removed as an item (by a cascade, say) leaves its bytes until the sweep, which forgets them and their copies once they are older
/// than the grace period; the bytes of a file that is still there are never swept.
async fn swept(s: &Services, store: &dyn Storage, (admin, admins): (&str, i64)) {
    let other = id_of(s, admin, "other.png", &picture()).await;
    status(s, Some(admin), "GET", &format!("/assets/{other}?width=2")).await;
    store
        .put("notes.txt", b"not a file's".to_vec())
        .await
        .unwrap();
    s.files.owner().claim().await.unwrap();
    let before = held(store).await;
    assert_eq!(
        before.len(),
        4,
        "two files, one copy, one key no file could have: {before:?}"
    );
    let sys = Caller::system(None);
    s.items.delete("files", other.into(), &sys).await.unwrap();
    assert_eq!(held(store).await, before, "the item alone leaves the bytes");
    assert_eq!(
        s.files.sweep(Duration::from_secs(3600)).await.unwrap(),
        0,
        "fresh bytes wait"
    );
    assert_eq!(s.files.sweep(Duration::ZERO).await.unwrap(), 1);
    let after = held(store).await;
    assert_eq!(
        after.len(),
        2,
        "the removed file and its copy are gone: {after:?}"
    );
    assert!(
        after.contains(&"notes.txt".to_string()),
        "only a key the database made is a file's"
    );
    let left = get_asset(s, Some(admin), &format!("/assets/{admins}"), &[]).await;
    assert_eq!((left.status, left.bytes), (200, picture()));
    assert_eq!(s.files.sweep(Duration::ZERO).await.unwrap(), 0);
}

/// The editor removes (the grants); the file and its copies are gone, and the answer is the one for a file that never was.
async fn removal(s: &Services, (admin, editor): (&str, &str), mine: i64) {
    status(s, Some(editor), "GET", &format!("/assets/{mine}?width=2")).await;
    let file = format!("/files/{mine}");
    assert_eq!(status(s, Some(editor), "DELETE", &file).await, 204);
    assert_eq!(
        status(s, Some(admin), "GET", &format!("/assets/{mine}")).await,
        404
    );
    assert_eq!(status(s, Some(editor), "DELETE", &file).await, 404);
    assert_eq!(
        status(s, Some(admin), "GET", "/assets/not-a-number").await,
        404
    );
}

#[tokio::test]
async fn grants_and_row_policies_of_the_collection_decide_who_may_upload_read_and_delete() {
    on_every_store(|env, store| async move {
        let files = env
            .offline_services()
            .with_files(store.clone(), Limits::default());
        let s: Services = Arc::new(files);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        let ids = by_grants(&s, &admin, &author).await;
        by_row_policy(&s, (&admin, &author), ids).await;
        removal(&s, (&admin, &editor), ids.1).await;
        swept(&s, store.as_ref(), (&admin, ids.0)).await;
        by_public_grant(&s, &admin, ids.0).await;
    })
    .await;
}
