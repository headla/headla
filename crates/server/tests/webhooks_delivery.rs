//! Webhooks end to end (issue #242): a change to an item reaches the receiver as a correctly signed `POST`; a receiver that fails is tried
//! again after a back-off and the attempts are listed; a webhook that does not listen to the event, or is switched off, hears nothing.
//! Every wait for a delivery goes through the receiver's own wait, and a "nothing came" check first proves that the workers have
//! handled the change (issue #989), so a loaded build machine neither fails the test nor makes a quiet check pass too early.

mod common;

use common::api::as_admin;
use common::wait::{seen, until_async};
use common::{send, Services};
use headla_jobs::Workers;
use headla_net::sign::signature;
use headla_testkit::receiver::{Receiver, Seen};
use headla_testkit::wait::WORKER;
use headla_testkit::with_env;
use serde_json::{json, Value};

async fn webhook(s: &Services, admin: &str, url: &str, events: Value) -> (String, String) {
    let body = json!({"name": "Rebuild", "url": url, "collections": ["authors"], "events": events});
    let a = send(s, "POST", "/webhooks", Some(admin), body).await;
    assert_eq!(a.status, 201, "{:?}", a.body);
    let get = |k: &str| a.body["data"][k].as_str().unwrap_or("").to_string();
    (get("id"), get("secret"))
}

fn check_signature(seen: &Seen, secret: &str) {
    let stamp: u64 = seen.header("x-headla-timestamp").parse().unwrap_or(0);
    assert!(stamp > 1_700_000_000, "a timestamp is sent");
    assert_eq!(
        seen.header("x-headla-signature"),
        signature(secret, stamp, &seen.body)
    );
    assert_eq!(seen.header("content-type"), "application/json");
}

/// The body of the one delivery names the event, the collection and the item, and carries the id of the delivery.
fn check_body(seen: &Seen, item: i64) {
    let body: Value = serde_json::from_str(&seen.body).unwrap_or_default();
    let said = (
        body["event"].as_str(),
        body["collection"].as_str(),
        body["item"].as_i64(),
    );
    assert_eq!(said, (Some("item.created"), Some("authors"), Some(item)));
    assert!(
        body["time"].as_str().is_some_and(|t| t.ends_with('Z')),
        "{body}"
    );
    assert_eq!(
        body["delivery"].as_str(),
        Some(seen.header("x-headla-delivery"))
    );
}

/// Three webhooks: one for created and updated, one for deleted only, one for created that is switched off.
async fn three(s: &Services, admin: &str, (listening, quiet): (&Receiver, &Receiver)) -> String {
    let (_, secret) = webhook(s, admin, &listening.url, json!(["created", "updated"])).await;
    webhook(s, admin, &quiet.url, json!(["deleted"])).await;
    let (off, _) = webhook(s, admin, &quiet.url, json!(["created"])).await;
    let path = format!("/webhooks/{off}");
    send(s, "PATCH", &path, Some(admin), json!({"enabled": false})).await;
    secret
}

/// The services of `env`, workers that deliver its webhooks, and an access token of the administrator.
async fn with_webhooks(env: &headla_testkit::Env) -> (Services, Workers, String) {
    let (s, admin) = as_admin(env).await;
    let workers = env.webhook_workers(&s);
    (s, workers, admin)
}

