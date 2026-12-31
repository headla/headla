//! Email through the real router and PostgreSQL: a reset request that tells nothing
//! about who has an account, a link that works once, an invitation, the test email
//! and the notice of a new device. Messages are jobs of the queue, delivered by a
//! worker with the log transport (no mail server).

mod common;

use common::links::{secret_in, with_mail};
use common::{access_token, login, mails, send, Answer, Services};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn set_password(s: &Services, secret: &str, password: &str) -> Answer {
    let body = json!({"token": secret, "password": password});
    send(s, "POST", "/auth/password/set", None, body).await
}

async fn forgot(s: &Services, email: &str) -> Answer {
    let body = json!({"email": email});
    send(s, "POST", "/auth/password/forgot", None, body).await
}

#[tokio::test]
async fn a_reset_request_answers_the_same_for_known_and_unknown_and_queues_only_for_a_known_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let known = forgot(&s, "editor@example.com").await;
        let unknown = forgot(&s, "nobody@example.com").await;
        assert_eq!(
            (known.status, &known.body),
            (unknown.status, &unknown.body),
            "the same status and body"
        );
        assert_eq!(known.status, 202);
        let message = known.body["data"]["message"].clone();
        assert_eq!(
            message,
            "If an account exists for that email, we've sent a reset link."
        );
        let queued = env.queued_mail().await;
        let want = ("Pending", "editor@example.com", "reset");
        let got: Vec<(&str, &str, &str)> = queued
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        assert_eq!(got, vec![want], "a job only for the known address");
        assert_eq!(
            forgot(&s, "").await.status,
            202,
            "an empty one tells nothing either"
        );
    })
    .await;
}

#[tokio::test]
async fn the_reset_link_works_once_and_the_old_password_stops() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let workers = env.mail_workers();
        assert_eq!(forgot(&s, "editor@example.com").await.status, 202);
        let sent = mails(&env, 1).await;
        let mail = sent.first().cloned().unwrap_or_default();
        assert!(
            mail.contains("To: editor@example.com")
                && mail.contains("Subject: Reset your Headla Demo password"),
            "{mail}"
        );
        assert!(
            mail.contains("http://127.0.0.1:8800/admin/set-password#token="),
            "{mail}"
        );
        let secret = secret_in(&mail);
        assert_eq!(secret.len(), 64, "a long random secret");
        // A weak password is refused without using the link up.
        assert_eq!(set_password(&s, &secret, "short").await.status, 400);
        assert_eq!(
            set_password(&s, &secret, "a better password 42")
                .await
                .status,
            204
        );
        let again = set_password(&s, &secret, "yet another one 43").await;
        assert_eq!(
            (again.status, again.body["code"].clone()),
            (401, json!("INVALID_TOKEN"))
        );
        let old = login(&s, "editor@example.com", EDITOR_PW).await.status;
        let new = login(&s, "editor@example.com", "a better password 42").await;
        assert_eq!((old, new.status), (401, 200));
        // The person is told the password changed.
        let all = mails(&env, 2).await;
        assert!(
            all.iter()
                .any(|m| m.contains("Your Headla Demo password was changed")),
            "{all:?}"
        );
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn an_invite_sends_a_link_and_the_person_chooses_their_own_password() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_mail(&env, "admin@example.com", ADMIN_PW).await;
        let body = json!({"email": "ivy@example.com", "first_name": "Ivy", "roles": ["editor"]});
        let made = send(&s, "POST", "/users/invite", Some(&admin), body).await;
        assert_eq!(made.status, 200, "{}", made.body);
        assert_eq!(made.body["data"]["status"], "invited");
        // Nobody can sign in before the link is used.
        assert_eq!(
            login(&s, "ivy@example.com", "whatever 12345").await.status,
            401
        );
        let mail = mails(&env, 1).await.first().cloned().unwrap_or_default();
        assert!(
            mail.contains("To: ivy@example.com") && mail.contains("Hello Ivy"),
            "{mail}"
        );
        assert!(mail.contains("expires in 60 minutes"), "{mail}");
        let secret = secret_in(&mail);
        assert_eq!(
            set_password(&s, &secret, "ivy picks this 77").await.status,
            204
        );
        assert_eq!(
            login(&s, "ivy@example.com", "ivy picks this 77")
                .await
                .status,
            200
        );
        let list = send(&s, "GET", "/users", Some(&admin), Value::Null).await;
        let status = list.body["data"]
            .as_array()
            .and_then(|l| l.iter().find(|u| u["email"] == "ivy@example.com"))
            .map(|u| u["status"].clone());
        assert_eq!(status, Some(json!("active")));
        workers.stop().await;
    })
    .await;
}

