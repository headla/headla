//! What a file upload refuses (issue #3): an empty file, a type that is not accepted, a size over the limit, a form that is not one, and a field that
//! cannot be changed, each with a reason; text dressed as a picture, which is kept and sent as text; and a change of another person's file,
//! refused with a reason that fits the caller (issue #578), and never with the names of the policies for a visitor (issue #754).

mod common;

use common::api::ok;
use common::uploads::{get_asset, on_every_store, picture, s3_store, upload, upload_parts};
use common::{access_token, send, Services};
use headla::libs::core::{files::Limits, Caller};
use headla_testkit::s3_server::FakeS3;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// An upload that is refused: its status and its `code`.
async fn refused(s: &Services, admin: &str, name: &str, bytes: &[u8]) -> (u16, Value) {
    let a = upload(s, admin, name, bytes).await;
    (a.status, a.json()["code"].clone())
}

/// What the form of an upload has to be.
async fn bad_forms(s: &Services, admin: &str) {
    assert_eq!(
        refused(s, admin, "a.png", b"").await,
        (400, json!("VALIDATION_FAILED"))
    );
    let unknown = refused(s, admin, "a.png", &[0, 1, 2, 3, 0xFF, 0xFE]).await;
    assert_eq!(unknown, (415, json!("UNSUPPORTED_CONTENT_TYPE")));
    let only_a_title = upload_parts(s, Some(admin), &[("title", None, b"only a title")]).await;
    assert_eq!(only_a_title.status, 400);
    let stray = upload_parts(s, Some(admin), &[("folder", None, b"x")]).await;
    assert_eq!(stray.status, 400);
    let json_body = send(s, "POST", "/files", Some(admin), json!({"a": 1})).await;
    assert_eq!(json_body.status, 415);
}

/// A script named like a picture is kept as text and is never shown in the page. Returns its key.
async fn text_dressed_as_a_picture(s: &Services, admin: &str) -> i64 {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    let kept = upload(s, admin, "logo.svg", svg).await;
    assert_eq!(kept.status, 200, "{:?}", kept.json());
    assert_eq!(kept.json()["data"]["type"], "text/plain");
    assert_eq!(kept.json()["data"]["filename"], "logo.svg.txt");
    let id = kept.json()["data"]["id"].as_i64().unwrap();
    let sent = get_asset(s, Some(admin), &format!("/assets/{id}"), &[]).await;
    assert_eq!(sent.header("content-type"), "text/plain");
    assert!(sent
        .header("content-disposition")
        .starts_with("attachment;"));
    id
}

/// A picture that is not a PNG is sent as it is when a resize is asked for, and says so. Returns its key.
async fn picture_that_cannot_be_resized(s: &Services, admin: &str) -> i64 {
    let gif = [b"GIF89a".as_slice(), &[1, 0, 1, 0, 0, 0, 0, 0x3B]].concat();
    let id = upload(s, admin, "dot.gif", &gif).await.json()["data"]["id"]
        .as_i64()
        .unwrap();
    let same = get_asset(s, Some(admin), &format!("/assets/{id}?width=10"), &[]).await;
    assert_eq!(
        (same.status, same.header("x-headla-transform")),
        (200, "unsupported".to_string())
    );
    assert_eq!(same.bytes, gif);
    id
}

/// What is known from the bytes cannot be changed; the title can; the key of the bytes cannot be written through the item API either.
async fn what_cannot_be_changed(s: &Services, admin: &str, (text, other): (i64, i64)) {
    for field in ["type", "size", "storage", "checksum", "uploaded_by"] {
        let a = send(
            s,
            "PATCH",
            &format!("/files/{text}"),
            Some(admin),
            json!({field: "x"}),
        )
        .await;
        assert_eq!(a.status, 400, "{field}: {:?}", a.body);
    }
    let body = json!({"title": "  A script  ", "filename": "../x.txt"});
    let named = ok(s, "PATCH", &format!("/files/{text}"), admin, body).await;
    assert_eq!(
        (named["title"].as_str(), named["filename"].as_str()),
        (Some("A script"), Some("x.txt"))
    );
    // The ending fits the bytes (issue #1494), also in a download of a name kept before that rule.
    let body = json!({"filename": "x.exe"});
    let named = ok(s, "PATCH", &format!("/files/{text}"), admin, body).await;
    assert_eq!(named["filename"], "x.exe.txt");
    // The key of another file, written through the items as a link of an item writes it.
    let uri = format!("/files?fields=storage&filter[id][_eq]={other}");
    let key = ok(s, "GET", &uri, admin, Value::Null).await;
    let write = json!({"storage": key[0]["storage"], "filename": "a.bat"});
    assert!(write["storage"].is_string(), "{key}");
    let sys = Caller::system(None);
    s.items
        .update("files", text.into(), &write, &sys)
        .await
        .unwrap();
    let still = get_asset(s, Some(admin), &format!("/assets/{text}"), &[]).await;
    assert_eq!(
        still.header("content-type"),
        "text/plain",
        "the key was not changed"
    );
    assert!(still.header("content-disposition").contains("a.bat.txt"));
}

