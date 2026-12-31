//! Signing in forgets the recovery codes kept for the sign-in page (#889): they are shown until the person says they saved them or
//! signs in, so they never stay on screen in the signed-in admin.

use super::Session;
use crate::api::fake;
use crate::features::auth::api as auth_api;
use serde_json::{json, Value};

// The closest test is `turning_two_factor_on_with_an_ended_session_keeps_the_recovery_codes_for_the_sign_in_page`
// (`api/after_save_tests.rs`), which keeps the codes the same way; it cannot be extended, because its helper `after_ended` ends with
// the sign-out the API answer leads to, that file is close to the 300-line limit, and this checks what the state does at sign-in.
#[test]
fn signing_in_forgets_the_recovery_codes_kept_for_the_sign_in_page() {
    let codes = ["a-b-c", "d-e-f"];
    // Turning two-factor sign-in on answered the codes with an ended session, and the sign-out was answered.
    fake::answer(
        200,
        json!({"data": {"recovery_codes": codes, "session": "ended"}}),
    );
    fake::answer(204, Value::Null);
    // The sign-in: the person still has to set two-factor sign-in up, so loading them is one request.
    let me = json!({"id": "u1", "email": "mara@example.com", "two_factor_setup_required": true});
    fake::answer(200, json!({ "data": me }));
    let done = fake::run(|st| async move {
        st.save_session(Some(Session {
            access_token: "old".into(),
        }));
        let _ = auth_api::session::two_factor_enable(st, "123456").await;
        let kept = st.kept_codes();
        // Signed in without "I have saved them".
        let adopted = st.adopt(Session {
            access_token: "new".into(),
        });
        let signed_in = adopted.await.map(|()| st.signed_in());
        (kept, signed_in, st.kept_codes())
    });
    let (kept, signed_in, after) = done.expect("the sign-in never finished");
    assert_eq!(kept, codes, "the sign-in page showed the codes first");
    assert_eq!(signed_in, Ok(true));
    assert!(after.is_empty(), "the codes stay after sign-in: {after:?}");
}
