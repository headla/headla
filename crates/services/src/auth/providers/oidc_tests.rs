//! The OpenID Connect conversation: discovery, the address to send the person to, and every way an ID token can be wrong.

use super::oidc::*;
use super::support_tests::*;
use headla_testkit::provider::{hmac_token, id_token};
use serde_json::{json, Value};

const CODE: (&str, &str) = ("the-code", "the-verifier");

async fn run(tokens: Value, nonce: &str) -> Result<Verified, super::Fail> {
    let http = network(tokens);
    let d = discover(&http, ISSUER).await?;
    exchange(&http, &d, (&config(), &preset()), (CODE.0, CODE.1, nonce)).await
}

fn with(change: impl FnOnce(&mut Value)) -> Value {
    let mut c = claims("n-1");
    change(&mut c);
    json!({"id_token": id_token(&c)})
}

#[tokio::test]
async fn a_good_id_token_says_who_the_person_is() {
    let v = run(with(|_| {}), "n-1")
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    let who = ("person-1", Some("mara@example.com"), true, Some("Mara"));
    assert_eq!(v.who(), who);
    assert_eq!(v.issuer, ISSUER);
}

#[tokio::test]
async fn the_code_goes_with_its_verifier_and_the_secret_in_the_body_of_the_request() {
    let http = network(with(|_| {}));
    let d = discover(&http, ISSUER)
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    let _ = exchange(&http, &d, (&config(), &preset()), (CODE.0, CODE.1, "n-1")).await;
    let calls = http.calls.lock().map(|c| c.clone()).unwrap_or_default();
    let (_, url, form) = calls
        .iter()
        .find(|c| c.0 == "POST")
        .cloned()
        .unwrap_or_default();
    assert_eq!(url, format!("{ISSUER}/token"));
    let has = |k: &str, v: &str| form.iter().any(|(a, b)| a == k && b == v);
    assert!(has("grant_type", "authorization_code") && has("code", "the-code"));
    assert!(
        has("code_verifier", "the-verifier"),
        "the PKCE verifier is sent with the code"
    );
    assert!(has("client_secret", "shh") && has("client_id", CLIENT));
    assert!(has(
        "redirect_uri",
        "https://headla.example.com/auth/oidc/callback"
    ));
}

#[tokio::test]
async fn the_address_has_pkce_s256_the_state_the_nonce_and_the_exact_redirect() {
    let d = discover(&network(json!({})), ISSUER)
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    let url = authorize_url(
        &d,
        (&config(), &preset()),
        ("the-state", "the-nonce", "the-challenge"),
    );
    assert!(url.starts_with(&format!("{ISSUER}/authorize?")));
    for part in [
        "response_type=code",
        "client_id=client-123",
        "state=the-state",
        "nonce=the-nonce",
        "code_challenge=the-challenge",
        "code_challenge_method=S256",
        "scope=openid%20email%20profile",
        "redirect_uri=https%3A%2F%2Fheadla.example.com%2Fauth%2Foidc%2Fcallback",
    ] {
        assert!(url.contains(part), "{part} is not in {url}");
    }
    assert!(
        !url.contains("response_type=token") && !url.contains("id_token%20"),
        "no implicit flow"
    );
}

#[tokio::test]
async fn a_token_for_another_nonce_is_refused() {
    assert!(run(with(|_| {}), "another-nonce").await.is_err());
    assert!(run(
        with(|c| {
            c.as_object_mut().map(|o| o.remove("nonce"));
        }),
        "n-1"
    )
    .await
    .is_err());
}

#[tokio::test]
async fn a_token_for_another_audience_issuer_or_time_is_refused() {
    assert!(run(with(|c| c["aud"] = json!("someone-else")), "n-1")
        .await
        .is_err());
    assert!(run(
        with(|c| c["iss"] = json!("https://evil.example.com")),
        "n-1"
    )
    .await
    .is_err());
    assert!(run(with(|c| c["exp"] = json!(1_000_000)), "n-1")
        .await
        .is_err());
    assert!(run(
        with(|c| {
            c.as_object_mut().map(|o| o.remove("sub"));
        }),
        "n-1"
    )
    .await
    .is_err());
}

