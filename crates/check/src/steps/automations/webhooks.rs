//! Issue #242: a webhook is made, an item changes, and a local receiver gets a correctly signed request; a receiver that fails the first
//! time is tried again and the list of deliveries says so; a change the webhook does not listen to sends nothing.

use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::net::sign::signature;
use headla::Started;
use headla_testkit::receiver::{Receiver, Seen};
use serde_json::{json, Value};
use crate::wait::WORKER;
use std::cell::RefCell;
use std::future::Future;
use std::time::Duration;

crate::steps::auto_step!(local "webhooks", 505, |c, r| {
    if let Some(local) = c.target.local() {
        check(c.target, local, r).await;
    }
});

/// Call the API as `token` and take the body of the answer (shared with the webhook pictures, `batch_webhooks.rs`).
pub(crate) async fn call(t: &Target, method: &'static str, path: &str, token: &str, body: Value) -> Value {
    let r = t
        .call(Request::new(method, path).token(Some(token)).body(body))
        .await;
    r.body.unwrap_or_default()
}

/// The request is signed with the key: the signature of the timestamp and the body.
fn signed(seen: &Seen, secret: &str) -> bool {
    let stamp: u64 = seen.header("x-headla-timestamp").parse().unwrap_or(0);
    stamp > 0 && seen.header("x-headla-signature") == signature(secret, stamp, &seen.body)
}

/// Did one of the requests say `event` of the item `item`?
fn said_by(seen: &[Seen], event: &str, item: i64) -> bool {
    seen.iter().any(|s| {
        let body: Value = serde_json::from_str(&s.body).unwrap_or_default();
        body["event"].as_str() == Some(event) && body["item"].as_i64() == Some(item)
    })
}

