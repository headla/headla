//! The Jobs API through the real router and PostgreSQL: who may see the queue,
//! the filters, and retry and cancel with their refusals.

mod common;

use common::{access_token, send};
use headla_core::queue_name;
use headla_testkit::{with_env, Env};
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The ids of a failed, a done, a pending and a running job. The queue table is
/// shared by every project, so the ids carry this test's schema.
struct Ids {
    failed: String,
    done: String,
    pending: String,
    running: String,
}

/// A job row in a state the queue library would leave it in.
async fn insert(env: &Env, id: &str, status: &str, attempts: i32, result: Value) {
    let queue = queue_name(Some(&env.schema));
    let envelope = json!({"name": "demo.send", "version": 1, "payload": {"to": id}}).to_string();
    sqlx::query(
        "INSERT INTO apalis.jobs (id, job_type, job, status, attempts, max_attempts, last_result, done_at)
         VALUES ($1, $2, convert_to($3, 'UTF8'), $4, $5, 3, $6, CASE WHEN $4 IN ('Done', 'Failed') THEN now() END)",
    )
    .bind(id)
    .bind(&queue)
    .bind(envelope)
    .bind(status)
    .bind(attempts)
    .bind(result)
    .execute(&env.db.pool)
    .await
    .unwrap();
}

async fn setup(env: &Env) -> Ids {
    let id = |n: &str| format!("{}-{n}", env.schema);
    let ids = Ids {
        failed: id("failed"),
        done: id("done"),
        pending: id("pending"),
        running: id("running"),
    };
    let broke = json!({"Err": "the mail server said no"});
    insert(env, &ids.failed, "Failed", 3, broke).await;
    insert(env, &ids.done, "Done", 1, json!({"Ok": null})).await;
    insert(env, &ids.pending, "Pending", 0, Value::Null).await;
    insert(env, &ids.running, "Running", 1, Value::Null).await;
    ids
}

/// The services of `env`, the four jobs of [`setup`], and an access token of the administrator.
async fn jobs_as_admin(env: &Env) -> (common::Services, Ids, String) {
    let s = Arc::new(env.offline_services());
    let ids = setup(env).await;
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    (s, ids, admin)
}

/// `POST /jobs/{id}/{action}` (retry or cancel) as `token`.
async fn act(s: &common::Services, token: &str, id: &str, action: &str) -> common::Answer {
    let uri = format!("/jobs/{id}/{action}");
    send(s, "POST", &uri, Some(token), Value::Null).await
}

