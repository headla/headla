//! Issue #289: a part of a file over HTTP. A picture is uploaded and read in parts: a range in the middle, a suffix, an open range, a range of its
//! resized copy (`206` with `Content-Range`), two ranges and a range outside the file (`416`), and `If-Range` naming another file (all of it).
//! The closest step, `files` (`api.rs`), is at the size limit of a file, so this is a step of its own. Its file has a fixed name and is removed
//! before and after the checks, so a killed run leaves nothing behind.

use super::api::{picture, upload};
use crate::report::Report;
use crate::target::{Request, Response, Target};

crate::steps::auto_step!("files-ranges", 537, |c, r| {
    check(c.target, r).await;
});

/// The fixed name of the file this step uploads.
const NAME: &str = "selftest-files-ranges.png";

/// The fixed name of the video this step uploads (issue #964).
const VIDEO: &str = "selftest-files-ranges.mp4";

const NAMES: crate::clean::Names<'static> = crate::clean::Names {
    files: &[NAME, VIDEO],
    ..crate::clean::Names::NONE
};

async fn ask(t: &Target, admin: Option<&str>, path: &str, headers: &[(&'static str, &str)]) -> Response {
    let mut req = Request::new("GET", path).token(admin);
    for (name, value) in headers {
        req = req.header(name, value);
    }
    t.call(req).await
}

/// One case: what was asked, and the status, `Content-Range` and bytes that are wanted.
struct Case<'a> {
    what: &'static str,
    headers: Vec<(&'static str, &'a str)>,
    status: u16,
    range: String,
    bytes: Vec<u8>,
}

fn cases<'a>(sent: &[u8], etag: &'a str) -> Vec<Case<'a>> {
    let n = sent.len();
    let case = |what, headers, status, range, bytes: &[u8]| Case { what, headers, status, range, bytes: bytes.to_vec() };
    vec![
        case("the whole file", vec![], 200, String::new(), sent),
        case("a range in the middle", vec![("range", "bytes=2-5")], 206, format!("bytes 2-5/{n}"), &sent[2..6]),
        case("a suffix", vec![("range", "bytes=-4")], 206, format!("bytes {}-{}/{n}", n - 4, n - 1), &sent[n - 4..]),
        case("an open range", vec![("range", "bytes=10-")], 206, format!("bytes 10-{}/{n}", n - 1), &sent[10..]),
        case("two ranges", vec![("range", "bytes=0-1,4-5")], 416, format!("bytes */{n}"), &[]),
        case("a range outside the file", vec![("range", "bytes=99999-")], 416, format!("bytes */{n}"), &[]),
        case("If-Range of this file", vec![("range", "bytes=0-3"), ("if-range", etag)], 206, format!("bytes 0-3/{n}"), &sent[..4]),
        case("If-Range of another file", vec![("range", "bytes=0-3"), ("if-range", "\"old\"")], 200, String::new(), sent),
    ]
}

/// Every case on file `id`, and a part of its resized copy.
async fn parts(t: &Target, admin: Option<&str>, id: i64) -> Vec<String> {
    let path = format!("/assets/{id}");
    let whole = ask(t, admin, &path, &[]).await;
    let mut fails = vec![];
    if whole.header("accept-ranges") != "bytes" {
        fails.push(format!("the whole file answered Accept-Ranges {:?}", whole.header("accept-ranges")));
    }
    let etag = whole.header("etag").to_string();
    for c in cases(&picture(), &etag) {
        let got = ask(t, admin, &path, &c.headers).await;
        // A refused range is a problem that says why; any other answer holds exactly the bytes asked for.
        let refused = got.body.as_ref().and_then(|b| b["code"].as_str()) == Some("UNSERVABLE_RANGE");
        let held = if c.status == 416 { refused } else { got.bytes == c.bytes };
        if (got.status, got.header("content-range")) != (c.status, c.range.as_str()) || !held {
            fails.push(format!("{} answered {} {:?} with {} bytes, wanted {} {:?} with {}", c.what, got.status, got.header("content-range"), got.bytes.len(), c.status, c.range, c.bytes.len()));
        }
    }
    let copy = ask(t, admin, &format!("{path}?width=4"), &[]).await.bytes;
    let end = ask(t, admin, &format!("{path}?width=4"), &[("range", "bytes=-5")]).await;
    if end.status != 206 || copy.len() < 5 || end.bytes != copy[copy.len() - 5..] {
        fails.push(format!("the last 5 bytes of the resized copy answered {} with {} bytes", end.status, end.bytes.len()));
    }
    fails
}

/// Issue #964: an MP4 is sent as a video a browser plays in the page (its type, `inline`), and in parts, so it can seek.
async fn video(t: &Target, admin: Option<&str>) -> Vec<String> {
    let sent = [&[0, 0, 0, 0x18][..], b"ftypmp42\0\0\0\0isommp42", &[7; 4096]].concat();
    let Some(id) = upload(t, admin, VIDEO, &sent).await.data()["id"].as_i64() else {
        return vec!["the upload of an MP4 failed".into()];
    };
    let got = ask(t, admin, &format!("/assets/{id}"), &[("range", "bytes=100-199")]).await;
    let kind = (got.header("content-type"), got.header("content-disposition").split(';').next());
    let part = (got.status, got.header("content-range"), got.bytes == sent[100..200]);
    let range = format!("bytes 100-199/{}", sent.len());
    if kind != ("video/mp4", Some("inline")) || part != (206, range.as_str(), true) {
        return vec![format!("a range of an MP4 answered {kind:?} {part:?}, wanted video/mp4 inline, 206 {range}")];
    }
    vec![]
}

async fn check(t: &Target, r: &mut Report) {
    let admin = t.admin().await;
    let token = admin.as_deref().unwrap_or_default();
    let checks = async {
        let mut fails = match upload(t, admin.as_deref(), NAME, &picture()).await.data()["id"].as_i64() {
            Some(id) => parts(t, admin.as_deref(), id).await,
            None => vec!["the upload of the picture failed".into()],
        };
        fails.extend(video(t, admin.as_deref()).await);
        fails
    };
    let fails = crate::clean::around(t, token, NAMES, checks).await;
    r.record_fails("files-ranges", &fails, "a file was sent with Accept-Ranges: bytes; a range in the middle, a suffix, an open range and a range of a resized copy came back as 206 with Content-Range and only those bytes; two ranges and a range outside the file were refused with 416 and the problem UNSERVABLE_RANGE; If-Range of another file sent all of it; a range of an MP4 came back as 206 video/mp4 inline; the files of the step were removed");
}
