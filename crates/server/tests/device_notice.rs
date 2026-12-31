//! The new-sign-in notice is written with the device row, in one transaction (issue #118;
//! microservices.io, "Pattern: Transactional outbox": "The command must atomically update the
//! database and send messages in order to avoid data inconsistencies and bugs"; OWASP
//! Authentication Cheat Sheet, notice of a sign-in from a new device). When the second step fails,
//! no device is recorded, so the next sign-in from that browser is still a new one and the person
//! is told then; when it works, the device and the notice exist together.

use headla_core::{ApiResult, Attachments, PendingJob};
use headla_db::DeviceSeen;
use headla_jobs::Job;
use headla_testkit::{with_env, Env};
use serde_json::json;

fn notice(id: &str) -> Attachments {
    Attachments {
        jobs: vec![PendingJob {
            id: id.into(),
            name: "test.new_sign_in".into(),
            version: 1,
            payload: json!({"to": "ann@example.com"}),
            max_attempts: 3,
        }],
        ..Default::default()
    }
}

async fn count(env: &Env, sql: &'static str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

async fn devices(env: &Env, user: &str) -> i64 {
    count(
        env,
        "SELECT count(*) FROM headla_devices WHERE user_id = $1",
        user,
    )
    .await
}

async fn notices(env: &Env, id: &str) -> i64 {
    count(env, "SELECT count(*) FROM headla_outbox WHERE id = $1", id).await
}

async fn the_user(env: &Env) -> String {
    sqlx::query_scalar("SELECT id FROM headla_users WHERE email = 'admin@example.com'")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// A sign-in from the browser `fp`, with `notice` for the person if it is a new one.
async fn seen(env: &Env, user: &str, fp: &str, n: Attachments) -> ApiResult<DeviceSeen> {
    env.repos.devices.seen(user, fp, "Browser", &n).await
}

/// How many devices the person has and how many outbox rows the notice `id` has.
async fn state(env: &Env, user: &str, id: &str) -> (i64, i64) {
    (devices(env, user).await, notices(env, id).await)
}

#[tokio::test]
async fn a_failing_notice_leaves_no_device_so_the_next_sign_in_is_still_new_and_told() {
    with_env(true, |env| async move {
        let user = the_user(&env).await;
        let before = devices(&env, &user).await;
        // The first browser: recorded, nothing to report, and the notice is not stored.
        let first = seen(&env, &user, "fp-1", notice("n-first")).await;
        assert_eq!(first.unwrap(), DeviceSeen::First);
        assert_eq!(state(&env, &user, "n-first").await, (before + 1, 0));

        // A second browser, but the outbox row cannot be written (its id is taken): the whole
        // step fails and the device row is not kept.
        let taken = notice("n-taken").jobs.remove(0);
        env.repos.outbox.add(vec![taken]).await.unwrap();
        assert!(seen(&env, &user, "fp-2", notice("n-taken")).await.is_err());
        let kept = devices(&env, &user).await;
        assert_eq!(kept, before + 1, "no device without its notice");

        // The same browser signs in again: still a new one, and now the notice is stored with it.
        let again = seen(&env, &user, "fp-2", notice("n-second")).await;
        assert_eq!(again.unwrap(), DeviceSeen::New);
        assert_eq!(state(&env, &user, "n-second").await, (before + 2, 1));

        // Known: nothing is stored again, whatever the notice is.
        let known = seen(&env, &user, "fp-2", notice("n-again")).await;
        assert_eq!(known.unwrap(), DeviceSeen::Known);
        assert_eq!(notices(&env, "n-again").await, 0);
    })
    .await;
}

#[tokio::test]
async fn a_sign_in_from_a_second_browser_stores_the_device_and_the_notice_together() {
    with_env(true, |env| async move {
        let services = env.offline_services();
        let login = |agent: &'static str| {
            let services = &services;
            async move {
                services
                    .auth
                    .login(
                        "admin@example.com",
                        headla_testkit::ADMIN_PW,
                        headla_services::Origin {
                            ip: Some("203.0.113.9".into()),
                            request: None,
                            user_agent: Some(agent.into()),
                        },
                    )
                    .await
                    .map(|_| ())
            }
        };
        let rows = |name: &'static str| {
            let pool = env.db.pool.clone();
            async move {
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM headla_outbox WHERE name = $1")
                    .bind(name)
                    .fetch_one(&pool)
                    .await
                    .unwrap()
            }
        };
        let name = headla_mail::SendMail::NAME;
        let start = rows(name).await;
        // Issue #109: an email says when, in the project's default zone, with the offset of that moment.
        sqlx::query("UPDATE headla_settings SET default_time_zone = 'Asia/Yangon' WHERE id = 1")
            .execute(&env.db.pool)
            .await
            .unwrap();
        login("Firefox/130").await.unwrap();
        login("Safari/17").await.unwrap();
        login("Safari/17").await.unwrap();
        assert_eq!(
            rows(name).await - start,
            1,
            "one browser was new, and one notice was stored for it"
        );
        let when = newest_notice(&env, name).await;
        assert!(when.contains(" UTC+06:30 (Asia/Yangon)"), "{when}");
        // Issue #1001: a person who chose a zone reads the moment in it, not in the project's.
        sqlx::query(
            "INSERT INTO headla_user_preferences (user_id, time_zone) VALUES ($1, 'Pacific/Kiritimati')
             ON CONFLICT (user_id) DO UPDATE SET time_zone = EXCLUDED.time_zone",
        )
        .bind(the_user(&env).await)
        .execute(&env.db.pool)
        .await
        .unwrap();
        login("Chrome/129").await.unwrap();
        let when = newest_notice(&env, name).await;
        assert!(when.contains(" UTC+14:00 (Pacific/Kiritimati)"), "{when}");
    })
    .await;
}

/// The variables of the newest stored message of the job `name`, opened as the mailer opens them (they are sealed at rest).
async fn newest_notice(env: &Env, name: &str) -> String {
    let sealed: String = sqlx::query_scalar(
        "SELECT payload->>'sealed' FROM headla_outbox WHERE name = $1 ORDER BY created DESC LIMIT 1",
    )
    .bind(name)
    .fetch_one(&env.db.pool)
    .await
    .unwrap();
    headla_secrets::SecretBox::new(headla_testkit::SECRET, "mail-jobs")
        .open(&sealed)
        .unwrap()
}
