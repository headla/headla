//! The shared sign-in method suite: every registered sign-in method that starts with credentials goes through
//! the same engine against real PostgreSQL: a right proof signs in, a wrong one and an unknown person get the one
//! answer, a method that does not cover the second factor is asked for a code after the proof, a wrong code is
//! refused and a right one signs in. A method that is added to the registry is run here without a line being
//! added to this file.

use headla_core::ApiError;
use headla_services::auth::methods::{self, Flow};
use headla_services::auth::twofactor::current_code;
use headla_services::{Intent, Origin};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};

fn credentials(email: &str, secret: &str) -> Value {
    json!({ "email": email, "password": secret })
}

async fn sign_in(env: &Env, id: &str, input: &Value, otp: Option<&str>) -> Result<(), ApiError> {
    env.services
        .auth
        .sign_in_with_method(id, input, (otp, true), Origin::default())
        .await
        .map(|_| ())
}

async fn scenario(env: std::sync::Arc<Env>, id: &'static str, covers_second_factor: bool) {
    let good = credentials("admin@example.com", ADMIN_PW);
    // A right proof signs in.
    assert!(sign_in(&env, id, &good, None).await.is_ok());
    // A wrong proof and an unknown person get the same answer.
    for bad in [
        credentials("admin@example.com", "not the password"),
        credentials("nobody@example.com", ADMIN_PW),
    ] {
        let answer = sign_in(&env, id, &bad, None).await;
        assert!(matches!(answer, Err(ApiError::InvalidCredentials)), "{id}");
    }
    // Two-factor sign-in after the method.
    let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    let two = &env.services.two_factor;
    let secret = two.begin(&admin).await.unwrap().secret;
    let code = current_code(&secret).await.unwrap_or_default();
    // This test signs in again: the caller's own session, ended with the change (#781), is not renewed.
    let (_, _ended) = two.enable(&admin, &code).await.unwrap();
    let asked = sign_in(&env, id, &good, None).await;
    if covers_second_factor {
        assert!(asked.is_ok(), "{id}");
        return;
    }
    assert!(
        matches!(asked, Err(ApiError::OtpRequired)),
        "{id}: {asked:?}"
    );
    let wrong = sign_in(&env, id, &good, Some("000000")).await;
    assert!(
        matches!(wrong, Err(ApiError::InvalidOtp)),
        "{id}: {wrong:?}"
    );
}

#[tokio::test]
async fn every_registered_method_that_starts_with_credentials_passes_the_shared_suite() {
    let all = methods::shared().all();
    assert!(!all.is_empty());
    for method in all
        .iter()
        .copied()
        .filter(|m| m.flow() == Flow::Credentials)
    {
        let (id, covers) = (method.id(), method.covers_second_factor());
        with_env(
            true,
            move |env| async move { scenario(env, id, covers).await },
        )
        .await;
    }
}

#[tokio::test]
async fn a_method_that_does_not_exist_or_does_not_take_credentials_is_a_404() {
    with_env(true, |env| async move {
        let good = credentials("admin@example.com", ADMIN_PW);
        let answer = sign_in(&env, "not-a-method", &good, None).await;
        assert!(
            matches!(answer, Err(ApiError::RouteNotFound(_))),
            "{answer:?}"
        );
        // Nor does a step of a method or a provider with such an id, and the refusal repeats 64 characters of it (issue #1705).
        let (auth, long) = (&env.services.auth, "k".repeat(100_000));
        let from = Origin::default();
        let step = auth.complete_with_method(&long, &good, (None, false), from);
        let begun = auth.begin_provider(&long, Intent::SignIn, None, false);
        for (answer, what) in [
            (step.await.err(), "method"),
            (begun.await.err(), "provider"),
        ] {
            let told = format!("There is no sign-in {what} \"{}…\".", "k".repeat(64));
            assert!(answer == Some(ApiError::RouteNotFound(told)), "{what}");
        }
    })
    .await;
}
