//! Issue #1142: the two answers about a person that come with an email, through the API router of this crate: the person just invited, as the
//! caller may read them, and the caller's own address, which a test email goes to when the request names none.
//!
//! Closest existing tests: `invite` and the test email in `crates/server/tests/mail.rs`. They cannot be extended for this: the merge gate runs
//! only the tests of the crate a change is in, so an answer of `headla-api` needs a test in `headla-api`.

mod common;

use common::{send, sign_in};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::json;

#[tokio::test]
async fn an_invite_answers_the_person_and_a_test_email_goes_to_the_callers_own_address() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let invite = json!({"email": "asked-1142@example.com", "first_name": "Asked"}).to_string();
        let (st, made) = send(&app, "POST", "/users/invite", Some(&admin), &invite).await;
        let person = &made["data"];
        assert_eq!(st, 200, "{made}");
        assert_eq!(
            (&person["email"], &person["first_name"], &person["status"]),
            (
                &json!("asked-1142@example.com"),
                &json!("Asked"),
                &json!("invited")
            )
        );
        let (st, queued) = send(&app, "POST", "/settings/mail/test", Some(&admin), "{}").await;
        assert_eq!(
            (st, &queued["data"]["to"]),
            (202, &json!("admin@example.com")),
            "{queued}"
        );
        let (st, _) = send(&app, "POST", "/settings/mail/test", None, "{}").await;
        assert_eq!(st, 403, "nobody has no address of their own");
    })
    .await;
}
