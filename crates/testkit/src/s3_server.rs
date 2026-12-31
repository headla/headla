//! A fake S3-compatible store that listens on this machine (issue #290), like the fake sign-in provider: one bucket, path-style
//! addresses (`/<bucket>/<key>`), `PUT` (with `If-None-Match: *` only when there is no such object), `GET` (whole, or one `Range: bytes=a-b`), `HEAD` and `DELETE` of an object and the listing `GET /<bucket>?list-type=2` with a prefix and
//! pages. Every request must carry an AWS Signature Version 4 that a real store would accept: the fake recomputes it with its own
//! secret and answers 403 `SignatureDoesNotMatch` otherwise. Nothing here is for production.

mod listing;
mod object;

use axum::body::Bytes;
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use headla_net::sigv4::{authorization, sha256_hex, Keys, Request};
use listing::list;
use object::{object, without_length};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The access key the fake store knows.
pub const ACCESS_KEY: &str = "fake-access-key";
/// The secret the fake store signs with.
pub const SECRET_KEY: &str = "fake-secret-key-of-the-test-store";
/// The one bucket.
pub const BUCKET: &str = "headla-files";
/// The region of the signatures.
pub const REGION: &str = "us-east-1";

#[derive(Debug)]
struct Inner {
    objects: BTreeMap<String, (Vec<u8>, i64)>,
    page: usize,
    refused: usize,
    /// Answer a `Range` with the whole object (200), as some stores do.
    whole_for_range: bool,
    /// Answer a `Range` with a part of the same length from the first byte on.
    parts_from_start: bool,
    /// Answer a `Range` with its part and the status of a whole object (200).
    parts_as_whole: bool,
    /// List every object of the bucket whatever `prefix` asks for.
    any_prefix: bool,
    /// Answer every `GET` of an object 404 while `HEAD` still finds it (deleted after its size was read).
    gone_on_get: bool,
    /// Answer a `PUT` with a condition 501, as a store that does not know it.
    no_conditions: bool,
    /// Send a whole object without its length.
    no_lengths: bool,
    /// The object that is written right after the first one is deleted: both keys.
    late: Option<(String, String)>,
    /// Every page of a listing is the first one and names the next of this many pages, round and round (0: the pages end).
    circle: usize,
    /// The method and the key of every request whose signature was accepted, in order.
    requests: Vec<String>,
}

type Shared = Arc<Mutex<Inner>>;

fn lock(inner: &Shared) -> std::sync::MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|e| e.into_inner())
}

/// The running fake store; it stops when this is dropped.
#[derive(Debug)]
pub struct FakeS3 {
    base: String,
    inner: Shared,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeS3 {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeS3 {
    /// Start the store on a free port of this machine, with an empty bucket and pages of 1000 keys.
    pub async fn start() -> Result<FakeS3, String> {
        let (listener, base) = crate::http::bind_here().await?;
        let inner = Arc::new(Mutex::new(Inner {
            objects: BTreeMap::new(),
            page: 1000,
            refused: 0,
            whole_for_range: false,
            parts_from_start: false,
            parts_as_whole: false,
            any_prefix: false,
            gone_on_get: false,
            no_conditions: false,
            no_lengths: false,
            late: None,
            circle: 0,
            requests: vec![],
        }));
        // A real store takes objects of gigabytes: no limit on what a test puts.
        let app = Router::new()
            .fallback(answer)
            .layer(DefaultBodyLimit::disable())
            .with_state(inner.clone());
        let task = crate::http::serve_on(listener, app);
        Ok(FakeS3 { base, inner, task })
    }

    /// The endpoint (`http://127.0.0.1:<port>`).
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The listing gives at most `keys` keys a page from now on (so a test sees the pages followed).
    pub fn page_size(&self, keys: usize) {
        lock(&self.inner).page = keys.max(1);
    }

    /// Keep `bytes` under `key` as written `age` seconds ago, without a request (many keys at once, or an old one).
    pub fn insert(&self, key: &str, bytes: &[u8], age: i64) {
        lock(&self.inner)
            .objects
            .insert(key.to_string(), (bytes.to_vec(), now() - age));
    }

    /// From now on a `Range` is answered with the whole object (200), as a store without ranges answers.
    pub fn ignore_ranges(&self) {
        lock(&self.inner).whole_for_range = true;
    }

    /// From now on a `Range` is answered (206) with as many bytes from the first one on, as a broken proxy answers.
    pub fn answer_ranges_from_the_start(&self) {
        lock(&self.inner).parts_from_start = true;
    }

    /// From now on a `Range` is answered with its part, but with status 200, as a broken proxy answers.
    pub fn call_parts_whole(&self) {
        lock(&self.inner).parts_as_whole = true;
    }

    /// From now on a listing names every object of the bucket, as a store or a proxy that ignores `prefix` answers.
    pub fn ignore_prefixes(&self) {
        lock(&self.inner).any_prefix = true;
    }

    /// From now on a `GET` of an object is answered 404 while `HEAD` still finds it, as when it is deleted after its size was read.
    pub fn lose_on_get(&self) {
        lock(&self.inner).gone_on_get = true;
    }

    /// From now on a `PUT` with a condition is answered 501, as a store answers that does not know it.
    pub fn refuse_conditions(&self) {
        lock(&self.inner).no_conditions = true;
    }

    /// From now on a `GET` of a whole object is answered without a `Content-Length`, in chunks, as some proxies answer.
    pub fn send_no_lengths(&self) {
        lock(&self.inner).no_lengths = true;
    }

    /// When `key` is deleted, `late` is written right after it, as by a request that was still at work on the object.
    pub fn write_after_delete(&self, key: &str, late: &str) {
        lock(&self.inner).late = Some((key.to_string(), late.to_string()));
    }

    /// From now on the pages of a listing name each other in a circle of `pages`, as a broken store answers: with 1 every page names itself.
    pub fn circle_the_pages(&self, pages: usize) {
        lock(&self.inner).circle = pages;
    }

    /// The keys in the bucket, sorted.
    pub fn keys(&self) -> Vec<String> {
        lock(&self.inner).objects.keys().cloned().collect()
    }

    /// The requests that were answered so far, each as `GET headla/k1` (a listing has no key), and forget them.
    pub fn take_requests(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.inner).requests)
    }

