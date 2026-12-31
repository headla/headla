//! The caller's own session read from the answers of the changes that renew it (#748, #781).

use super::*;
use serde_json::json;

#[test]
fn only_the_changes_that_renew_the_session_are_read_for_one() {
    for (method, path) in [
        ("PATCH", "/users/me"),
        ("PATCH", "/users/018f0000-0000-7000-8000-00000000000a"),
        ("POST", "/auth/password/change"),
        ("DELETE", "/roles/r1"),
        ("POST", "/auth/2fa/enable"),
        ("POST", "/auth/2fa/disable"),
    ] {
        assert!(renews_session(method, path), "{method} {path}");
    }
    for (method, path) in [
        ("PATCH", "/items/sessions/1"),
        ("PATCH", "/users/me/preferences"),
        ("GET", "/users/me"),
        ("PATCH", "/roles/r1"),
        ("DELETE", "/users/u1"),
        ("PATCH", "/users/"),
        ("POST", "/auth/2fa/setup"),
        ("POST", "/auth/2fa/codes"),
        ("GET", "/auth/2fa"),
    ] {
        assert!(!renews_session(method, path), "{method} {path}");
    }
}

const USER: (&str, &str) = ("PATCH", "/users/u1");
const PASSWORD: (&str, &str) = ("POST", "/auth/password/change");
const ROLE: (&str, &str) = ("DELETE", "/roles/r1");
const TWO_FACTOR_ON: (&str, &str) = ("POST", "/auth/2fa/enable");
const TWO_FACTOR_OFF: (&str, &str) = ("POST", "/auth/2fa/disable");

#[test]
fn an_ended_session_is_read_from_every_answer_that_renews_one() {
    let user = json!({"data": {"id": "u1", "roles": ["r1"], "session": "ended"}});
    let password = json!({"data": {"session": "ended"}});
    let problem = json!({"status": 500, "code": "INTERNAL_ERROR", "session": "ended"});
    for (asked, body) in [
        (USER, user),
        (PASSWORD, password.clone()),
        (ROLE, password),
        (ROLE, problem),
        (
            TWO_FACTOR_ON,
            json!({"data": {"recovery_codes": ["a-b-c"], "session": "ended"}}),
        ),
        (TWO_FACTOR_OFF, json!({"data": {"session": "ended"}})),
    ] {
        assert_eq!(
            own_session(asked, &body),
            OwnSession::Ended,
            "{asked:?} {body}"
        );
    }
}

#[test]
fn a_new_access_token_is_kept_and_any_other_answer_leaves_the_session() {
    let user = json!({"data": {"id": "u1", "session": {"access_token": "a1", "expires": 900}}});
    let password = json!({"data": {"access_token": "a2", "expires": 900}});
    let problem = json!({"status": 500, "session": {"access_token": "a3", "expires": 900}});
    // Turning two-factor sign-in on carries the session beside the recovery codes, turning it off as `data` (#781).
    let on = json!({"data": {"recovery_codes": ["a-b-c"], "session": {"access_token": "a4", "expires": 900}}});
    let off = json!({"data": {"access_token": "a5", "expires": 900}});
    let tokens: Vec<_> = [
        (USER, user),
        (PASSWORD, password),
        (ROLE, problem),
        (TWO_FACTOR_ON, on),
        (TWO_FACTOR_OFF, off),
    ]
    .iter()
    .map(|(asked, body)| own_session(*asked, body))
    .collect();
    let want = ["a1", "a2", "a3", "a4", "a5"].map(|t| OwnSession::Renewed(t.into()));
    assert_eq!(tokens, want);
    for plain in [
        json!({"data": {"id": "u1", "first_name": "Ann"}}),
        json!({"data": [{"id": "u1"}]}),
        json!({"data": {"title": "ended"}}),
        json!({"data": "ended"}),
        Value::Null,
    ] {
        for asked in [USER, PASSWORD, ROLE, TWO_FACTOR_ON, TWO_FACTOR_OFF] {
            assert_eq!(
                own_session(asked, &plain),
                OwnSession::Untouched,
                "{asked:?} {plain}"
            );
        }
    }
}

