//! One account, many ways to sign in (issue #127; OWASP ASVS 5.0.0 V10 and V6): linking by a verified email (never by an unverified
//! one), linking and unlinking from the profile after proving who the person is, adding a password to an account a provider made, and
//! the refusal to remove the last way to sign in. Every link and unlink is a security event and the person gets an email.

mod common;

use common::providers::{
    access_of, come_back, count, enable, identities, landed, link_editor, rig, set_cookie, sign_in,
    verify, FLOW, REFRESH,
};
use common::{send, token};
use headla_testkit::provider_server::Person;
use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};

const OPEN: fn() -> Value = || json!({"signup_enabled": true, "signup_role": "editor"});

#[tokio::test]
async fn a_verified_address_links_only_when_the_account_address_is_verified_too() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", json!({})).await;
        // An administrator is never linked by the address, however well it is verified (issue #1850).
        verify(&env, "admin@example.com").await;
        rig.idp.sign_in_as(Person::new("g-0", "admin@example.com"));
        let administrator = sign_in(&rig, "google").await;
        assert_eq!(landed(&administrator), "/admin/?sign_in_error=refused");
        assert!(set_cookie(&administrator, REFRESH).is_none());
        rig.idp.sign_in_as(Person::new("g-1", "editor@example.com"));
        let refused = sign_in(&rig, "google").await;
        assert_eq!(landed(&refused), "/admin/?sign_in_error=refused");
        assert!(set_cookie(&refused, REFRESH).is_none());
        assert_eq!(
            count(&env, "SELECT count(*) FROM headla_identities").await,
            0
        );
        verify(&env, "editor@example.com").await;
        let linked = sign_in(&rig, "google").await;
        assert_eq!(landed(&linked), "/admin/");
        let access = access_of(&rig, &linked).await.unwrap();
        let me = send(
            &rig.s,
            "GET",
            "/users/me?fields=email",
            Some(&access),
            Value::Null,
        )
        .await;
        assert_eq!(me.body["data"]["email"], "editor@example.com");
        assert_eq!(
            count(&env, "SELECT count(*) FROM headla_identities").await,
            1
        );
        let mails = env.queued_mail().await;
        assert!(
            mails
                .iter()
                .any(|m| m.1 == "editor@example.com" && m.2 == "sign_in_method_changed"),
            "{mails:?}"
        );
        assert_eq!(
            count(
                &env,
                "SELECT count(*) FROM headla_activity WHERE action = 'identity_linked'"
            )
            .await,
            1
        );
    })
    .await;
}

#[tokio::test]
async fn an_unverified_address_never_links_not_even_to_a_verified_account() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        enable(&rig, "github", OPEN()).await;
        // Not an administrator: the account of one is refused whatever the provider says.
        verify(&env, "editor@example.com").await;
        let mut person = Person::new("g-2", "editor@example.com");
        person.email_verified = false;
        rig.idp.sign_in_as(person.clone());
        for id in ["google", "github"] {
            let a = sign_in(&rig, id).await;
            assert_eq!(landed(&a), "/admin/?sign_in_error=refused", "{id}");
            assert!(set_cookie(&a, REFRESH).is_none());
        }
        assert_eq!(
            count(&env, "SELECT count(*) FROM headla_identities").await,
            0,
            "no link, no new account"
        );
        assert_eq!(
            count(
                &env,
                "SELECT count(*) FROM headla_users WHERE email = 'editor@example.com'"
            )
            .await,
            1
        );
    })
    .await;
}

#[tokio::test]
async fn a_person_links_and_unlinks_a_provider_after_proving_who_they_are() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", json!({})).await;
        let access = link_editor(&rig, "google", "g-3").await;
        let list = identities(&rig, &access).await;
        assert_eq!(list["has_password"], true);
        assert_eq!(list["providers"][0]["provider"], "google");
        assert_eq!(list["providers"][0]["label"], "Google");
        // The provider now signs the person in to the same account, whatever email it has.
        let back = sign_in(&rig, "google").await;
        let me = send(&rig.s, "GET", "/users/me?fields=email", access_of(&rig, &back).await.as_deref(), Value::Null).await;
        assert_eq!(me.body["data"]["email"], "editor@example.com");
        // Without the password (or a wrong one) nothing is linked or unlinked.
        let id = list["providers"][0]["id"].as_i64().unwrap();
        for body in [json!({}), json!({"password": "not it"})] {
            let a = send(&rig.s, "POST", &format!("/auth/identities/{id}/unlink"), Some(&access), body.clone()).await;
            assert!(a.status == 400 || a.status == 401 || a.status == 403, "{} {}", a.status, a.body);
            let l = send(&rig.s, "POST", "/auth/identities/link", Some(&access), json!({"provider": "google", "password": body["password"]})).await;
            assert_ne!(l.status, 200, "{}", l.body);
        }
        let gone = send(&rig.s, "POST", &format!("/auth/identities/{id}/unlink"), Some(&access), json!({"password": EDITOR_PW})).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
        assert_eq!(identities(&rig, &access).await["providers"], json!([]));
        let mails = env.queued_mail().await;
        let told = mails.iter().filter(|m| m.2 == "sign_in_method_changed").count();
        assert_eq!(told, 2, "one email for the link, one for the unlink: {mails:?}");
        let events = count(&env, "SELECT count(*) FROM headla_activity WHERE action IN ('identity_linked', 'identity_unlinked')").await;
        assert_eq!(events, 2);
    })
    .await;
}

