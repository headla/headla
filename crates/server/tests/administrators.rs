//! The administrators of a project (issue #508), through the real router and PostgreSQL: only the built-in
//! Administrator role is a superuser, no field of the API sets that, and the last active administrator cannot be
//! deleted, taken out of the role, suspended or deactivated, also by two requests at once. Closest existing test: `two_factor_roles.rs`, which
//! changes a role through the router too; it is about the second factor, so these rules get a file of their own.

mod common;

use common::{code, refresh, send, sign_in, token, Answer, Services};
use headla_testkit::wait::overlapping;
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const SECOND: &str = "second-admin@example.com";
const SECOND_PW: &str = "a second administrator 8841";

/// The answer is a refusal of the last administrator: 409, with a sentence that says why.
fn refused_as_last(r: &Answer, what: &str) {
    assert_eq!(
        (r.status, code(r)),
        (409, json!("STATE_CONFLICT")),
        "{what}: {}",
        r.body
    );
    let detail = r.body["detail"].as_str().unwrap_or_default();
    assert!(
        detail.contains("administrator"),
        "{what}: the reason names the administrator: {detail}"
    );
}

/// A refusal of the last administrator that names the field of the refused change: the status for a new status, the roles
/// for a role taken away, none for a removed person.
fn refused_at_field(r: &Answer, what: &str) {
    refused_as_last(r, what);
    let want = match what {
        "suspended" | "archived" | "draft" => json!("status"),
        "taken out of the role" => json!("roles"),
        _ => Value::Null,
    };
    assert_eq!(r.body["errors"][0]["field"], want, "{what}: {}", r.body);
}

/// The id of the person behind `token`.
async fn my_id(s: &Services, token: &str) -> String {
    let me = send(s, "GET", "/users/me", Some(token), Value::Null).await;
    me.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// One change of a role that is refused: the method, the path, the body, the status and what it would have done.
type Refused<'a> = (&'a str, &'a str, Value, u16, &'a str);

/// The changes that would make the role `staff` a superuser, or the Administrator role something else.
fn role_changes(staff: &str) -> Vec<Refused<'_>> {
    let admin = "/roles/administrator";
    vec![
        (
            "PATCH",
            staff,
            json!({"is_superuser": true}),
            400,
            "a role made a superuser",
        ),
        (
            "PATCH",
            admin,
            json!({"is_superuser": false}),
            400,
            "the Administrator role made plain",
        ),
        (
            "PATCH",
            staff,
            json!({"key": "administrator"}),
            409,
            "a role in its place",
        ),
        (
            "PATCH",
            admin,
            json!({"key": "boss"}),
            400,
            "the Administrator role rekeyed",
        ),
        (
            "DELETE",
            admin,
            Value::Null,
            400,
            "the Administrator role deleted",
        ),
    ]
}

#[tokio::test]
async fn superuser_is_not_a_setting_of_a_role() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let root = json!({"name": "Root", "is_superuser": true});
        let r = send(&s, "POST", "/roles", Some(&admin), root).await;
        assert_eq!(r.status, 400, "a new role can't be a superuser: {}", r.body);
        let named = json!({"name": "Root", "is_superuser": null});
        let r = send(&s, "POST", "/roles", Some(&admin), named).await;
        assert_eq!(
            r.status, 400,
            "the field is refused even as null: {}",
            r.body
        );
        let r = send(&s, "POST", "/roles", Some(&admin), json!({"name": "Staff"})).await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.body["data"]["is_superuser"], false);
        let id = r.body["data"]["id"].as_str().unwrap_or_default();
        let staff = format!("/roles/{id}");
        for (method, path, body, status, what) in role_changes(&staff) {
            let r = send(&s, method, path, Some(&admin), body).await;
            assert_eq!(r.status, status, "{what}: {}", r.body);
        }
        let r = send(&s, "GET", "/roles/administrator", Some(&admin), Value::Null).await;
        assert_eq!(r.body["data"]["is_superuser"], true, "{}", r.body);
        old_switch_is_cleared_at_start(&env, &s, &staff).await;
    })
    .await;
}

/// A role made a superuser by the old switch (planted here in the database, as a project of an earlier build has it)
/// is a plain role again once Headla starts on that project: the built-in role setup clears it, and the Administrator
/// role stays the one superuser.
async fn old_switch_is_cleared_at_start(env: &headla_testkit::Env, s: &Services, staff: &str) {
    let id = staff.trim_start_matches("/roles/");
    let editor = sign_in(s, "editor@example.com", EDITOR_PW, "curl/8").await;
    sqlx::query("UPDATE headla_roles SET is_superuser = true WHERE id = $1 OR key = 'editor'")
        .bind(id)
        .execute(&env.db.pool)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    let started = headla_testkit::Env::in_schema(env.schema.clone(), false)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    let superusers: Vec<Option<String>> =
        sqlx::query_scalar("SELECT key FROM headla_roles WHERE is_superuser ORDER BY key")
            .fetch_all(&started.db.pool)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
    // Issue #747: the editor joined the Administrator role at the start, so the session from before it ends.
    let refused = refresh(&Arc::new(started.offline_services()), &editor.refresh).await;
    started.db.pool.close().await;
    assert_eq!(superusers, vec![Some("administrator".to_string())]);
    assert_eq!(
        (refused.status, code(&refused)),
        (401, json!("INVALID_TOKEN"))
    );
}

