//! Two-factor sign-in after a provider (issue #127; ASVS 5.0.0 V6.3 and V6.8) and the care of a provider's settings: an account that
//! requires a second factor still asks for the code after a provider sign-in, unless the administrator trusts the provider's own
//! multi-factor sign-in; the client secret is sealed, never answered and never in a log; only an administrator changes providers.

mod common;

use common::providers::{
    access_of, count, enable, landed, link_editor, rig, sign_in, verify, waiting, Rig,
};
use common::{next_code, send, token, turn_on, Answer};
use headla_testkit::provider_server::Person;
use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};

async fn pending(rig: &Rig, body: Value) -> Answer {
    send(&rig.s, "POST", "/auth/pending", None, body).await
}

#[tokio::test]
async fn a_provider_sign_in_still_asks_for_the_second_factor() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, ticket) = waiting(&rig).await;
        let wrong = pending(&rig, json!({"ticket": ticket, "otp": "000000"})).await;
        assert_eq!(wrong.status, 401, "{}", wrong.body);
        let none = pending(&rig, json!({"ticket": ticket})).await;
        assert_eq!(none.status, 401, "{}", none.body);
        let made_up = pending(&rig, json!({"ticket": "nope", "otp": "123456"})).await;
        assert_eq!(made_up.status, 401, "{}", made_up.body);
        let code = next_code(&env, &secret).await;
        let right = pending(&rig, json!({"ticket": ticket, "otp": code})).await;
        assert_eq!(right.status, 200, "{}", right.body);
        assert!(right.body["data"]["access_token"].as_str().is_some());
        let again = pending(&rig, json!({"ticket": ticket, "otp": code})).await;
        assert_eq!(again.status, 401, "a ticket is used once");
        // Another account of the provider, which the verified address links: the link waits for the code too (issue #1326).
        verify(&env, "editor@example.com").await;
        rig.idp.sign_in_as(Person::new("g|2", "editor@example.com"));
        let waits = common::providers::ticket(&sign_in(&rig, "google").await, "pending");
        let linked = "SELECT count(last_used) FROM headla_identities WHERE subject LIKE '%|g|2'";
        let all = "SELECT count(*) FROM headla_identities";
        assert_eq!(count(&env, all).await, 1, "before the code");
        let code = next_code(&env, &secret).await;
        let right = pending(&rig, json!({"ticket": waits, "otp": code})).await;
        assert_eq!(right.status, 200, "{}", right.body);
        assert_eq!(count(&env, linked).await, 1, "linked and used");
        // What a waiting sign-in stands on is looked at again with its code: the link, then the account (issue #1452).
        let logins = "SELECT count(*) FROM headla_activity WHERE action = 'login'";
        let before = count(&env, logins).await;
        for change in [
            "DELETE FROM headla_identities WHERE subject LIKE '%|g|2'",
            "UPDATE headla_users SET status = 'suspended' WHERE email = 'editor@example.com'",
        ] {
            let waits = common::providers::ticket(&sign_in(&rig, "google").await, "pending");
            sqlx::query(change).execute(&env.db.pool).await.unwrap();
            let code = next_code(&env, &secret).await;
            let gone = pending(&rig, json!({"ticket": waits, "otp": code})).await;
            assert_eq!(gone.status, 401, "{change}: {}", gone.body);
            assert_eq!(common::code(&gone), json!("INVALID_TOKEN"), "{change}");
            assert_eq!(count(&env, all).await, 1, "{change}: nothing is linked");
        }
        assert_eq!(count(&env, logins).await, before, "no login is recorded");
    })
    .await;
}

#[tokio::test]
async fn the_activity_names_the_provider_and_the_factor_never_the_code() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, ticket) = waiting(&rig).await;
        let code = next_code(&env, &secret).await;
        pending(&rig, json!({"ticket": ticket, "otp": code})).await;
        let sql = "SELECT after::text FROM headla_activity WHERE action = 'login' ORDER BY id";
        let stored: Vec<String> = sqlx::query_scalar(sql)
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
        assert!(
            stored.iter().any(|t| t.contains("google+totp")),
            "{stored:?}"
        );
        assert!(stored.iter().all(|t| !t.contains(&code)), "{stored:?}");
    })
    .await;
}