#[tokio::test]
async fn a_provider_account_that_belongs_to_another_account_cannot_be_linked() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        enable(&rig, "google", OPEN()).await;
        rig.idp.sign_in_as(Person::new("g-4", "first@example.com"));
        assert_eq!(landed(&sign_in(&rig, "google").await), "/admin/");
        let access = token(&rig.s, "editor@example.com", EDITOR_PW).await;
        let body = json!({"provider": "google", "password": EDITOR_PW});
        let start = send(&rig.s, "POST", "/auth/identities/link", Some(&access), body).await;
        let binding = set_cookie(&start, FLOW).unwrap();
        let callback = rig
            .idp
            .approve(start.body["data"]["redirect"].as_str().unwrap())
            .unwrap();
        let back = come_back(&rig, &callback, Some(&binding)).await;
        assert_eq!(landed(&back), "/admin/?sign_in_error=refused");
        assert_eq!(
            count(&env, "SELECT count(*) FROM headla_identities").await,
            1
        );
    })
    .await;
}

/// ASVS 5.0.0 V6.8.1: two providers that send the same issuer and subject are two people. The closest test is
/// `a_provider_account_that_belongs_to_another_account_cannot_be_linked`; it cannot be extended, because it links within one provider
/// and is about the refusal.
#[tokio::test]
async fn the_same_subject_at_two_providers_is_two_accounts() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        for (provider, email) in [("google", "one@example.com"), ("github", "two@example.com")] {
            assert_eq!(enable(&rig, provider, OPEN()).await.status, 200);
            // The second time around the account is found by the identity, not made.
            for _ in 0..2 {
                rig.idp.sign_in_as(Person::new("4242", email));
                let access = access_of(&rig, &sign_in(&rig, provider).await).await;
                let me = send(
                    &rig.s,
                    "GET",
                    "/users/me?fields=email",
                    access.as_deref(),
                    Value::Null,
                )
                .await;
                assert_eq!(me.body["data"]["email"], email, "{provider}: {}", me.body);
            }
        }
        let subjects = "SELECT count(DISTINCT subject) FROM headla_identities";
        assert_eq!(count(&env, subjects).await, 1, "both sent the same");
        let owners = "SELECT count(DISTINCT user_id) FROM headla_identities";
        assert_eq!(count(&env, owners).await, 2);
    })
    .await;
}

/// ASVS 5.0.0 V3.7.2: the only other site Headla sends a person to is the provider an administrator turned on. The closest test is
/// `a_provider_that_is_off_or_unknown_is_a_404_and_an_error_from_the_provider_fails` in `provider_sign_in.rs`; it cannot be extended,
/// because it starts a sign-in only, and this one also needs the two starts of a signed-in person.
#[tokio::test]
async fn a_person_is_sent_only_to_the_provider_that_is_turned_on() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let elsewhere = "https://elsewhere.example";
        let wish = |mut body: Value| {
            for name in ["redirect", "redirect_uri", "return_to", "next", "issuer"] {
                body[name] = json!(elsewhere);
            }
            body
        };
        let access = token(&rig.s, "editor@example.com", EDITOR_PW).await;
        let proof = json!({"provider": "google", "password": EDITOR_PW});
        let ways = [
            ("/auth/google/start", None, json!({})),
            ("/auth/identities/link", Some(access.as_str()), proof),
            (
                "/auth/identities/fresh",
                Some(access.as_str()),
                json!({"provider": "google"}),
            ),
        ];
        for (path, who, body) in &ways {
            let off = send(&rig.s, "POST", path, *who, body.clone()).await;
            assert_eq!(off.status, 404, "{path} while it is off: {}", off.body);
        }
        enable(&rig, "google", json!({})).await;
        link_editor(&rig, "google", "g-1").await;
        let provider = format!("{}/authorize?", rig.idp.base());
        for (path, who, body) in ways {
            let asked = format!("{path}?next={elsewhere}&redirect_uri={elsewhere}");
            let a = send(&rig.s, "POST", &asked, who, wish(body)).await;
            let to = a.body["data"]["redirect"].as_str().unwrap_or_default();
            assert!(to.starts_with(&provider), "{path}: {}", a.body);
            assert!(!to.contains("elsewhere"), "{path}: {to}");
            // The way back is not the caller's to choose either.
            let callback = rig.idp.approve(to).unwrap() + "&next=https://elsewhere.example";
            let back = come_back(&rig, &callback, set_cookie(&a, FLOW).as_deref()).await;
            assert!(landed(&back).starts_with("/admin/"), "{path}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_new_address_set_by_an_administrator_is_not_verified_until_the_person_confirms_it() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        verify(&env, "editor@example.com").await;
        let sql = "SELECT id FROM headla_users WHERE email = 'editor@example.com'";
        let id: String = sqlx::query_scalar(sql)
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        let body = json!({"email": "editor.new@example.com"});
        let a = send(&rig.s, "PATCH", &format!("/users/{id}"), Some(&rig.admin), body).await;
        assert_eq!(a.status, 200, "{}", a.body);
        let sql = "SELECT count(*) FROM headla_users WHERE email = 'editor.new@example.com' AND NOT email_verified";
        assert_eq!(count(&env, sql).await, 1);
    })
    .await;
}
