//! Issue #3: files. A picture is uploaded, used in an item through a relation, read back resized, and the permissions are checked: who may upload, read
//! and delete follows the grants of the collection `files`; a type that is not accepted and a text dressed as a picture are refused or kept as
//! text; the bytes are sent with headers that keep a browser from running them. The collection and the files this step makes are removed again,
//! and a collection a killed run left is removed before the step makes it (issue #729). The files have fixed names, so a killed run's files
//! are removed before the seed too, and what an early return left is removed once more after the checks (issue #865).

use crate::report::Report;
use crate::target::{Request, Response, Target};
use headla::libs::core::files::multipart;
use headla::libs::core::files::png::decode;
use serde_json::{json, Value};

crate::steps::auto_step!("files", 535, |c, r| {
    check(c.target, r).await;
});

/// The collection made for this step.
const COLLECTION: &str = "selftest_gallery";

/// The fixed names of the files the step uploads: the administrator's picture, the author's own picture and a script named like one,
/// which is kept as a text with an ending that says so (issue #1494).
const PICTURE: &str = "selftest-files-picture.png";
const MINE: &str = "selftest-files-mine.png";
const SCRIPT: &str = "selftest-files-script.svg";
const SCRIPT_KEPT: &str = "selftest-files-script.svg.txt";

/// What the step makes, and what a killed run may have left of it.
const NAMES: crate::clean::Names<'static> = crate::clean::Names {
    collections: &[COLLECTION],
    files: &[PICTURE, MINE, SCRIPT, SCRIPT_KEPT],
    ..crate::clean::Names::NONE
};

/// A picture of 8 by 4 pixels, red at the left and blue at the right.
pub(super) use headla_testkit::pictures::striped as picture;

pub(super) async fn upload(t: &Target, token: Option<&str>, name: &str, bytes: &[u8]) -> Response {
    let (kind, body) = multipart(name, bytes);
    t.call(Request::new("POST", "/files").token(token).raw(kind, body))
        .await
}

pub(super) async fn get(t: &Target, token: Option<&str>, path: &str) -> Response {
    t.call(Request::new("GET", path).token(token)).await
}

async fn send(
    t: &Target,
    token: Option<&str>,
    method: &'static str,
    path: &str,
    body: Value,
) -> Response {
    t.call(Request::new(method, path).token(token).body(body))
        .await
}

/// A picture is uploaded and an item uses it: returns the key of the file.
async fn uploaded_and_used(
    t: &Target,
    admin: Option<&str>,
    fails: &mut Vec<String>,
) -> Option<i64> {
    let sent = picture();
    let up = upload(t, admin, PICTURE, &sent).await;
    let file = up.data().clone();
    let id = file["id"].as_i64();
    if up.status != 200 || file["type"] != "image/png" || file["width"] != 8 || file["height"] != 4
    {
        fails.push(format!(
            "the upload of a picture answered {} {}",
            up.status, up.text
        ));
        return id;
    }
    let made = json!({"collection": COLLECTION, "fields": [{"field": "title", "type": "string"}]});
    let relation =
        json!({"kind": "m2o", "collection": COLLECTION, "related": "files", "field": "picture"});
    let (c, r) = (
        send(t, admin, "POST", "/collections", made).await,
        send(t, admin, "POST", "/relations", relation).await,
    );
    let item = send(
        t,
        admin,
        "POST",
        &format!("/items/{COLLECTION}"),
        json!({"title": "Uses a file", "picture": id}),
    )
    .await;
    // A UUID key is a JSON string: its text, not its quoted JSON, is the path (issue #286).
    let key = &item.data()["id"];
    let key = key.as_str().map_or_else(|| key.to_string(), String::from);
    let path = format!("/items/{COLLECTION}/{key}?fields=title,picture.filename,picture.width");
    let read = get(t, admin, &path).await;
    let wanted =
        json!({"title": "Uses a file", "picture": {"filename": PICTURE, "width": 8}});
    if c.status >= 300 || r.status >= 300 || read.data() != &wanted {
        fails.push(format!(
            "an item that uses the file read back {} {} (collection {}, relation {})",
            read.status, read.text, c.status, r.status
        ));
    }
    id
}