/// What a caller who may not change a file is told (issue #578): a 403 that fits the caller, and the file stays as it was.
async fn refused_change(s: &Services, (token, theirs): (Option<&str>, i64), admin: &str) -> Value {
    let path = format!("/files/{theirs}");
    let before = ok(s, "GET", &path, admin, Value::Null).await;
    let a = send(s, "PATCH", &path, token, json!({"title": "Taken"})).await;
    assert_eq!(
        (a.status, a.body["code"].clone()),
        (403, json!("PERMISSION_DENIED")),
        "{}",
        a.body
    );
    assert_eq!(
        ok(s, "GET", &path, admin, Value::Null).await,
        before,
        "the file is unchanged"
    );
    a.body["detail"].clone()
}

/// The demo author changes only the files the author uploaded (issue #578). An API token of the author role belongs to no person, so it
/// changes no file and is told why; a visitor gets the ordinary refusal of a caller who is not signed in.
async fn only_own_files_change(s: &Services, admin: &str, theirs: i64) {
    let author = access_token(s, "author@example.com", AUTHOR_PW).await;
    let mine = upload(s, &author, "mine.png", &picture()).await.json()["data"]["id"].clone();
    let renamed = ok(
        s,
        "PATCH",
        &format!("/files/{mine}"),
        &author,
        json!({"title": "Mine"}),
    )
    .await;
    assert_eq!(renamed["title"], "Mine");
    let by_author = refused_change(s, (Some(&author), theirs), admin).await;
    assert_eq!(
        by_author,
        "Not allowed by the row policies: your role may change only files that are yours."
    );
    let key = json!({"name": "Files", "role": "author"});
    let secret = ok(s, "POST", "/tokens", admin, key).await["secret"].clone();
    let by_token = refused_change(s, (secret.as_str(), theirs), admin).await;
    let for_tokens = "Not allowed by the row policies: this token's role may change only files of the signed-in person, and an API \
        token is no person. Sign in to change your own files.";
    assert_eq!(by_token, for_tokens);
    assert_eq!(
        refused_change(s, (None, theirs), admin).await,
        "Your role can't do this."
    );
    let admins_token = secret.as_str().unwrap_or_default();
    uploads_by_a_token_record_its_person(s, admin, (&author, admins_token)).await;
}

/// Issue #742: an upload made with an API token records the person who made the token. The author's own token uploads a file the
/// author then renames through a session; the token itself still changes no file. The administrator's author token records the
/// administrator, so that file stays out of the author's reach.
async fn uploads_by_a_token_record_its_person(
    s: &Services,
    admin: &str,
    (author, admins_token): (&str, &str),
) {
    let author_id = ok(s, "GET", "/users/me?fields=id", author, Value::Null).await["id"].clone();
    let admin_id = ok(s, "GET", "/users/me?fields=id", admin, Value::Null).await["id"].clone();
    let may_make_tokens = json!({"role": "author", "collection": "headla:tokens", "privilege": "insert", "effect": "allow"});
    ok(s, "POST", "/permissions", admin, may_make_tokens).await;
    let key = json!({"name": "Uploads", "role": "author"});
    let own_token = ok(s, "POST", "/tokens", author, key).await["secret"].clone();
    let up = upload(
        s,
        own_token.as_str().unwrap_or_default(),
        "by-token.png",
        &picture(),
    )
    .await;
    assert_eq!(up.status, 200, "{:?}", up.json());
    assert_eq!(up.json()["data"]["uploaded_by"], author_id);
    let path = format!("/files/{}", up.json()["data"]["id"]);
    let renamed = ok(s, "PATCH", &path, author, json!({"title": "From a script"})).await;
    assert_eq!(renamed["title"], "From a script");
    let id = up.json()["data"]["id"].as_i64().unwrap_or_default();
    refused_change(s, (own_token.as_str(), id), admin).await;
    let by_admins = upload(s, admins_token, "admins.png", &picture())
        .await
        .json()["data"]
        .clone();
    assert_eq!(by_admins["uploaded_by"], admin_id);
    let theirs = by_admins["id"].as_i64().unwrap_or_default();
    refused_change(s, (Some(author), theirs), admin).await;
}