#[tokio::test]
async fn several_audiences_need_this_client_as_the_authorized_party() {
    assert!(run(with(|c| c["aud"] = json!([CLIENT, "other"])), "n-1")
        .await
        .is_err());
    assert!(run(
        with(|c| {
            c["aud"] = json!([CLIENT, "other"]);
            c["azp"] = json!(CLIENT);
        }),
        "n-1"
    )
    .await
    .is_ok());
}

#[tokio::test]
async fn a_token_whose_signature_is_not_the_providers_is_refused() {
    let good = id_token(&claims("n-1"));
    let mut parts: Vec<String> = good.split('.').map(str::to_string).collect();
    parts[1] = super::base64url(json!({"iss": ISSUER, "sub": "attacker", "aud": CLIENT, "exp": 9_999_999_999u64, "nonce": "n-1"}).to_string().as_bytes());
    assert!(run(json!({"id_token": parts.join(".")}), "n-1")
        .await
        .is_err());
    assert!(run(json!({"id_token": "not a token"}), "n-1")
        .await
        .is_err());
    assert!(run(json!({}), "n-1").await.is_err(), "no ID token");
}

#[tokio::test]
async fn a_token_signed_with_a_shared_secret_or_with_no_algorithm_is_refused() {
    let hmac = hmac_token(&claims("n-1"), "shh");
    assert!(run(json!({"id_token": hmac}), "n-1").await.is_err());
    let unsigned = format!(
        "{}.{}.",
        super::base64url(br#"{"alg":"none","typ":"JWT"}"#),
        super::base64url(claims("n-1").to_string().as_bytes())
    );
    assert!(run(json!({"id_token": unsigned}), "n-1").await.is_err());
}

#[tokio::test]
async fn email_verified_may_be_written_as_text() {
    let v = run(with(|c| c["email_verified"] = json!("true")), "n-1")
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(v.email_verified);
    let v = run(with(|c| c["email_verified"] = json!("false")), "n-1")
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!v.email_verified);
    let v = run(
        with(|c| {
            c.as_object_mut().map(|o| o.remove("email_verified"));
        }),
        "n-1",
    )
    .await
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!v.email_verified, "no claim is not verified");
}

#[tokio::test]
async fn discovery_must_name_the_issuer_it_was_asked_at() {
    let other = network(json!({}));
    assert!(discover(&other, "https://idp.example.com").await.is_ok());
    assert!(discover(&other, "ftp://idp.example.com").await.is_err());
    let lying = super::support_tests::FakeHttp::default().answer(
        "GET",
        "https://other.example.com/.well-known/openid-configuration",
        200,
        discovery(),
    );
    assert!(discover(&lying, "https://other.example.com").await.is_err());
    let down = super::support_tests::FakeHttp::default();
    assert!(discover(&down, ISSUER).await.is_err());
}

#[tokio::test]
async fn a_refused_code_is_a_failed_sign_in() {
    let http = network(json!({})).answer(
        "POST",
        &format!("{ISSUER}/token"),
        400,
        json!({"error": "invalid_grant"}),
    );
    // The first route for the address answers: build the network again with only the refusal.
    let refusing = super::support_tests::FakeHttp::default()
        .answer(
            "GET",
            &format!("{ISSUER}/.well-known/openid-configuration"),
            200,
            discovery(),
        )
        .answer(
            "POST",
            &format!("{ISSUER}/token"),
            400,
            json!({"error": "invalid_grant"}),
        );
    let d = discover(&refusing, ISSUER)
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(
        exchange(&refusing, &d, (&config(), &preset()), ("c", "v", "n"))
            .await
            .is_err()
    );
    drop(http);
}
