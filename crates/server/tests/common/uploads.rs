//! Helpers of the file tests: a picture, requests that are not JSON (the multipart upload, the bytes of an asset) and what they answered.

#![allow(dead_code)]

use super::Services;
use axum::body::Body;
use axum::http::Request;
#[allow(unused_imports)]
pub use headla::libs::core::files::png::decode;
use headla::libs::core::files::png::{encode, Image};
use headla::libs::core::files::Limits;
use headla_services::files::choice::{StorageChoice, DRIVER};
use headla_services::files::drivers::s3::{
    ACCESS_KEY, BUCKET, ENDPOINT, PREFIX, REGION, SECRET_KEY,
};
use headla_services::files::owner::MARKER;
use headla_services::files::storage::{Memory, Storage};
use headla_testkit::s3_server::{self as fake_s3, FakeS3};
use headla_testkit::{with_env, Env};
use http_body_util::BodyExt;
use serde_json::Value;
use std::future::Future;
use std::sync::Arc;
use tower::ServiceExt;

/// A picture of 8 by 4 pixels, red at the left and blue at the right.
#[allow(unused_imports)]
pub use headla_testkit::pictures::striped as picture;

/// A picture of 2 by 2 green pixels: the author's own file in the file tests. No other upload there has these bytes, so
/// an answer shows which file it is (issues #746, #769).
pub fn green_picture() -> Vec<u8> {
    plain_picture([20, 200, 60, 255])
}

/// A picture of 2 by 2 yellow pixels: the file the public role reads in the file tests, with bytes of its own (issue #769).
pub fn yellow_picture() -> Vec<u8> {
    plain_picture([230, 200, 20, 255])
}

/// A picture of 2 by 2 pixels of one colour.
fn plain_picture(colour: [u8; 4]) -> Vec<u8> {
    let rgba = [colour; 4].concat();
    encode(&Image {
        width: 2,
        height: 2,
        rgba,
    })
}

/// What the server answered to a request that is not JSON.
pub struct Raw {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub bytes: Vec<u8>,
}

