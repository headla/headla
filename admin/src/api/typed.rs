//! Calls that read and write the typed shapes of `headla-wire`: the answer is read as an [`Answer`] of the shape the caller asks for,
//! and a body is a shape that is written. A feature's `api.rs` uses these, so it never reads JSON by key.

use super::client::{call, call_refused, problem, raw};
use super::faults::{unreadable, unwritten};
use super::refused::Refused;
use crate::app::state::AppState;
use crate::i18n::t;
use futures_util::future::{select, Either};
use gloo_timers::future::TimeoutFuture;
use headla_wire::answer::{self, Count};
use headla_wire::read::Field;
use serde::Serialize;
use serde_json::Value;
use std::future::Future;
use std::pin::pin;

/// How long a public read may take (milliseconds). The sign-in page waits for one before it draws its form, so a request that hangs must
/// end while a person is still there (issue #1165).
const PUBLIC_LIMIT: u32 = 5000;

/// The envelope of an answer opened: its `data` and the counts it carries. Opened once, for every shape, so the code that reads
/// the envelope is not made again for each shape in the admin.
fn open(v: &Value) -> Result<(Value, Count), String> {
    answer::open(v).map_err(unreadable)
}

/// The shape of `headla-wire` the `data` of an answer holds.
fn shape<T: Field>(v: Value) -> Result<T, String> {
    let (data, _) = open(&v)?;
    T::read(Some(&data)).map_err(unreadable)
}

/// The body of a request as JSON.
fn written<B: Serialize>(body: &B) -> Result<Value, String> {
    serde_json::to_value(body).map_err(unwritten)
}

/// `GET path`: the `data` of the answer.
pub async fn read<T: Field>(st: AppState, path: &str) -> Result<T, String> {
    shape(call(st, "GET", path, None).await?)
}

/// `GET path` of a list: the `data` and the counts the answer carries.
pub async fn read_counted<T: Field>(st: AppState, path: &str) -> Result<(T, Count), String> {
    let (data, count) = open(&call(st, "GET", path, None).await?)?;
    let shaped = T::read(Some(&data)).map_err(unreadable)?;
    Ok((shaped, count))
}

/// A request without a body that the server may refuse: the `data` of the answer, or the refusal with its `code` (a missing item
/// is `RESOURCE_NOT_FOUND`, so a page can say so instead of showing the message).
pub async fn ask_refused<T: Field>(st: AppState, path: &str) -> Result<T, Refused> {
    let answer = call_refused(st, "GET", path, None).await?;
    shape(answer).map_err(Refused::plain)
}

/// As [`ask_refused`], with the part of the answer named `beside` next to `data` (the rights of an item, issue #555); its default when
/// the answer has none.
pub async fn ask_refused_beside<T: Field, B: Field + Default>(
    st: AppState,
    path: &str,
    beside: &str,
) -> Result<(T, B), Refused> {
    let answer = call_refused(st, "GET", path, None).await?;
    let more = match answer.get(beside) {
        Some(v) => B::read(Some(v)).map_err(|e| Refused::plain(unreadable(e)))?,
        None => B::default(),
    };
    Ok((shape(answer).map_err(Refused::plain)?, more))
}

/// A request with a body (`POST`, `PATCH`, `PUT`): the `data` of the answer.
pub async fn send<B: Serialize, T: Field>(
    st: AppState,
    method: &str,
    path: &str,
    body: &B,
) -> Result<T, String> {
    shape(call(st, method, path, Some(written(body)?)).await?)
}

/// A request with a body, for a form: the `data` of the answer, and a refusal says what is wrong with each field.
pub async fn send_refused<B: Serialize, T: Field>(
    st: AppState,
    method: &str,
    path: &str,
    body: &B,
) -> Result<T, Refused> {
    let body = written(body).map_err(Refused::plain)?;
    let answer = call_refused(st, method, path, Some(body)).await?;
    shape(answer).map_err(Refused::plain)
}

/// A request with a body whose answer nothing reads, for a form: a refusal says what is wrong with each field.
pub async fn send_only_refused<B: Serialize>(
    st: AppState,
    method: &str,
    path: &str,
    body: &B,
) -> Result<(), Refused> {
    let body = written(body).map_err(Refused::plain)?;
    call_refused(st, method, path, Some(body)).await.map(|_| ())
}

/// A request with a body whose answer nothing reads.
pub async fn send_only<B: Serialize>(
    st: AppState,
    method: &str,
    path: &str,
    body: &B,
) -> Result<(), String> {
    call(st, method, path, Some(written(body)?))
        .await
        .map(|_| ())
}

/// A request without a body whose answer nothing reads (`DELETE`, or a `POST` that only asks).
pub async fn bare(st: AppState, method: &str, path: &str) -> Result<(), String> {
    call(st, method, path, None).await.map(|_| ())
}

/// A request without a body whose answer may have no content (204): the `data` of the answer, or None.
pub async fn ask_maybe<T: Field>(
    st: AppState,
    method: &str,
    path: &str,
) -> Result<Option<T>, String> {
    let v = call(st, method, path, None).await?;
    if v.is_null() {
        return Ok(None);
    }
    shape(v).map(Some)
}

