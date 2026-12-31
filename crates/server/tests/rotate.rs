//! Key rotation (issue #76; NIST SP 800-57 Part 1 Rev. 5 section 5.3; OWASP Cryptographic Storage
//! Cheat Sheet, "Key Lifetimes and Rotation"): data sealed with the old secret opens while the
//! old secret is in the keyring, `headla secret rotate` seals all of it again under the new one in
//! one transaction and logs it, and afterwards the new secret alone reads everything. A value that
//! cannot be opened stops the rotation and changes nothing.

mod common;

use headla::rotate::{audit_of, reseal_with};
use headla::secret::{given, keyring};
use headla_core::queue_name;
use headla_db::rotate_sealed;
use headla_secrets::{Keyring, SecretBox};
use headla_testkit::{with_env, Env};
use serde_json::json;

const OLD: &[u8] = b"an older secret that was replaced";
const NEW: &str = "integration-test-signing-key-0123456789";

async fn text(env: &Env, sql: &'static str) -> String {
    sqlx::query_scalar(sql)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// Seal a password, a two-factor secret, an outbox message and a queued message with `old`.
async fn seal_everything(env: &Env, old: &Keyring) {
    let seal = |purpose: &str, plain: &str| SecretBox::with_keys(old, purpose).seal(plain).unwrap();
    sqlx::query("UPDATE headla_settings SET smtp_password_enc = $1 WHERE id = 1")
        .bind(seal("smtp-password", "smtp-pw"))
        .execute(&env.db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE headla_users SET totp_secret_enc = $1 WHERE email = 'editor@example.com'")
        .bind(seal("totp-secret", "JBSWY3DPEHPK3PXP"))
        .execute(&env.db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO headla_auth_providers (id, client_id, client_secret_enc) VALUES ('google', 'c', $1)")
        .bind(seal("provider-secret", "client-secret"))
        .execute(&env.db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO headla_webhooks (id, name, url, events, secret_enc) VALUES ('w1', 'Site', 'https://example.com/hook', '{create}', $1)")
        .bind(seal("webhook-secret", "webhook-key"))
        .execute(&env.db.pool)
        .await
        .unwrap();
    let message = |vars: &str| json!({"to": "a@b.c", "template": "reset", "lang": "en", "sealed": seal("mail-jobs", vars)});
    sqlx::query(
        "INSERT INTO headla_outbox (id, kind, name, payload) VALUES ('m1', 'job', 'mail.send', $1)",
    )
    .bind(message("{\"link\":\"outbox\"}"))
    .execute(&env.db.pool)
    .await
    .unwrap();
    let envelope =
        json!({"name": "mail.send", "version": 1, "payload": message("{\"link\":\"queued\"}")});
    sqlx::query("INSERT INTO apalis.jobs (id, job_type, job) VALUES ('01ROTATE000000000000000000', $1, convert_to($2, 'UTF8'))")
        .bind(queue_name(Some(&env.schema)))
        .bind(envelope.to_string())
        .execute(&env.db.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn data_sealed_with_the_old_secret_is_read_with_the_new_one_alone_after_the_rotation() {
    with_env(true, |env| async move {
        // The way out that a start names (issue #1503): the old secret is the one the project made for itself and keeps in its database.
        let project = text(&env, "SELECT secret FROM headla_settings WHERE id = 1").await;
        assert!(project.len() >= 32, "the project made a secret");
        let old = keyring(None, &project);
        seal_everything(&env, &old).await;
        let given = given(Some(NEW), Some("project"), None, &|_| Err("no file".into())).unwrap();
        let ring = keyring(given, &project);
        // Before the rotation both secrets are in the keyring and everything opens.
        let smtp = text(&env, "SELECT smtp_password_enc FROM headla_settings WHERE id = 1").await;
        assert_eq!(SecretBox::with_keys(&ring, "smtp-password").open(&smtp).as_deref(), Ok("smtp-pw"));
        let queue = queue_name(Some(&env.schema));
        let done = rotate_sealed(&env.db, &queue, &reseal_with(&ring), audit_of(&ring)).await.unwrap();
        assert_eq!((done.smtp_password, done.two_factor, done.messages), (1, 1, 2));
        assert_eq!((done.provider_secrets, done.webhook_secrets), (1, 1));
        // The new secret alone reads all of it; the old one is not needed.
        let only_new = Keyring::single(NEW.as_bytes());
        let smtp = text(&env, "SELECT smtp_password_enc FROM headla_settings WHERE id = 1").await;
        assert_eq!(SecretBox::with_keys(&only_new, "smtp-password").open(&smtp).as_deref(), Ok("smtp-pw"));
        let totp = text(&env, "SELECT totp_secret_enc FROM headla_users WHERE email = 'editor@example.com'").await;
        assert_eq!(SecretBox::with_keys(&only_new, "totp-secret").open(&totp).as_deref(), Ok("JBSWY3DPEHPK3PXP"));
        let outbox = text(&env, "SELECT payload ->> 'sealed' FROM headla_outbox WHERE id = 'm1'").await;
        assert!(SecretBox::with_keys(&only_new, "mail-jobs").open(&outbox).is_ok_and(|v| v.contains("outbox")));
        let queued = text(&env, "SELECT convert_from(job, 'UTF8')::jsonb #>> '{payload,sealed}' FROM apalis.jobs WHERE id = '01ROTATE000000000000000000'").await;
        assert!(SecretBox::with_keys(&only_new, "mail-jobs").open(&queued).is_ok_and(|v| v.contains("queued")));
        let client = text(&env, "SELECT client_secret_enc FROM headla_auth_providers WHERE id = 'google'").await;
        assert_eq!(SecretBox::with_keys(&only_new, "provider-secret").open(&client).as_deref(), Ok("client-secret"));
        let hook = text(&env, "SELECT secret_enc FROM headla_webhooks WHERE id = 'w1'").await;
        assert_eq!(SecretBox::with_keys(&only_new, "webhook-secret").open(&hook).as_deref(), Ok("webhook-key"));
        assert!(SecretBox::with_keys(&old, "smtp-password").open(&smtp).is_err(), "nothing is left under the old key");
        // The rotation is in the activity list, with key ids and counts and no secret.
        let entry = text(&env, "SELECT after::text FROM headla_activity WHERE action = 'secret_rotated'").await;
        assert!(entry.contains(ring.current().id()) && entry.contains(ring.previous()[0].id()), "{entry}");
        assert!(entry.contains("\"messages\": 2") && !entry.contains("integration-test") && !entry.contains(&project), "{entry}");
        // A second run finds nothing to do.
        let again = rotate_sealed(&env.db, &queue, &reseal_with(&ring), audit_of(&ring)).await.unwrap();
        assert_eq!((again.smtp_password, again.two_factor, again.messages), (0, 0, 0));
        assert_eq!((again.provider_secrets, again.webhook_secrets), (0, 0));
    })
    .await;
}

/// What `headla secret rotate` prints on the schema of `env` with [`NEW`] as its only secret.
fn rotated_by_the_command(env: &Env) -> String {
    let files = std::env::temp_dir().join(format!("headla-rotate-{}", env.schema));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_headla"))
        .args(["secret", "rotate"])
        .env("DATABASE_URL", headla_testkit::database_url())
        .env("DB_SCHEMA", &env.schema)
        .env("HEADLA_SECRET", NEW)
        .env("HEADLA_DEMO", "1")
        .env_remove("HEADLA_SECRET_PREVIOUS")
        .env_remove("HEADLA_KEYRING_FILE")
        // Nothing listens on port 1: Headla starts without a cache.
        .env("REDIS_URL", "redis://127.0.0.1:1")
        .env("HEADLA_FILES_DIR", &files)
        .output()
        .expect("the headla binary runs");
    let _ = std::fs::remove_dir_all(&files);
    let warned = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{warned}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A rotation under the same secret moves values of an older version of the sealed format to the newest one; the command and the
/// activity entry say so (issue #1920). Closest existing test: the one above, which changes the key and never runs the command.
#[tokio::test]
async fn a_rotation_that_changes_only_the_version_says_so() {
    with_env(false, |env| async move {
        let keys = Keyring::single(NEW.as_bytes());
        let smtp = SecretBox::with_keys(&keys, "smtp-password");
        // `v1` has the cipher and the key of `v2` and names no key.
        let newest = format!("v2:{}:", keys.current().id());
        let old = smtp.seal("smtp-pw").unwrap().replacen(&newest, "v1:", 1);
        sqlx::query("UPDATE headla_settings SET smtp_password_enc = $1 WHERE id = 1")
            .bind(&old)
            .execute(&env.db.pool)
            .await
            .unwrap();
        let said = rotated_by_the_command(&env);
        assert!(said.contains("1 SMTP password") && said.contains("are in version v2 now"), "{said}");
        let now = text(&env, "SELECT smtp_password_enc FROM headla_settings WHERE id = 1").await;
        assert!(now.starts_with(&newest), "{now}");
        assert_eq!(smtp.open(&now).as_deref(), Ok("smtp-pw"));
        let entry = text(&env, "SELECT after ->> 'sealed_version' FROM headla_activity WHERE action = 'secret_rotated'").await;
        assert_eq!(entry, "v2");
        let again = rotated_by_the_command(&env);
        assert!(again.contains("0 SMTP password") && again.contains("nothing had to be sealed again"), "{again}");
        // The project is still empty: a rotation adds no demo content, whatever `HEADLA_DEMO` says.
        assert_eq!(text(&env, "SELECT count(*)::text FROM headla_users").await, "0");
    })
    .await;
}

#[tokio::test]
async fn a_value_that_cannot_be_opened_stops_the_rotation_and_changes_nothing() {
    with_env(true, |env| async move {
        seal_everything(&env, &Keyring::single(OLD)).await;
        // The two-factor secret of another person was sealed with a key that is lost.
        let lost = SecretBox::new(b"a key nobody has any more.......", "totp-secret")
            .seal("x")
            .unwrap();
        sqlx::query(
            "UPDATE headla_users SET totp_secret_enc = $1 WHERE email = 'author@example.com'",
        )
        .bind(&lost)
        .execute(&env.db.pool)
        .await
        .unwrap();
        let before = text(
            &env,
            "SELECT smtp_password_enc FROM headla_settings WHERE id = 1",
        )
        .await;
        let ring = Keyring::new(NEW.as_bytes(), &[OLD]);
        let queue = queue_name(Some(&env.schema));
        let failed = rotate_sealed(&env.db, &queue, &reseal_with(&ring), audit_of(&ring)).await;
        let why = failed.unwrap_err().to_string();
        assert!(
            why.contains("nothing was changed") || why.contains("Internal"),
            "{why}"
        );
        let after = text(
            &env,
            "SELECT smtp_password_enc FROM headla_settings WHERE id = 1",
        )
        .await;
        assert_eq!(
            before, after,
            "the SMTP password, sealed before the failure, is as it was"
        );
        let entries = text(
            &env,
            "SELECT count(*)::text FROM headla_activity WHERE action = 'secret_rotated'",
        )
        .await;
        assert_eq!(entries, "0", "no entry for a rotation that did not happen");
    })
    .await;
}