/// The original comes back as it went in, and a resized copy has the size that was asked for.
async fn read_back(t: &Target, admin: Option<&str>, id: i64, fails: &mut Vec<String>) {
    let original = get(t, admin, &format!("/assets/{id}")).await;
    if original.status != 200
        || original.bytes != picture()
        || original.header("content-type") != "image/png"
    {
        fails.push(format!(
            "the original did not come back as it went in ({})",
            original.status
        ));
    }
    let safe = original.header("x-content-type-options") == "nosniff"
        && original
            .header("content-security-policy")
            .contains("sandbox");
    if !safe {
        fails.push("the bytes of a file are sent without nosniff and a sandbox".into());
    }
    let small = get(t, admin, &format!("/assets/{id}?width=4&format=png")).await;
    let size = decode(&small.bytes)
        .map(|p| (p.width, p.height))
        .unwrap_or((0, 0));
    if small.status != 200 || size != (4, 2) || small.header("x-headla-transform") != "applied" {
        fails.push(format!(
            "a resize to 4 pixels across gave {} and {size:?}",
            small.status
        ));
    }
    let again = get(t, admin, &format!("/assets/{id}?width=4")).await;
    let cached = Request::new("GET", &format!("/assets/{id}?width=4")).token(admin);
    let unchanged = t
        .call(Request {
            path: cached.path.clone(),
            ..cached
        })
        .await;
    if again.bytes != small.bytes
        || again.header("etag") != small.header("etag")
        || unchanged.status != 200
    {
        fails.push("the same resize did not come back the same".into());
    }
    let bad = get(t, admin, &format!("/assets/{id}?width=99999")).await;
    if bad.status != 400 {
        fails.push(format!("a width of 99999 answered {}", bad.status));
    }
}

/// Who may do what, and what is refused.
async fn permissions(
    t: &Target,
    (admin, author): (Option<&str>, Option<&str>),
    id: i64,
    fails: &mut Vec<String>,
) {
    let path = format!("/assets/{id}");
    let (anon, by_author) = (get(t, None, &path).await, get(t, author, &path).await);
    if anon.status != 403 || by_author.status != 200 {
        fails.push(format!(
            "a visitor read the file with {}, the author with {}",
            anon.status, by_author.status
        ));
    }
    let removal = send(t, author, "DELETE", &format!("/files/{id}"), Value::Null).await;
    if removal.status != 403 {
        fails.push(format!(
            "the author, who has no delete grant, removed a file ({})",
            removal.status
        ));
    }
    let unknown = upload(t, admin, "x.png", &[0, 1, 2, 3, 0xFF, 0xFE]).await;
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    let dressed = upload(t, admin, SCRIPT, svg).await;
    let kept = (&dressed.data()["type"], &dressed.data()["filename"]);
    if unknown.status != 415 || kept != (&json!("text/plain"), &json!(SCRIPT_KEPT)) {
        let status = unknown.status;
        fails.push(format!("unknown bytes answered {status}, a script named like a picture was kept as {kept:?}"));
    }
    if let Some(text_id) = dressed.data()["id"].as_i64() {
        let sent = get(t, admin, &format!("/assets/{text_id}")).await;
        if !sent.header("content-disposition").starts_with("attachment") {
            fails.push("a text dressed as a picture was shown in the page".into());
        }
        removed(t, admin, &format!("/files/{text_id}"), fails).await;
    }
}

/// A clean-up DELETE of this step answers 204, or the step fails (issue #578).
async fn removed(t: &Target, admin: Option<&str>, path: &str, fails: &mut Vec<String>) {
    let answer = send(t, admin, "DELETE", path, Value::Null).await;
    if answer.status != 204 {
        fails.push(format!("removing {path} answered {}", answer.status));
    }
}