#[tokio::test]
async fn a_change_reaches_the_receiver_signed_and_only_when_the_webhook_listens() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_webhooks(&env).await;
        let (listening, quiet) = (
            Receiver::start(&[], 200).await,
            Receiver::start(&[], 200).await,
        );
        let secret = three(&s, &admin, (&listening, &quiet)).await;
        let made = send(
            &s,
            "POST",
            "/items/authors",
            Some(&admin),
            json!({"name": "Webhook Wanda"}),
        )
        .await;
        assert!(made.status < 300, "{:?}", made.body);
        let id = made.body["data"]["id"].as_i64().unwrap_or(0);
        let got = listening.wait_for(1).await;
        assert_eq!(got.len(), 1, "one delivery for one change");
        check_signature(&got[0], &secret);
        check_body(&got[0], id);
        handled(&s, &admin, 1).await;
        // Once the change is handled, a second delivery of the same create would be here (issue #998).
        assert_eq!(
            listening.seen().len(),
            1,
            "one delivery for one change, also once it is handled"
        );
        assert!(
            quiet.seen().is_empty(),
            "no event it listens to, and one switched off"
        );
        // A list that is refused starts no webhook (issues #1446 and #1556): the count of handled changes below holds the delete alone.
        let list = json!({"keys": [id, 999_999], "data": {"name": "Refused"}});
        let refused = send(&s, "PATCH", "/items/authors", Some(&admin), list).await;
        assert_eq!(refused.status, 404, "{:?}", refused.body);
        let new = json!([{"name": "Refused"}, {"nope": 1}]);
        let refused = send(&s, "POST", "/items/authors", Some(&admin), new).await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
        let gone = send(
            &s,
            "DELETE",
            "/items/authors",
            Some(&admin),
            json!({ "keys": [id] }),
        )
        .await;
        assert!(gone.status < 300);
        assert_eq!(
            quiet.wait_for(1).await.len(),
            1,
            "the webhook for deleted hears the delete"
        );
        handled(&s, &admin, 2).await;
        assert_eq!(listening.seen().len(), 1, "and the other one does not");
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn a_receiver_that_fails_is_tried_again_and_every_attempt_is_listed() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_webhooks(&env).await;
        let flaky = Receiver::start(&[500, 307], 200).await;
        let (id, secret) = webhook(&s, &admin, &flaky.url, json!(["created"])).await;
        send(
            &s,
            "POST",
            "/items/authors",
            Some(&admin),
            json!({"name": "Retry Rita"}),
        )
        .await;
        let got = flaky.wait_for(3).await;
        assert_eq!(got.len(), 3, "two failures and the delivery that works");
        assert!(
            got.iter().all(|g| g.body == got[0].body),
            "every attempt sends the same body"
        );
        got.iter().for_each(|g| check_signature(g, &secret));
        let attempts = until_async(30, || async {
            let list = deliveries(&s, &admin, &id).await;
            let done = list.len() == 3;
            seen(list, done)
        })
        .await;
        let seen: Vec<(u64, String, u64)> = attempts
            .iter()
            .rev()
            .map(|a| {
                (
                    a["attempt"].as_u64().unwrap_or(0),
                    a["status"].as_str().unwrap_or("").to_string(),
                    a["http_status"].as_u64().unwrap_or(0),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (1, "retry".into(), 500),
                // ASVS 5.0.0 V15.3.2: a redirect is a failure and is not followed. A client that followed it would get the 200 here.
                (2, "retry".into(), 307),
                (3, "ok".into(), 200)
            ]
        );
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn a_receiver_that_never_works_ends_as_a_failed_delivery_in_the_list_and_the_jobs() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_webhooks(&env).await;
        let down = Receiver::start(&[], 500).await;
        let (id, _) = webhook(&s, &admin, &down.url, json!(["created"])).await;
        send(
            &s,
            "POST",
            "/items/authors",
            Some(&admin),
            json!({"name": "Down Dan"}),
        )
        .await;
        assert_eq!(down.wait_for(6).await.len(), 6, "six runs in all");
        let last = until_async(30, || async {
            let list = deliveries(&s, &admin, &id).await;
            let last = list.first().cloned().unwrap_or_default();
            let done = last["status"] == "failed";
            seen(last, done)
        })
        .await;
        assert_eq!(
            (last["status"].clone(), last["attempt"].clone()),
            (json!("failed"), json!(6)),
            "{last}"
        );
        let jobs = failed_deliver_jobs(&s, &admin).await;
        assert_eq!(jobs["data"].as_array().map(Vec::len), Some(1), "{jobs}");
        workers.stop().await;
    })
    .await;
}

/// The number of jobs named `name` in `state`, as the jobs list counts them.
async fn jobs(s: &Services, admin: &str, name: &str, state: &str) -> u64 {
    let path = format!("/jobs?name={name}&state={state}");
    let list = send(s, "GET", &path, Some(admin), json!(null)).await;
    list.body["count"]["matching"].as_u64().unwrap_or(0)
}

/// Wait until the workers have handled `changes` item changes: that many dispatch jobs are done and no delivery job is
/// queued or running. Only then can a "nothing came" check pass: a fixed pause can end before a loaded worker has even
/// dispatched (issue #989).
async fn handled(s: &Services, admin: &str, changes: u64) {
    let state = until_async(WORKER.as_secs(), || async {
        let state = (
            jobs(s, admin, "webhooks.dispatch", "done").await,
            jobs(s, admin, "webhooks.deliver", "queued").await,
            jobs(s, admin, "webhooks.deliver", "running").await,
        );
        seen(state, state == (changes, 0, 0))
    })
    .await;
    assert_eq!(
        state,
        (changes, 0, 0),
        "done dispatches, queued and running deliveries"
    );
}

/// The deliveries of webhook `id`, newest first, as its list shows them.
async fn deliveries(s: &Services, admin: &str, id: &str) -> Vec<Value> {
    let path = format!("/webhooks/{id}/deliveries");
    let list = send(s, "GET", &path, Some(admin), json!(null)).await;
    list.body["data"].as_array().cloned().unwrap_or_default()
}

/// The failed `webhooks.deliver` jobs as the list shows them, waiting up to thirty seconds until it holds one.
/// The last delivery record is written as `failed` before its job is marked failed in the queue, a moment later, so one read
/// of the list can come too early (this made the test fail now and then under load).
async fn failed_deliver_jobs(s: &Services, admin: &str) -> Value {
    until_async(30, || async {
        let path = "/jobs?state=failed&name=webhooks.deliver";
        let jobs = send(s, "GET", path, Some(admin), json!(null)).await.body;
        let done = jobs["data"].as_array().map(Vec::len) == Some(1);
        seen(jobs, done)
    })
    .await
}