/// A request without a body: the `data` of the answer.
pub async fn ask<T: Field>(st: AppState, method: &str, path: &str) -> Result<T, String> {
    shape(call(st, method, path, None).await?)
}

/// A request the server refused with a problem: its `code` and the message to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: String,
    pub message: String,
}

/// A request that needs no session and may be refused with a problem the caller reads by its code (the sign-in): the `data` of the
/// answer, or the refusal. The access token is not renewed on the way.
pub async fn attempt<B: Serialize, T: Field>(
    method: &str,
    path: &str,
    body: Option<&B>,
) -> Result<Result<T, Refusal>, String> {
    let body = body.map(written).transpose()?;
    let (status, v) = raw(method, path, body).await?;
    if status >= 400 {
        let (code, message) = problem(&v);
        return Ok(Err(Refusal { code, message }));
    }
    Ok(Ok(shape(v)?))
}

/// The status of a request that needs no session and whose answer nothing reads (the sign-out).
pub async fn status_of<B: Serialize>(method: &str, path: &str, body: &B) -> Result<u16, String> {
    raw(method, path, Some(written(body)?))
        .await
        .map(|(status, _)| status)
}

/// `GET path` without signing in (the public settings, the health): the `data` of the answer.
pub async fn public<T: Field>(path: &str) -> Result<T, String> {
    shape(public_body(path).await?)
}

/// `GET path` without signing in, for an answer that is the shape itself (no `data` around it).
pub async fn public_bare<T: Field>(path: &str) -> Result<T, String> {
    T::read(Some(&public_body(path).await?)).map_err(unreadable)
}

/// What `answer` gives, or an error when `limit` ends first; the answer is not waited for after that.
async fn in_time<T>(
    answer: impl Future<Output = Result<T, String>>,
    limit: impl Future<Output = ()>,
) -> Result<T, String> {
    match select(pin!(answer), pin!(limit)).await {
        Either::Left((given, _)) => given,
        Either::Right(_) => Err(t!("api-typed-no-answer-in-time")),
    }
}

async fn public_body(path: &str) -> Result<Value, String> {
    in_time(public_answer(path), TimeoutFuture::new(PUBLIC_LIMIT)).await
}

async fn public_answer(path: &str) -> Result<Value, String> {
    gloo_net::http::Request::get(path)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json::<Value>()
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_data_of_an_answer_is_read_as_the_shape_asked_for() {
        let body = json!({"data": [1, 2], "count": {"matching": 2}});
        let (data, count) = open(&body).unwrap();
        assert_eq!(data, json!([1, 2]));
        assert_eq!(count.matching, Some(2));
        assert_eq!(shape::<Vec<u32>>(body).unwrap(), vec![1, 2]);
    }

    #[test]
    fn an_answer_that_is_not_the_shape_says_so_and_a_body_is_written() {
        let bad = shape::<Vec<u32>>(json!({"data": "x"}));
        assert!(bad.unwrap_err().starts_with("The answer could not be read"));
        assert_eq!(written(&json!({"a": 1})).ok(), Some(json!({"a": 1})));
    }

    // The closest test is `ask_maybe_reads_data_nothing_or_the_refusal`; it cannot be extended, because the fake server it asks answers
    // calls of a session, and this is about a public read whose answer may never come (issue #1165). The step `appearance` of the
    // self-test sees the sign-in form come when the request hangs.
    #[test]
    fn a_public_read_ends_with_its_answer_or_at_its_limit() {
        use futures_util::future::{pending, ready};
        use futures_util::FutureExt;
        let given = in_time(ready(Ok::<_, String>(7)), pending()).now_or_never();
        assert_eq!(given, Some(Ok(7)));
        let refused = in_time(ready(Err::<u32, _>("down".to_string())), pending());
        assert_eq!(refused.now_or_never(), Some(Err("down".to_string())));
        let hung = in_time(pending::<Result<u32, String>>(), ready(()));
        let said = "The server did not answer in time.".to_string();
        assert_eq!(hung.now_or_never(), Some(Err(said)));
    }

    // The closest test is `the_data_of_an_answer_is_read_as_the_shape_asked_for` above; it cannot be extended, because it reads an
    // answer it is handed, and this sends the request and reads the three answers a delete may get (issue #727).
    #[test]
    fn ask_maybe_reads_data_nothing_or_the_refusal() {
        use crate::api::fake;
        let ask = || fake::run(|st| ask_maybe::<Vec<u32>>(st, "DELETE", "/roles/r-1"));
        fake::answer(200, json!({"data": [7]}));
        assert_eq!(ask(), Some(Ok(Some(vec![7]))));
        let sent = fake::asked();
        assert_eq!(
            (
                sent[0].method.as_str(),
                sent[0].path.as_str(),
                &sent[0].body
            ),
            ("DELETE", "/roles/r-1", &None)
        );
        fake::answer(204, Value::Null);
        assert_eq!(ask(), Some(Ok(None)));
        fake::answer(
            403,
            json!({"code": "PERMISSION_DENIED", "detail": "Your role can't do this."}),
        );
        assert_eq!(ask(), Some(Err("Your role can't do this.".to_string())));
    }
}
