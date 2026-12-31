//! Email addresses through the real router (RFC 5322 addr-spec, RFC 5321 section 4.5.3.1; OWASP
//! ASVS 5.0.0 V2.2.1, V1.3.11): the same parser as the mail crate, no control characters, 254
//! characters overall and 64 before the @, a `400` that names the field `email`, and the whole
//! address stored in lower case.

mod common;

use common::{access_token, send};
use headla_testkit::with_env;
use headla_testkit::ADMIN_PW;
use serde_json::{json, Value};
use std::sync::Arc;

const PASSWORD: &str = "a long passphrase of words";

/// An address of exactly `total` characters with a valid shape.
fn address_of(total: usize) -> String {
    let mut domain = String::new();
    while domain.len() + 64 < total.saturating_sub(2) {
        domain.push_str(&"b".repeat(63));
        domain.push('.');
    }
    let need = total - 2 - domain.len();
    domain.push_str(&"c".repeat(need - 4));
    domain.push_str(".com");
    format!("a@{domain}")
}

#[tokio::test]
async fn a_user_or_an_invite_with_an_address_that_cannot_be_sent_to_is_refused_with_the_field_named(
) {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let local65 = format!("{}@example.com", "a".repeat(65));
        let too_long = address_of(255);
        for bad in [
            "a b@c",
            "x@",
            "@@",
            "nobody",
            "a@example.com\r\nBcc: z@z.zz",
            "a@exam\nple.com",
            local65.as_str(),
            too_long.as_str(),
        ] {
            let user = json!({"email": bad, "password": PASSWORD});
            let a = send(&s, "POST", "/users", Some(&admin), user).await;
            assert_eq!(a.status, 400, "{bad:?}: {}", a.body);
            assert_eq!(a.body["errors"][0]["field"], "email", "{bad:?}");
            assert_eq!(a.body["code"], "VALIDATION_FAILED");
            let invite = json!({"email": bad});
            let i = send(&s, "POST", "/users/invite", Some(&admin), invite).await;
            assert_eq!(i.status, 400, "{bad:?}: {}", i.body);
            assert_eq!(i.body["errors"][0]["field"], "email", "invite {bad:?}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_plus_tag_a_subdomain_and_the_longest_allowed_address_pass_and_are_stored_in_lower_case()
{
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let longest = address_of(254);
        assert_eq!(longest.len(), 254);
        for (given, stored) in [
            (
                " Ann+News@Mail.Eu.Example.COM ",
                "ann+news@mail.eu.example.com",
            ),
            (longest.as_str(), longest.as_str()),
        ] {
            let user = json!({"email": given, "password": PASSWORD});
            let a = send(&s, "POST", "/users", Some(&admin), user).await;
            assert_eq!(a.status, 200, "{given:?}: {}", a.body);
            let id = a.body["data"]["id"].as_str().unwrap_or("");
            let read = send(
                &s,
                "GET",
                &format!("/users/{id}"),
                Some(&admin),
                Value::Null,
            )
            .await;
            assert_eq!(read.body["data"]["email"], stored);
        }
        // The same address in another case is the same account.
        let again = json!({"email": "ANN+news@mail.eu.example.com", "password": PASSWORD});
        let dup = send(&s, "POST", "/users", Some(&admin), again).await;
        assert_eq!(dup.status, 409, "{}", dup.body);
    })
    .await;
}

#[tokio::test]
async fn setup_uses_the_same_email_rules() {
    with_env(false, |env| async move {
        let s = Arc::new(env.offline_services());
        let bad = json!({"project_name": "Shop", "email": "a b@c", "password": PASSWORD});
        let a = send(&s, "POST", "/setup", None, bad).await;
        assert_eq!(
            (a.status, a.body["errors"][0]["field"].clone()),
            (400, json!("email"))
        );
    })
    .await;
}