#[test]
fn only_the_wire_shape_of_a_session_where_that_answer_carries_it_is_read() {
    let token = json!({"access_token": "t1", "expires": 900});
    let cases = [
        // A changed user carries the session in `data.session` only: never `data` itself, nor a problem member.
        (
            USER,
            json!({"data": {"id": "u1", "access_token": "t1", "expires": 900}}),
        ),
        (USER, json!({"status": 500, "session": token})),
        (USER, json!({"status": 500, "session": "ended"})),
        // A value that is not the wire shape: no `expires`, an empty token, a `session` that is some other text.
        (
            USER,
            json!({"data": {"id": "u1", "session": {"access_token": "t1"}}}),
        ),
        (
            USER,
            json!({"data": {"id": "u1", "session": {"access_token": "", "expires": 900}}}),
        ),
        (USER, json!({"data": {"id": "u1", "session": "over"}})),
        (
            PASSWORD,
            json!({"data": {"access_token": "t1", "expires": "soon"}}),
        ),
        (ROLE, json!({"data": {"session": {"access_token": "t1"}}})),
        // The recovery codes are not a session, nor is a token beside them instead of in `session`.
        (
            TWO_FACTOR_ON,
            json!({"data": {"recovery_codes": ["a-b-c"], "access_token": "t1", "expires": 900}}),
        ),
        // A request whose answer never renews the session, whatever it holds.
        (
            ("PATCH", "/items/sessions/1"),
            json!({"data": {"session": "ended"}}),
        ),
        (("GET", "/users/me"), json!({"data": {"session": token}})),
        (
            ("PATCH", "/roles/r1"),
            json!({"data": {"access_token": "t1", "expires": 900}}),
        ),
    ];
    for (asked, body) in cases {
        assert_eq!(
            own_session(asked, &body),
            OwnSession::Untouched,
            "{asked:?} {body}"
        );
    }
}

/// What the admin does with an answer that says the caller's session ended, to `asked` with `body`: (what was asked, the result, signed
/// in, the token kept, the messages said as (text, error, drawn as a card), the recovery codes kept for the sign-in page).
pub(super) type AfterEnded = (
    Vec<(String, String)>,
    Result<Value, String>,
    bool,
    Option<String>,
    Vec<(String, bool, bool)>,
    Vec<String>,
);

fn after_ended(asked: (&'static str, &'static str), body: Value) -> AfterEnded {
    after_answer(asked, 200, body)
}

/// As [`after_ended`], for any answer: `status` with `body`, to the admin signed in as `u1` (#786).
pub(super) fn after_answer(
    (method, path): (&'static str, &'static str),
    status: u16,
    body: Value,
) -> AfterEnded {
    use crate::api::fake;
    use dioxus::prelude::{ReadableExt, WritableExt};
    fake::answer(status, body);
    fake::answer(204, Value::Null);
    let done = fake::run(|mut st| {
        st.save_session(Some(crate::app::state::Session {
            access_token: "old".into(),
        }));
        let mut me = headla_wire::users::Me::default();
        me.user.id = "u1".into();
        st.me.set(Some(me));
        async move {
            let r = crate::api::client::call_refused(st, method, path, None).await;
            // A page that shows its refusals as a notification says it too, if it is still there.
            if let Err(e) = &r {
                st.notify(e.message.clone(), true);
            }
            let shown: Vec<_> = st
                .toasts
                .peek()
                .iter()
                .map(|t| (t.text.clone(), t.error, t.shown))
                .collect();
            let kept = st.kept_codes();
            (
                r.map_err(|e| e.message),
                st.signed_in(),
                st.token(),
                shown,
                kept,
            )
        }
    });
    let (r, signed_in, token, shown, kept) = done.expect("the change never finished");
    let paths = fake::asked()
        .into_iter()
        .map(|a| (a.method, a.path))
        .collect();
    (
        paths,
        r,
        signed_in,
        token.map(|t| t.access_token),
        shown,
        kept,
    )
}