/// Each change that would leave no active administrator, on `id`; `expect` checks each answer.
async fn every_removal(s: &Services, admin: &str, id: &str, expect: fn(&Answer, &str)) {
    let path = format!("/users/{id}");
    for status in ["suspended", "archived", "draft"] {
        let r = send(s, "PATCH", &path, Some(admin), json!({ "status": status })).await;
        expect(&r, status);
        send(s, "PATCH", &path, Some(admin), json!({"status": "active"})).await;
    }
    let out = json!({"roles": ["editor"]});
    let r = send(s, "PATCH", &path, Some(admin), out).await;
    expect(&r, "taken out of the role");
    let back = json!({"roles": ["administrator"]});
    send(s, "PATCH", &path, Some(admin), back).await;
}

fn worked(r: &Answer, what: &str) {
    assert_eq!(r.status, 200, "{what}: {}", r.body);
}

#[tokio::test]
async fn the_last_administrator_stays_and_a_second_one_can_go() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let id = my_id(&s, &admin).await;
        every_removal(&s, &admin, &id, refused_at_field).await;
        let r = send(
            &s,
            "DELETE",
            &format!("/users/{id}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        refused_at_field(&r, "deleted");

        let new = json!({"email": SECOND, "password": SECOND_PW, "roles": ["administrator"]});
        let r = send(&s, "POST", "/users", Some(&admin), new).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let second = token(&s, SECOND, SECOND_PW).await;
        let second_id = my_id(&s, &second).await;
        every_removal(&s, &admin, &second_id, worked).await;
        let r = send(
            &s,
            "DELETE",
            &format!("/users/{second_id}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(r.status, 204, "{}", r.body);
    })
    .await;
}

/// Is the person `id` an active administrator now? (A removed person reads as no.)
async fn still_active(s: &Services, admin: &str, id: &str) -> bool {
    let r = send(s, "GET", &format!("/users/{id}"), Some(admin), Value::Null).await;
    r.status == 200 && r.body["data"]["status"] == "active"
}

/// A person who manages users but is not an administrator: they may not take an administrator away (issue #1093), and what they may
/// read does not change when one goes; returns their token.
async fn user_manager(s: &Services, admin: &str) -> String {
    let r = send(s, "POST", "/roles", Some(admin), json!({"name": "People"})).await;
    let role = r.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    for privilege in ["select", "update", "delete"] {
        let grant = json!({"role": role, "collection": "headla:users", "privilege": privilege});
        let r = send(s, "POST", "/permissions", Some(admin), grant).await;
        assert!(r.status < 300, "{privilege}: {}", r.body);
    }
    let (email, pw) = ("people@example.com", "a manager of people 5521");
    let new = json!({"email": email, "password": pw, "roles": [role]});
    let r = send(s, "POST", "/users", Some(admin), new).await;
    assert_eq!(r.status, 200, "{}", r.body);
    token(s, email, pw).await
}

/// `who` suspends `first` and deletes `second` at the same moment: the two requests overlap from start to commit,
/// each waiting until the other one has read (issue #609).
async fn at_once(
    pool: &sqlx::PgPool,
    s: &Services,
    who: &str,
    (first, second): (&str, &str),
) -> (Answer, Answer) {
    let (to_first, to_second) = (format!("/users/{first}"), format!("/users/{second}"));
    let suspended = json!({"status": "suspended"});
    overlapping(
        pool,
        &[first, second],
        send(s, "PATCH", &to_first, Some(who), suspended),
        send(s, "DELETE", &to_second, Some(who), Value::Null),
    )
    .await
}

#[tokio::test]
async fn two_removals_at_once_leave_one_administrator() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let first = my_id(&s, &admin).await;
        let new = json!({"email": SECOND, "password": SECOND_PW, "roles": ["administrator"]});
        let r = send(&s, "POST", "/users", Some(&admin), new).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let second = my_id(&s, &token(&s, SECOND, SECOND_PW).await).await;
        let manager = user_manager(&s, &admin).await;
        // The right to change people is not enough to take an administrator away; the refusal says why (#1093), also for a weak password (#1129) or an unknown role (#1232).
        let (path, why) = (
            format!("/users/{second}"),
            "Only an administrator can change",
        );
        for (method, body) in [
            ("PATCH", json!({"status": "draft"})),
            ("PATCH", json!({"password": "short"})),
            ("PATCH", json!({"roles": ["nobody"]})),
            ("DELETE", json!(null)),
        ] {
            let r = send(&s, method, &path, Some(&manager), body).await;
            let detail = r.body["detail"].as_str().unwrap_or_default();
            assert!(r.status == 403 && detail.starts_with(why), "{}", r.body);
        }
        // An administrator takes both away at once (both requests are let in before either is done): one of the two may go, never both.
        let (a, b) = at_once(&env.db.pool, &s, &admin, (&first, &second)).await;
        let passed = [a.status, b.status].iter().filter(|c| **c < 300).count();
        assert_eq!(
            passed, 1,
            "one removal passes: {} {} / {} {}",
            a.status, a.body, b.status, b.body
        );
        refused_as_last(if a.status < 300 { &b } else { &a }, "the other removal");
        let mut left = 0;
        for id in [&first, &second] {
            left += usize::from(still_active(&s, &manager, id).await);
        }
        assert_eq!(left, 1, "one active administrator is left");
    })
    .await;
}