#[tokio::test]
async fn the_providers_own_multi_factor_counts_only_when_the_administrator_trusts_it() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", json!({})).await;
        let mut access = link_editor(&rig, "google", "g-2").await;
        turn_on(&rig.s, &mut access).await;
        let mut person = Person::new("g-2", "other@example.com");
        person.amr = vec!["pwd".into(), "mfa".into()];
        rig.idp.sign_in_as(person);
        let untrusted = sign_in(&rig, "google").await;
        assert!(
            landed(&untrusted).starts_with("/admin/#pending="),
            "not trusted: the code is asked"
        );
        enable(&rig, "google", json!({"trust_mfa": true})).await;
        let trusted = sign_in(&rig, "google").await;
        assert_eq!(landed(&trusted), "/admin/");
        assert!(access_of(&rig, &trusted).await.is_some());
        // Trusted, but this person did not use multi-factor at the provider: still asked.
        rig.idp.sign_in_as(Person::new("g-2", "other@example.com"));
        assert!(landed(&sign_in(&rig, "google").await).starts_with("/admin/#pending="));
    })
    .await;
}

#[tokio::test]
async fn the_client_secret_is_sealed_and_never_answered() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let more = json!({"client_secret": "very-secret-value"});
        let saved = enable(&rig, "google", more).await;
        assert_eq!(saved.status, 200, "{}", saved.body);
        assert_eq!(saved.body["data"]["secret_saved"], true);
        let admin = Some(rig.admin.as_str());
        let all = send(&rig.s, "GET", "/auth/providers", admin, Value::Null).await;
        assert_eq!(all.status, 200, "{}", all.body);
        let text = format!("{}{}", saved.body, all.body);
        assert!(
            !text.contains("very-secret-value") && !text.contains("client_secret\""),
            "{text}"
        );
        let ids: Vec<&str> = all.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["id"].as_str())
            .collect();
        assert_eq!(ids, ["google", "microsoft", "github", "oidc"]);
        let sql = "SELECT client_secret_enc FROM headla_auth_providers";
        let stored: Vec<Option<String>> = sqlx::query_scalar(sql)
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
        assert!(stored
            .iter()
            .flatten()
            .all(|s| !s.contains("very-secret-value")));
        // Left out, the secret stays; a provider cannot be turned on without one.
        let kept = send(
            &rig.s,
            "PUT",
            "/auth/providers/google",
            admin,
            json!({"trust_mfa": true}),
        )
        .await;
        assert_eq!(kept.body["data"]["secret_saved"], true);
        let on = json!({"enabled": true});
        let empty = send(&rig.s, "PUT", "/auth/providers/oidc", admin, on).await;
        assert_eq!(empty.status, 400, "{}", empty.body);
    })
    .await;
}

#[tokio::test]
async fn only_administrators_change_providers_and_no_superuser_role_is_given_at_sign_up() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let editor = token(&rig.s, "editor@example.com", EDITOR_PW).await;
        for (verb, uri) in [
            ("GET", "/auth/providers"),
            ("PUT", "/auth/providers/google"),
        ] {
            let a = send(&rig.s, verb, uri, Some(&editor), json!({"enabled": false})).await;
            assert_eq!(a.status, 403, "{verb} {uri}: {}", a.body);
            let anon = send(&rig.s, verb, uri, None, json!({"enabled": false})).await;
            assert_eq!(anon.status, 403, "{verb} {uri}: no one signed in");
        }
        let admin = Some(rig.admin.as_str());
        let nobody = send(&rig.s, "PUT", "/auth/providers/nothing", admin, json!({})).await;
        assert_eq!(nobody.status, 404);
        let body = json!({"signup_enabled": true, "signup_role": "administrator"});
        let role = send(&rig.s, "PUT", "/auth/providers/google", admin, body).await;
        assert_eq!(role.status, 400, "a superuser role: {}", role.body);
    })
    .await;
}

/// Review of issue #412: a ticket that waits for the code does not get past an account lock. The right code is refused with the
/// answer of a locked sign-in, and wrong codes while it is locked do not count again.
#[tokio::test]
async fn a_locked_account_cannot_finish_a_provider_sign_in_with_its_code() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, ticket) = waiting(&rig).await;
        sqlx::query("UPDATE headla_users SET locked_until = now() + interval '15 minutes' WHERE email = 'editor@example.com'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let wrong = pending(&rig, json!({"ticket": ticket, "otp": "000000"})).await;
        assert_eq!(common::code(&wrong), json!("INVALID_CREDENTIALS"), "{}", wrong.body);
        let code = next_code(&env, &secret).await;
        let right = pending(&rig, json!({"ticket": ticket, "otp": code})).await;
        assert_eq!(right.status, 401, "{}", right.body);
        assert_eq!(common::code(&right), json!("INVALID_CREDENTIALS"));
        let failed: i32 =
            sqlx::query_scalar("SELECT failed_sign_ins FROM headla_users WHERE email = 'editor@example.com'")
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        assert_eq!(failed, 0, "codes are not counted while the account is locked");
    })
    .await;
}