// The closest test is `a_role_delete_keeps_a_new_token_and_nothing_else` (`features/access/api_tests.rs`); it cannot be extended,
// because it checks a token kept by the access feature, and this checks the sign-out every renewing change leads to (#748).
#[test]
fn an_ended_session_signs_out_and_the_sign_in_page_says_the_change_was_saved() {
    let saved = t!("api-after-save-saved-sign-in-again");
    let (paths, r, signed_in, token, shown, kept) =
        after_ended(USER, json!({"data": {"session": "ended"}}));
    assert!(kept.is_empty(), "no recovery codes to keep: {kept:?}");
    assert_eq!(
        paths,
        [
            ("PATCH".into(), "/users/u1".into()),
            ("POST".into(), "/auth/logout".into())
        ]
    );
    assert_eq!(
        r,
        Err(saved.clone()),
        "the page that asked is told the same"
    );
    assert_eq!(
        (signed_in, token),
        (false, None),
        "the admin shows the sign-in page"
    );
    // The page that asked is gone with the sign-out: the message is a notification, which the sign-in page shows too, once.
    assert_eq!(shown, [(saved, true, true)]);
}

// The closest test is `an_ended_session_signs_out_and_the_sign_in_page_says_the_change_was_saved` above, whose setup this shares
// (`after_ended`); it cannot be extended, because the message differs: an answer without recovery codes leaves none to show, so
// the person is told to make new ones after signing in (#896).
#[test]
fn turning_two_factor_on_with_an_ended_session_says_to_make_new_recovery_codes() {
    let told = t!("api-after-save-two-factor-on-sign-in-again");
    let kept = signed_out_after_turning_on(json!({"data": {"session": "ended"}}), (told, true));
    assert!(kept.is_empty(), "{kept:?}");
}

// The closest test is `turning_two_factor_on_with_an_ended_session_says_to_make_new_recovery_codes` above; it cannot be extended,
// because its answer has no codes. Here the codes of the answer, shown only once, go to the sign-in page (#889).
#[test]
fn turning_two_factor_on_with_an_ended_session_keeps_the_recovery_codes_for_the_sign_in_page() {
    let told = t!("api-after-save-two-factor-on-save-codes");
    let codes = ["a-b-c", "d-e-f"];
    let on = json!({"data": {"recovery_codes": codes, "session": "ended"}});
    // The notice above the codes says it: the message is only announced, politely, and no card covers the sign-in form (the
    // red card of the page that asked is not drawn either).
    let kept = signed_out_after_turning_on(on, (told, false));
    assert_eq!(kept, codes, "the sign-in page shows the codes");
}

/// Turning two-factor sign-in on answered `body` with an ended session: the admin signed out and told the page that asked, and the
/// sign-in page, `told`, once: as a red card when `drawn`, else only announced. The recovery codes kept for the sign-in page.
fn signed_out_after_turning_on(body: Value, (told, drawn): (String, bool)) -> Vec<String> {
    let (paths, r, signed_in, _, shown, kept) = after_ended(TWO_FACTOR_ON, body);
    assert_eq!(paths.len(), 2, "signed out: {paths:?}");
    assert_eq!((r, signed_in), (Err(told.clone()), false));
    assert_eq!(shown, [(told, drawn, drawn)]);
    assert!(shown_text_is_whole(&shown[0].0), "{shown:?}");
    kept
}

/// A message the page shows: a sentence, not a key.
fn shown_text_is_whole(text: &str) -> bool {
    !text.starts_with("api-") && text.ends_with('.')
}