impl Raw {
    pub fn header(&self, name: &str) -> String {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

/// One request through the whole app. A JSON success answer (the upload, a file's record) is checked against the OpenAPI
/// document; the bytes of an asset are not JSON, so the check leaves them alone.
pub async fn raw(s: &Services, req: Request<Body>) -> Raw {
    let (method, uri) = (req.method().to_string(), req.uri().to_string());
    let resp = headla::service(s.clone()).oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let headers = headla_testkit::http::header_pairs(resp.headers());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let raw = Raw {
        status,
        headers,
        bytes: bytes.to_vec(),
    };
    let kind = raw.header("content-type");
    super::documented::check(&method, &uri, (status, &kind), &raw.json());
    if uri.starts_with("/assets/") && matches!(status, 200 | 206) {
        // The document lists the type the bytes are sent as (issue #1242).
        let asset = &super::documented::DOC.doc()["paths"]["/assets/{id}"]["get"];
        let content = &asset["responses"][status.to_string()]["content"];
        assert!(content[&kind].is_object(), "{uri}: {kind} is not described");
    }
    raw
}

/// `POST /files` with the given parts: (field, file name, bytes).
pub async fn upload_parts(
    s: &Services,
    token: Option<&str>,
    parts: &[(&str, Option<&str>, &[u8])],
) -> Raw {
    let boundary = "----headla-test-boundary";
    let mut body = Vec::new();
    for (field, file, bytes) in parts {
        body.extend(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"").bytes(),
        );
        if let Some(name) = file {
            body.extend(format!("; filename=\"{name}\"\r\nContent-Type: image/png").bytes());
        }
        body.extend(b"\r\n\r\n");
        body.extend(*bytes);
        body.extend(b"\r\n");
    }
    body.extend(format!("--{boundary}--\r\n").bytes());
    let mut req = Request::builder().method("POST").uri("/files").header(
        "content-type",
        format!("multipart/form-data; boundary={boundary}"),
    );
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    raw(s, req.body(Body::from(body)).unwrap()).await
}

pub async fn upload(s: &Services, token: &str, name: &str, bytes: &[u8]) -> Raw {
    upload_parts(s, Some(token), &[("file", Some(name), bytes)]).await
}

pub async fn get_asset(
    s: &Services,
    token: Option<&str>,
    path: &str,
    extra: &[(&str, &str)],
) -> Raw {
    let mut req = Request::builder().uri(path);
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    for (n, v) in extra {
        req = req.header(*n, *v);
    }
    raw(s, req.body(Body::empty()).unwrap()).await
}

/// Services whose files are kept in a memory store the test reads too, and that store.
pub fn with_memory_store(env: &headla_testkit::Env) -> (Services, Arc<Memory>) {
    let store = Arc::new(Memory::default());
    let files = env
        .offline_services()
        .with_files(store.clone(), Limits::default());
    (Arc::new(files), store)
}

/// The keys of the files the store holds, sorted (without the marker of the project).
pub async fn held(store: &dyn Storage) -> Vec<String> {
    let mut keys: Vec<String> = store
        .keys()
        .await
        .unwrap()
        .into_iter()
        .map(|k| k.key)
        .filter(|k| k != MARKER)
        .collect();
    keys.sort();
    keys
}

/// Run `body` once on every store the file tests cover (issue #290), each time in an environment of its own: the `Memory` store, then
/// the S3 driver against the fake store of the testkit, started here on this machine, so a plain `cargo test` covers both. With
/// `HEADLA_FILES_DRIVER=s3` and `HEADLA_FILES_S3_ENDPOINT` set by hand, the second run uses that store instead, under a prefix of its own.
pub async fn on_every_store<F, Fut>(body: F)
where
    F: Fn(Arc<Env>, Arc<dyn Storage>) -> Fut,
    Fut: Future<Output = ()>,
{
    eprintln!("The files are kept in memory.");
    with_env(true, |env| body(env, Arc::new(Memory::default()))).await;
    if let Some(real) = named_store() {
        eprintln!("The files are kept in the S3-compatible store the settings name.");
        return with_env(true, |env| body(env, real)).await;
    }
    let fake = FakeS3::start().await.unwrap();
    eprintln!(
        "The files are kept in a fake S3-compatible store at {}.",
        fake.base()
    );
    // Objects of other software in the same bucket, two hours old and named as a file's bytes would be: no test, the sweep included, may
    // read or remove them.
    let foreign = [
        "0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5b",
        "0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5b.w10",
        "other-app/0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5c",
    ];
    for key in foreign {
        fake.insert(key, b"not Headla's", 7200);
    }
    let store = s3_store(&fake, fake_s3::SECRET_KEY);
    with_env(true, |env| body(env, store)).await;
    let skipped = std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1");
    let kept = fake.keys();
    assert!(
        foreign.iter().all(|k| kept.contains(&k.to_string())),
        "the objects of other software survive: {kept:?}"
    );
    assert!(
        skipped || kept.iter().any(|k| k.starts_with("headla/")),
        "the S3 run kept its files under its own prefix in the fake store"
    );
}

/// The S3 driver against the store the settings of this run name, when `HEADLA_FILES_DRIVER=s3` and an endpoint are set.
fn named_store() -> Option<Arc<dyn Storage>> {
    let read = |name: &str| std::env::var(name).ok();
    if read(DRIVER).as_deref() != Some("s3") || read(ENDPOINT).is_none() {
        return None;
    }
    Some(
        StorageChoice::collect(read, read)
            .with(PREFIX, &headla::libs::core::random_token())
            .build(&Default::default())
            .unwrap()
            .storage,
    )
}

/// The S3 driver, built as the server builds it, against `fake` and signing with `secret`.
pub fn s3_store(fake: &FakeS3, secret: &str) -> Arc<dyn Storage> {
    let built = s3_choice(fake, secret).build(&Default::default());
    built.unwrap().storage
}

/// The settings that name `fake` and sign with `secret`.
pub fn s3_choice(fake: &FakeS3, secret: &str) -> StorageChoice {
    StorageChoice::collect(|name| (name == DRIVER).then(|| "s3".to_string()), |_| None)
        .with(ENDPOINT, fake.base())
        .with(BUCKET, fake_s3::BUCKET)
        .with(REGION, fake_s3::REGION)
        .with(ACCESS_KEY, fake_s3::ACCESS_KEY)
        .with(SECRET_KEY, secret)
}