/// The latest deliveries of the webhook, oldest first, as (attempt, status, receiver status).
async fn attempts(t: &Target, token: &str, id: &str) -> Vec<Attempt> {
    let body = call(
        t,
        "GET",
        &format!("/webhooks/{id}/deliveries"),
        token,
        json!(null),
    )
    .await;
    let list = body["data"].as_array().cloned().unwrap_or_default();
    list.iter()
        .rev()
        .map(|d| {
            (
                d["attempt"].as_u64().unwrap_or(0),
                d["status"].as_str().unwrap_or("").to_string(),
                d["http_status"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

/// A webhook made through the API: its id and its key.
async fn make(t: &Target, token: &str, body: Value) -> Result<(String, String), String> {
    let made = call(t, "POST", "/webhooks", token, body).await;
    let (id, secret) = (
        made["data"]["id"].as_str().unwrap_or("").to_string(),
        made["data"]["secret"].as_str().unwrap_or("").to_string(),
    );
    if id.is_empty() || !secret.starts_with("whsec_") {
        return Err(format!("the webhook was not made: {made}"));
    }
    Ok((id, secret))
}

/// The receiver got the request twice (the first answer was a failure), signed with the key, with one body that names what happened.
fn judge(got: &[Seen], secret: &str, item: i64) -> Result<(), String> {
    if got.len() != 2 {
        return Err(format!(
            "the receiver got {} requests, not 2 (the first answers 500)",
            got.len()
        ));
    }
    if !got.iter().all(|g| signed(g, secret)) || got[0].body != got[1].body {
        return Err(
            "a request was not signed with the key of the webhook, or the retry sent another body"
                .into(),
        );
    }
    let body: Value = serde_json::from_str(&got[1].body).unwrap_or_default();
    let said = (
        body["event"].as_str(),
        body["collection"].as_str(),
        body["item"].as_i64(),
    );
    if said != (Some("item.created"), Some("authors"), Some(item)) {
        return Err(format!(
            "the body does not name the event, the collection and the item: {body}"
        ));
    }
    Ok(())
}

/// One delivery as the list of the webhook shows it: (attempt, status, receiver status).
type Attempt = (u64, String, u64);

/// The events the receiver heard, as "event item" in the order they came, or "nothing".
fn events(seen: &[Seen]) -> String {
    let said: Vec<String> = seen
        .iter()
        .map(|s| {
            let body: Value = serde_json::from_str(&s.body).unwrap_or_default();
            format!("{} {}", body["event"].as_str().unwrap_or("?"), body["item"])
        })
        .collect();
    if said.is_empty() { "nothing".into() } else { said.join(", ") }
}

/// Wait, through the receiver's own wait (issue #989), at most `limit`, until the receiver of the webhook for deleted heard the
/// delete of `item`. The error names the limit and what the receiver did hear (issue #998).
async fn heard_delete(quiet: &Receiver, item: i64, limit: Duration) -> Result<(), String> {
    let heard = |s: &[Seen]| said_by(s, "item.deleted", item);
    let got = quiet.within(limit, heard).await;
    if heard(&got) {
        return Ok(());
    }
    Err(format!(
        "timed out after {} s waiting for the webhook for deleted to hear the delete of item {item}; it heard {}",
        limit.as_secs().max(1),
        events(&got)
    ))
}

/// Delete the item and wait until the receiver of the webhook for deleted heard it.
async fn remove_item(t: &Target, token: &str, item: i64, quiet: &Receiver) -> Result<(), String> {
    call(
        t,
        "DELETE",
        &format!("/items/authors/{item}"),
        token,
        json!(null),
    )
    .await;
    heard_delete(quiet, item, WORKER).await
}

/// Wait at most `limit` until `read` gives exactly `want`. The list shows a delivery before its outcome is written, so the
/// step waits for every final state, not only for the number of entries (issue #998). The error names the limit, what was
/// wanted and the last list read.
async fn listed<F, Fut>(want: &[Attempt], limit: Duration, mut read: F) -> Result<(), String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Vec<Attempt>>,
{
    let last = RefCell::new(Vec::new());
    let waited = crate::wait::until("the deliveries in the list", limit, || {
        let list = read();
        let last = &last;
        async move {
            let list = list.await;
            let done = list == want;
            last.replace(list);
            done.then_some(())
        }
    })
    .await;
    waited.map_err(|e| format!("{e}: they are {:?}, not {want:?}", last.into_inner()))
}

async fn run(t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let (receiver, quiet) = (
        Receiver::start(&[500], 200).await,
        Receiver::start(&[], 200).await,
    );
    let listening = json!({"name": "Self-test", "url": receiver.url, "collections": ["authors"], "events": ["created"]});
    let (id, secret) = make(t, &token, listening).await?;
    let hears_deleted = json!({"name": "Quiet", "url": quiet.url, "collections": ["authors"], "events": ["deleted"]});
    let (other_id, _) = make(t, &token, hears_deleted).await?;
    let item = call(
        t,
        "POST",
        "/items/authors",
        &token,
        json!({"name": "Webhook Wanda"}),
    )
    .await;
    let item_id = item["data"]["id"].as_i64().unwrap_or(0);
    judge(&receiver.wait_for(2).await, &secret, item_id)?;
    let want = [(1, "retry".to_string(), 500), (2, "ok".to_string(), 200)];
    listed(&want, WORKER, || attempts(t, &token, &id)).await?;
    if said_by(&quiet.seen(), "item.created", item_id) {
        return Err("a webhook that listens to deleted only was sent a created".into());
    }
    let heard = remove_item(t, &token, item_id, &quiet).await;
    for hook in [id.as_str(), other_id.as_str()] {
        call(
            t,
            "DELETE",
            &format!("/webhooks/{hook}"),
            &token,
            json!(null),
        )
        .await;
    }
    heard?;
    Ok("a change to an item sent a signed request to the receiver, which failed once and got it again after the back-off (retry, then ok); a webhook for another event heard only its own".into())
}

/// The step: needs the workers of the in-process server (the self-test starts them for the whole run).
pub async fn check(t: &Target, _local: &Started, r: &mut Report) {
    match run(t).await {
        Ok(d) => r.record("webhooks", true, d),
        Err(e) => r.record("webhooks", false, e),
    }
}

#[cfg(test)]
#[path = "webhooks_tests.rs"]
mod tests;