/// The closest test is `an_invite_sends_a_link_and_the_person_chooses_their_own_password`, which invites with the one role "editor"; it cannot show a
/// role that was not chosen, so this one chooses "author" and reads the roles the new person holds (issue #318).
#[tokio::test]
async fn an_invite_gives_exactly_the_roles_that_were_chosen() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_mail(&env, "admin@example.com", ADMIN_PW).await;
        // The answers name a role by its id; the invitation may name it by its key (issue #282).
        let author = send(&s, "GET", "/roles/author", Some(&admin), Value::Null).await;
        let author_id = author.body["data"]["id"].clone();
        for (email, roles, held) in [
            ("one@example.com", json!(["author"]), json!([author_id])),
            ("two@example.com", json!([]), json!([])),
        ] {
            let body = json!({"email": email, "first_name": "Ola", "roles": roles});
            let made = send(&s, "POST", "/users/invite", Some(&admin), body).await;
            assert_eq!(made.status, 200, "{}", made.body);
            assert_eq!(made.body["data"]["roles"], held, "{email}");
            let id = made.body["data"]["id"].as_str().unwrap_or("").to_string();
            let read = send(
                &s,
                "GET",
                &format!("/users/{id}"),
                Some(&admin),
                Value::Null,
            )
            .await;
            assert_eq!(read.body["data"]["roles"], held, "{email} read again");
        }
        let unknown = json!({"email": "three@example.com", "roles": ["no_such_role"]});
        let refused = send(&s, "POST", "/users/invite", Some(&admin), unknown).await;
        assert!(refused.status >= 400, "{}", refused.body);
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn an_invite_can_be_sent_again_until_it_is_accepted() {
    with_env(true, |env| async move {
        let (s, workers, admin) = with_mail(&env, "admin@example.com", ADMIN_PW).await;
        let body = json!({"email": "ivy@example.com", "roles": []});
        let made = send(&s, "POST", "/users/invite", Some(&admin), body).await;
        let id = made.body["data"]["id"].as_str().unwrap_or("").to_string();
        let first = secret_in(&mails(&env, 1).await.first().cloned().unwrap_or_default());
        let again = send(
            &s,
            "POST",
            &format!("/users/{id}/invite"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(again.status, 204);
        let all = mails(&env, 2).await;
        let second = secret_in(all.last().map(String::as_str).unwrap_or(""));
        assert_ne!(first, second);
        assert_eq!(
            set_password(&s, &first, "ivy picks this 77").await.status,
            401,
            "replaced"
        );
        // The link works only while the account has the address it was sent to (issue #1205), and a new address ends it for good
        // (issue #1294): with the old address back the person needs a new invite.
        for address in ["ivy.new@example.com", "ivy@example.com"] {
            let person = format!("/users/{id}");
            let body = json!({"email": address});
            let moved = send(&s, "PATCH", &person, Some(&admin), body).await;
            assert_eq!(moved.status, 200, "{}", moved.body);
            let used = set_password(&s, &second, "ivy picks this 77").await;
            assert_eq!(used.status, 401, "{address}: {}", used.body);
        }
        let invite = format!("/users/{id}/invite");
        let third = send(&s, "POST", &invite, Some(&admin), Value::Null).await;
        assert_eq!(third.status, 204, "{}", third.body);
        let all = mails(&env, 3).await;
        let third = secret_in(all.last().map(String::as_str).unwrap_or(""));
        let used = set_password(&s, &third, "ivy picks this 77").await;
        assert_eq!(used.status, 204, "{}", used.body);
        let late = send(
            &s,
            "POST",
            &format!("/users/{id}/invite"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(
            (late.status, late.body["code"].clone()),
            (409, json!("STATE_CONFLICT"))
        );
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn the_test_email_is_a_job_a_worker_sends_with_the_log_transport() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let denied = send(&s, "POST", "/settings/mail/test", Some(&editor), json!({})).await;
        assert_eq!(denied.status, 403);
        let queued = send(&s, "POST", "/settings/mail/test", Some(&admin), json!({})).await;
        assert_eq!(
            (queued.status, queued.body["data"]["to"].clone()),
            (202, json!("admin@example.com"))
        );
        assert_eq!(
            env.queued_mail().await.len(),
            1,
            "queued, not sent inside the request"
        );
        assert!(
            env.mails().is_empty(),
            "nothing is written until a worker runs"
        );
        let workers = env.mail_workers();
        let mail = mails(&env, 1).await.first().cloned().unwrap_or_default();
        assert!(
            mail.contains("To: admin@example.com")
                && mail.contains("Subject: Headla Demo: test email"),
            "{mail}"
        );
        let other = json!({"to": "someone@example.com"});
        let to_other = send(&s, "POST", "/settings/mail/test", Some(&admin), other).await;
        assert_eq!(to_other.status, 202);
        let bad = send(
            &s,
            "POST",
            "/settings/mail/test",
            Some(&admin),
            json!({"to": "nope"}),
        )
        .await;
        assert_eq!(bad.status, 400);
        workers.stop().await;
    })
    .await;
}