    /// How many requests were refused for their signature.
    pub fn refused(&self) -> usize {
        lock(&self.inner).refused
    }
}

/// The seconds since 1970.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn error(status: StatusCode, code: &str) -> Response {
    let body = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Error><Code>{code}</Code><Message>{code}</Message></Error>");
    (status, [("content-type", "application/xml")], body).into_response()
}

/// Does the request carry the signature a real store would compute for it?
fn signed(method: &Method, uri: &Uri, headers: &HeaderMap, body: &[u8]) -> bool {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let (Some(given), Some(when), Some(hash)) = (
        text("authorization"),
        text("x-amz-date"),
        text("x-amz-content-sha256"),
    ) else {
        return false;
    };
    let Some(names) = given
        .split("SignedHeaders=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
    else {
        return false;
    };
    let signed: Option<Vec<(String, String)>> = names
        .split(';')
        .map(|n| Some((n.to_string(), text(n)?.to_string())))
        .collect();
    let query: Vec<(String, String)> = form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let (Some(signed), true) = (signed, hash == sha256_hex(body)) else {
        return false;
    };
    let keys = Keys {
        access_key: ACCESS_KEY,
        secret_key: SECRET_KEY,
        region: REGION,
    };
    let request = Request {
        method: method.as_str(),
        path: uri.path(),
        query: &query,
        headers: &signed,
        payload_hash: hash,
    };
    authorization(&keys, when, &request) == given
}

async fn answer(
    State(s): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !signed(&method, &uri, &headers, &body) {
        lock(&s).refused += 1;
        return error(StatusCode::FORBIDDEN, "SignatureDoesNotMatch");
    }
    let path = uri.path().trim_start_matches('/');
    let (bucket, key) = path.split_once('/').unwrap_or((path, ""));
    if bucket != BUCKET {
        return error(StatusCode::NOT_FOUND, "NoSuchBucket");
    }
    let mut inner = lock(&s);
    inner.requests.push(format!("{method} {key}"));
    match (method.as_str(), key) {
        ("GET", "") => list(&inner, uri.query().unwrap_or("")),
        ("PUT", _) if headers.contains_key("if-none-match") && inner.no_conditions => {
            error(StatusCode::NOT_IMPLEMENTED, "NotImplemented")
        }
        ("PUT", key)
            if headers.contains_key("if-none-match") && inner.objects.contains_key(key) =>
        {
            error(StatusCode::PRECONDITION_FAILED, "PreconditionFailed")
        }
        ("PUT", key) if !key.is_empty() => {
            inner
                .objects
                .insert(key.to_string(), (body.to_vec(), now()));
            StatusCode::OK.into_response()
        }
        // A `HEAD` answer is the `GET` answer without its body: the server keeps its length.
        ("GET" | "HEAD", key) => match inner.objects.get(key) {
            Some(_) if method == Method::GET && inner.gone_on_get => {
                error(StatusCode::NOT_FOUND, "NoSuchKey")
            }
            Some((bytes, _)) => {
                let range = headers.get("range").and_then(|r| r.to_str().ok());
                let part = range.filter(|_| !inner.whole_for_range);
                let mut answer = object(bytes, part, inner.parts_from_start);
                if inner.parts_as_whole {
                    *answer.status_mut() = StatusCode::OK;
                }
                if inner.no_lengths && method == Method::GET {
                    answer = without_length(answer);
                }
                answer
            }
            None => error(StatusCode::NOT_FOUND, "NoSuchKey"),
        },
        ("DELETE", key) => {
            inner.objects.remove(key);
            if let Some((_, late)) = inner.late.take_if(|(gone, _)| gone == key) {
                inner.objects.insert(late, (b"late".to_vec(), now()));
            }
            StatusCode::NO_CONTENT.into_response()
        }
        _ => error(StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed"),
    }
}
