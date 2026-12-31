//! Tests of the answer that carries a file.

use super::*;
use headla_services::files::Content;

fn served(inline: bool) -> Served {
    Served {
        content: Content::Held(vec![1, 2, 3]),
        content_type: "image/png".into(),
        filename: "a b.png".into(),
        inline,
        etag: "\"abc\"".into(),
        transform: Some("applied"),
    }
}

fn asking(etag: &str) -> HeaderMap {
    with(header::IF_NONE_MATCH, etag)
}

fn with(name: HeaderName, value: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(value) {
        h.insert(name, v);
    }
    h
}

async fn body(r: Response) -> Vec<u8> {
    axum::body::to_bytes(r.into_body(), 1024)
        .await
        .map(|b| b.to_vec())
        .unwrap_or_default()
}

fn head<'a>(r: &'a Response, name: &str) -> &'a str {
    r.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

#[test]
fn a_file_is_sent_with_the_headers_that_keep_a_browser_from_running_it() {
    let r = file_response(served(true), &HeaderMap::new());
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(head(&r, "content-type"), "image/png");
    assert_eq!(head(&r, "content-length"), "3");
    assert!(head(&r, "content-disposition").starts_with("inline;"));
    assert_eq!(head(&r, "x-content-type-options"), "nosniff");
    assert!(head(&r, "content-security-policy").contains("sandbox"));
    assert_eq!(head(&r, "cache-control"), "private, no-cache");
    assert_eq!(head(&r, "etag"), "\"abc\"");
    assert_eq!(head(&r, TRANSFORM_HEADER), "applied");
    assert_eq!(
        head(&r, "accept-ranges"),
        "bytes",
        "a part may be asked for"
    );
    assert!(head(
        &file_response(served(false), &HeaderMap::new()),
        "content-disposition"
    )
    .starts_with("attachment;"));
}

#[test]
fn only_video_and_audio_may_load_themselves_into_the_page_the_browser_makes_for_them() {
    // Issue #964: a browser that opens a video makes a page whose player loads the file again, as media; nothing else may load or run.
    let video = Served {
        content_type: "video/webm".into(),
        ..served(true)
    };
    let r = file_response(video, &HeaderMap::new());
    let csp = head(&r, "content-security-policy");
    assert!(
        csp.contains("media-src 'self'")
            && csp.contains("default-src 'none'")
            && csp.contains("sandbox"),
        "{csp}"
    );
    for other in ["image/png", "text/plain", "application/octet-stream"] {
        let file = Served {
            content_type: other.into(),
            ..served(true)
        };
        let r = file_response(file, &HeaderMap::new());
        assert!(
            !head(&r, "content-security-policy").contains("media-src"),
            "{other}"
        );
    }
}

#[test]
fn a_request_that_has_the_bytes_gets_304_and_no_body() {
    for sent in ["\"abc\"", "W/\"abc\"", "\"zzz\", \"abc\"", "*"] {
        let r = file_response(served(true), &asking(sent));
        assert_eq!(r.status(), StatusCode::NOT_MODIFIED, "{sent}");
        assert_eq!(head(&r, "etag"), "\"abc\"");
        assert_eq!(head(&r, "content-length"), "");
    }
    assert_eq!(
        file_response(served(true), &asking("\"other\"")).status(),
        StatusCode::OK
    );
}

#[test]
fn a_download_is_asked_for_by_name() {
    let q = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
    assert!(wants_download(&q("download", "")));
    assert!(wants_download(&q("download", "true")));
    assert!(!wants_download(&q("download", "false")));
    assert!(!wants_download(&q("download", "0")));
    assert!(!wants_download(&q("width", "10")));
}

/// Issue #289: a part is `206` with the range it holds; a range outside the file is `416` with the size and a problem that says why; the
/// headers stay as they are.
#[tokio::test]
async fn a_part_is_206_and_a_range_outside_the_file_416() {
    let r = file_response(served(true), &with(header::RANGE, "bytes=1-"));
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    let wanted = ("bytes 1-2/3", "2", "image/png", "\"abc\"", "bytes");
    let got = (
        head(&r, "content-range"),
        head(&r, "content-length"),
        head(&r, "content-type"),
        head(&r, "etag"),
        head(&r, "accept-ranges"),
    );
    assert_eq!(got, wanted);
    assert!(head(&r, "content-security-policy").contains("sandbox"));
    assert_eq!(body(r).await, [2, 3]);
    let whole = file_response(served(true), &HeaderMap::new());
    assert_eq!(body(whole).await, [1, 2, 3]);
    let outside = file_response(served(true), &with(header::RANGE, "bytes=3-"));
    assert_eq!(outside.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(head(&outside, "content-range"), "bytes */3");
    assert_eq!(head(&outside, "content-type"), "application/problem+json");
    let problem: serde_json::Value =
        serde_json::from_slice(&body(outside).await).unwrap_or_default();
    assert_eq!(
        (problem["status"].as_u64(), problem["code"].as_str()),
        (Some(416), Some("UNSERVABLE_RANGE"))
    );
    assert_eq!(
        problem["detail"],
        "The range is outside the file of 3 bytes, or asks for more than one part."
    );
    let mut both = with(header::RANGE, "bytes=0-0");
    both.extend(asking("\"abc\""));
    let cached = file_response(served(true), &both);
    assert_eq!(
        cached.status(),
        StatusCode::NOT_MODIFIED,
        "a request that has the bytes needs no part"
    );
}

/// Issue #287: every `Accept` header of a request counts. The closest tests here are of the answer's headers; none reads a request.
#[test]
fn the_accept_headers_of_a_request_are_read_as_one_list() {
    let mut request = HeaderMap::new();
    assert_eq!(accept(&request), "");
    request.append(header::ACCEPT, HeaderValue::from_static("image/webp"));
    request.append(header::ACCEPT, HeaderValue::from_static("*/*;q=0.8"));
    assert_eq!(accept(&request), "image/webp,*/*;q=0.8");
}