/// Issue #754: the public role may read files and change those titled "Public", and then only its own (a visitor is no person). A visitor
/// changes the public file, so the grant is in force; the other file reaches the row-policy refusal, whose detail names no policy.
async fn a_visitor_reads_no_policy_name(s: &Services, admin: &str, theirs: i64) {
    for privilege in ["select", "update"] {
        let grant = json!({"role": "anon", "collection": "files", "privilege": privilege, "effect": "allow"});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let named = json!({"role": "anon", "collection": "files", "privilege": "update", "name": "public files only",
        "using": {"title": {"_eq": "Public"}}});
    ok(s, "POST", "/policies", admin, named).await;
    let public = upload(s, admin, "Public.png", &picture()).await.json()["data"]["id"].clone();
    let kept = json!({"title": "Public"});
    let changed = send(s, "PATCH", &format!("/files/{public}"), None, kept).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    let plain = json!("Your role can't do this.");
    assert_eq!(refused_change(s, (None, theirs), admin).await, plain);
    let own = json!({"role": "anon", "collection": "files", "privilege": "update", "name": "visitors' own files",
        "using": {"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}});
    ok(s, "POST", "/policies", admin, own).await;
    assert_eq!(refused_change(s, (None, theirs), admin).await, plain);
}

#[tokio::test]
async fn what_is_refused_is_refused_with_a_reason_and_text_dressed_as_a_picture_is_text() {
    on_every_store(|env, store| async move {
        let s: Services = Arc::new(env.offline_services().with_files(store, Limits::default()));
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        bad_forms(&s, &admin).await;
        let text = text_dressed_as_a_picture(&s, &admin).await;
        let gif = picture_that_cannot_be_resized(&s, &admin).await;
        what_cannot_be_changed(&s, &admin, (text, gif)).await;
        only_own_files_change(&s, &admin, gif).await;
        a_visitor_reads_no_policy_name(&s, &admin, gif).await;
    })
    .await;
}

#[tokio::test]
async fn a_file_over_the_size_limit_or_of_a_type_that_is_not_allowed_is_refused_as_it_comes_in() {
    on_every_store(|env, store| async move {
        let limits = Limits::from_text(Some("600"), Some("image/png")).unwrap();
        let s: Services = Arc::new(env.offline_services().with_files(store, limits));
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // The demo's own cover pictures are in the library already (issue #1379): only what this test adds is counted.
        let count = || async {
            let all = ok(&s, "GET", "/files?fields=id&limit=100", &admin, Value::Null).await;
            all.as_array().map_or(0, Vec::len)
        };
        let demo = count().await;
        let small = upload(&s, &admin, "ok.png", &picture()).await;
        assert_eq!(small.status, 200, "{:?}", small.json());
        // Far more bytes than the limit: refused with the limit in the reason, and nothing is kept.
        let big = upload(&s, &admin, "big.png", &vec![7u8; 200_000]).await;
        assert_eq!(
            (big.status, big.json()["code"].clone()),
            (400, json!("VALIDATION_FAILED"))
        );
        let first = big.json()["errors"][0].clone();
        assert!(
            first["message"]
                .as_str()
                .is_some_and(|m| m.contains("600 bytes")),
            "{first}"
        );
        assert_eq!(first["field"], "file");
        // A type that is real but not on the list.
        let pdf = refused(&s, &admin, "a.pdf", b"%PDF-1.7 small").await;
        assert_eq!(pdf, (415, json!("UNSUPPORTED_CONTENT_TYPE")));
        assert_eq!(count().await, demo + 1, "only the small picture is kept");
    })
    .await;
}

/// Issue #290: a store that refuses the server's signature (a wrong secret, answered 403) makes an upload a plain 500 that says nothing of
/// the store, and no file is left without its bytes. The closest test, `what_is_refused_is_refused_with_a_reason_and_text_dressed_as_a_picture_is_text`,
/// runs on a store that works, so this one sets up its own.
#[tokio::test]
async fn a_store_that_refuses_the_signature_is_a_plain_server_error() {
    with_env(true, |env| async move {
        let fake = FakeS3::start().await.unwrap();
        let store = s3_store(&fake, "not-the-secret");
        let s: Services = Arc::new(env.offline_services().with_files(store, Limits::default()));
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let up = upload(&s, &admin, "a.png", &picture()).await;
        let all = String::from_utf8_lossy(&up.bytes).to_string();
        // The answer holds a random reference (a UUID) that can contain "403" by chance (issue #1160): search the text without it.
        let reference = up.json()["reference"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert_eq!(reference.len(), 36, "the answer carries a reference: {all}");
        let said = all.replace(&reference, "");
        let quiet = ["Signature", "not-the-secret", "403", "file store"].map(|d| said.contains(d));
        assert_eq!((up.status, quiet), (500, [false; 4]), "{said}");
        assert!(fake.refused() >= 1 && fake.keys().is_empty());
        let named = "/files?filter[filename][_eq]=a.png";
        let files = ok(&s, "GET", named, &admin, Value::Null).await;
        assert_eq!(files, json!([]), "no file without its bytes");
    })
    .await;
}