/// The demo author changes only the files the author uploaded (issue #578): the administrator's file is refused with a 403 and its
/// title read back unchanged (issue #742), the author's own upload is renamed. The author's file is removed again.
async fn only_own_files(
    t: &Target,
    (admin, author): (Option<&str>, Option<&str>),
    id: i64,
    fails: &mut Vec<String>,
) {
    let path = format!("/files/{id}");
    let before = get(t, admin, &path).await.data()["title"].clone();
    let title = json!({"title": "Taken"});
    let theirs = send(t, author, "PATCH", &path, title.clone()).await;
    let after = get(t, admin, &path).await.data()["title"].clone();
    if theirs.status != 403 || after != before || before.is_null() {
        fails.push(format!(
            "the author's rename of the administrator's file answered {}, and its title went from {before} to {after}",
            theirs.status
        ));
    }
    let mine = upload(t, author, MINE, &picture()).await;
    let Some(own) = mine.data()["id"].as_i64() else {
        fails.push(format!("the author could not upload a file ({})", mine.status));
        return;
    };
    let renamed = send(t, author, "PATCH", &format!("/files/{own}"), title).await;
    if renamed.status != 200 {
        fails.push(format!("the author renamed their own file with {}", renamed.status));
    }
    removed(t, admin, &format!("/files/{own}"), fails).await;
}

/// The file and the collection of this step go away, and the file is gone for good.
async fn clean_up(t: &Target, admin: Option<&str>, id: i64, fails: &mut Vec<String>) {
    let deleted = send(t, admin, "DELETE", &format!("/files/{id}"), Value::Null).await;
    let gone = get(t, admin, &format!("/assets/{id}")).await;
    if deleted.status != 204 || gone.status != 404 {
        fails.push(format!(
            "removing the file answered {}, and reading it again {}",
            deleted.status, gone.status
        ));
    }
    removed(t, admin, &format!("/collections/{COLLECTION}"), fails).await;
}

pub async fn check(t: &Target, r: &mut Report) {
    let admin = t.admin().await;
    let author = t.login("author@example.com", crate::password::demo()).await;
    let mut fails = vec![];
    let token = admin.as_deref().unwrap_or_default();
    if let Err(e) = crate::clean::leftovers(t, token, NAMES).await {
        fails.push(e);
    }
    if let Some(id) = uploaded_and_used(t, admin.as_deref(), &mut fails).await {
        read_back(t, admin.as_deref(), id, &mut fails).await;
        permissions(t, (admin.as_deref(), author.as_deref()), id, &mut fails).await;
        only_own_files(t, (admin.as_deref(), author.as_deref()), id, &mut fails).await;
        clean_up(t, admin.as_deref(), id, &mut fails).await;
    }
    // An early return above (a failed upload or item) skips its removals: what it left goes by its fixed name.
    if let Err(e) = crate::clean::leftovers(t, token, NAMES).await {
        fails.push(e);
    }
    r.record_fails("files", &fails, "a picture was uploaded, used by an item through a relation, read back as it went in and resized (cached, with an ETag), sent with nosniff and a sandbox; a visitor was refused; the author read the administrator's file but could neither rename nor remove it (its title read back unchanged), and renamed their own; unknown bytes were refused (415) and a script named like a picture was kept as text, with the ending of a text, and sent as a download; the files and the collection of the step were removed, each with a 204");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step on a fresh in-process demo server, after a killed run left its collection and its files (issue #865): it passes, and
    /// it leaves no collection and no file of its own behind.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis); the self-test runs it"]
    async fn the_files_step_passes_on_a_fresh_server_and_leaves_no_collection_behind() {
        let (target, _) = crate::runner::local().await.unwrap();
        let admin = target.admin().await;
        let killed = json!({"collection": COLLECTION, "fields": [{"field": "title", "type": "string"}]});
        assert!(send(&target, admin.as_deref(), "POST", "/collections", killed).await.status < 300);
        for (name, bytes) in [(PICTURE, picture()), (MINE, picture()), (SCRIPT, b"a script".to_vec())] {
            assert_eq!(upload(&target, admin.as_deref(), name, &bytes).await.status, 200, "{name}");
        }
        let mut report = Report::default();
        check(&target, &mut report).await;
        let step = report.steps.iter().find(|s| s.name == "files").unwrap();
        assert!(step.passed, "{}", step.detail);
        let collections = get(&target, admin.as_deref(), "/collections").await;
        assert!(!collections.text.contains(COLLECTION), "{}", collections.text);
        let files = get(&target, admin.as_deref(), "/files?limit=-1").await;
        assert!(![PICTURE, MINE, SCRIPT].iter().any(|n| files.text.contains(n)), "{}", files.text);
    }
}