#[tokio::test]
async fn only_those_with_a_grant_see_the_queue() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let ids = setup(&env).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let uri = format!("/jobs/{}/retry", ids.failed);
        for (method, token, path) in [
            ("GET", None, "/jobs"),
            ("GET", Some(editor.as_str()), "/jobs"),
            ("GET", Some(editor.as_str()), "/jobs/stats"),
            ("POST", Some(editor.as_str()), uri.as_str()),
        ] {
            let a = send(&s, method, path, token, Value::Null).await;
            assert_eq!(
                (a.status, a.body["code"].clone()),
                (403, json!("PERMISSION_DENIED")),
                "{path}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn the_list_filters_by_state_and_name_and_shows_the_details() {
    with_env(true, |env| async move {
        let (s, ids, admin) = jobs_as_admin(&env).await;
        let t = Some(admin.as_str());
        let all = send(&s, "GET", "/jobs", t, Value::Null).await;
        let count = all.body["count"]["matching"].clone();
        assert_eq!((all.status, count), (200, json!(4)));
        let failed = send(&s, "GET", "/jobs?state=failed", t, Value::Null).await;
        assert_eq!(failed.body["data"].as_array().map(Vec::len), Some(1));
        let job = &failed.body["data"][0];
        assert_eq!(job["id"], json!(ids.failed));
        assert_eq!(job["state"], "failed");
        assert_eq!(job["error"], "the mail server said no");
        assert_eq!(
            (job["name"].clone(), job["version"].clone()),
            (json!("demo.send"), json!(1))
        );
        assert_eq!(job["payload"]["to"], json!(ids.failed));
        assert_eq!(
            (job["attempts"].clone(), job["max_attempts"].clone()),
            (json!(3), json!(3))
        );
        let one = send(&s, "GET", &format!("/jobs/{}", ids.done), t, Value::Null).await;
        assert_eq!(one.body["data"]["state"], "done");
        let missing = send(&s, "GET", "/jobs/nope", t, Value::Null).await;
        assert_eq!(
            (missing.status, missing.body["code"].clone()),
            (404, json!("RESOURCE_NOT_FOUND"))
        );
        let stats = send(&s, "GET", "/jobs/stats", t, Value::Null).await;
        let d = &stats.body["data"];
        assert_eq!(
            (
                d["queued"].clone(),
                d["running"].clone(),
                d["failed"].clone()
            ),
            (json!(1), json!(1), json!(1))
        );
        assert_eq!(
            (d["done_24h"].clone(), d["failed_24h"].clone()),
            (json!(1), json!(1))
        );
        assert_eq!(d["failure_percent"], json!(50.0));
    })
    .await;
}

#[tokio::test]
async fn the_list_narrows_by_name_pages_and_refuses_an_unknown_state() {
    with_env(true, |env| async move {
        let (s, ids, admin) = jobs_as_admin(&env).await;
        let t = Some(admin.as_str());
        let by_name = send(
            &s,
            "GET",
            "/jobs?name=demo.send&state=queued",
            t,
            Value::Null,
        )
        .await;
        assert_eq!(by_name.body["data"][0]["id"], json!(ids.pending));
        let none = send(&s, "GET", "/jobs?name=other.job", t, Value::Null).await;
        assert_eq!(none.body["count"]["matching"], 0);
        let paged = send(&s, "GET", "/jobs?limit=2&page=2", t, Value::Null).await;
        assert_eq!(paged.body["data"].as_array().map(Vec::len), Some(2));
        // Issue #818: paging the jobs list never overflows or ignores a bad value. A `limit` of 0 or -1 gives the
        // default page, so a huge `page` is counted in pages of 25 and refused; an `offset` wins over `page` and is
        // refused when it is not a whole number or does not fit the database's signed 64-bit OFFSET.
        for query in [
            "state=sleeping",
            "page=9223372036854775807&limit=0",
            "page=9223372036854775807&limit=-1",
            "offset=abc",
            "page=abc",
            "offset=9223372036854775808&page=1&limit=10",
        ] {
            let bad = send(&s, "GET", &format!("/jobs?{query}"), t, Value::Null).await;
            assert_eq!(
                (bad.status, bad.body["code"].clone()),
                (400, json!("INVALID_QUERY_PARAMETER")),
                "{query}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn retry_and_cancel_act_on_the_right_states_and_are_logged() {
    with_env(true, |env| async move {
        let (s, ids, admin) = jobs_as_admin(&env).await;
        let retried = act(&s, &admin, &ids.failed, "retry").await;
        let data = &retried.body["data"];
        assert_eq!(
            (
                retried.status,
                data["state"].clone(),
                data["attempts"].clone()
            ),
            (200, json!("queued"), json!(0))
        );
        let cancelled = act(&s, &admin, &ids.pending, "cancel").await;
        assert_eq!(
            (cancelled.status, cancelled.body["data"]["state"].clone()),
            (200, json!("cancelled"))
        );
        assert_eq!(
            cancelled.body["data"]["error"],
            "Cancelled by an administrator"
        );
        let back = act(&s, &admin, &ids.pending, "retry").await;
        assert_eq!(back.body["data"]["state"], "queued");
        let log = send(
            &s,
            "GET",
            "/activity?collection=jobs",
            Some(&admin),
            Value::Null,
        )
        .await;
        let actions: Vec<&str> = log.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["action"].as_str())
            .collect();
        assert_eq!(actions, vec!["retry", "cancel", "retry"], "newest first");
    })
    .await;
}

#[tokio::test]
async fn a_job_in_the_wrong_state_is_refused_with_a_conflict_and_a_missing_one_is_not_found() {
    with_env(true, |env| async move {
        let (s, ids, admin) = jobs_as_admin(&env).await;
        let queued = act(&s, &admin, &ids.failed, "retry").await;
        assert_eq!(queued.status, 200);
        let again = act(&s, &admin, &ids.failed, "retry").await;
        assert_eq!(
            (again.status, again.body["code"].clone()),
            (409, json!("STATE_CONFLICT"))
        );
        assert!(again.body["detail"]
            .as_str()
            .is_some_and(|d| d.contains("queued")));
        for id in [&ids.running, &ids.done] {
            assert_eq!(
                act(&s, &admin, id, "cancel").await.status,
                409,
                "cancel {id}"
            );
            assert_eq!(act(&s, &admin, id, "retry").await.status, 409, "retry {id}");
        }
        assert_eq!(act(&s, &admin, "nope", "retry").await.status, 404);
        assert_eq!(act(&s, &admin, "nope", "cancel").await.status, 404);
    })
    .await;
}
