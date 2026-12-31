//! `/auth`: sign in and out, the account of the signed-in person (password, email address, sessions) and two-factor sign-in.

use crate::api::panel_refusal;
use crate::api::typed::{
    ask, attempt, read, send, send_only, send_only_refused, send_refused, status_of,
};
use crate::api::Refused;
use crate::app::state::{AppState, Session};
use headla_wire::auth::{
    AccessToken, EmailChanged, Enrollment, Message, Method, PendingEmail, Proof, RecoveryCodes,
    Rotated, SessionsEnded, TwoFactorStatus,
};
use headla_wire::auth_body::{
    ChangeEmail, ChangePassword, ConfirmEmail, EnableTwoFactor, Forgot, Login, Reauth, SetPassword,
};

/// What a sign-in attempt led to.
pub enum SignIn {
    /// Signed in: the access token (the refresh token is an HttpOnly cookie).
    Done(Session),
    /// The password was right and the account has two-factor sign-in: ask for a code.
    NeedsCode,
}

/// The body of a sign-in; `otp` is the authenticator or recovery code when one was asked for. The refresh token comes back as a
/// cookie, never in the answer (`session: cookie`).
fn login_body((email, password): (&str, &str), otp: Option<&str>, remember: bool) -> Login {
    Login {
        email: email.to_string(),
        password: password.to_string(),
        session: Some("cookie".into()),
        remember: Some(remember),
        otp: otp
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(String::from),
    }
}

/// Sign in.
pub async fn login(
    credentials: (&str, &str),
    otp: Option<&str>,
    remember: bool,
) -> Result<SignIn, Refused> {
    let body = login_body(credentials, otp, remember);
    let answer = attempt::<_, AccessToken>("POST", "/auth/login", Some(&body)).await;
    match answer.map_err(Refused::plain)? {
        Ok(t) => Ok(SignIn::Done(Session {
            access_token: t.access_token,
        })),
        Err(r) if r.code == "SECOND_FACTOR_REQUIRED" => Ok(SignIn::NeedsCode),
        Err(r) => Err(panel_refusal::refused(&r)),
    }
}

/// The sign-in methods the server lists (`GET /auth/methods`): anyone may ask, before signing in.
pub async fn methods() -> Result<Vec<Method>, String> {
    match attempt::<Rotated, Vec<Method>>("GET", "/auth/methods", None).await? {
        Ok(methods) => Ok(methods),
        Err(r) => Err(r.message),
    }
}

/// "I forgot my password": the one answer the server gives for every address.
pub async fn forgot(st: AppState, email: &str) -> Result<String, String> {
    let body = Forgot {
        email: email.trim().to_string(),
    };
    let answer: Message = send(st, "POST", "/auth/password/forgot", &body).await?;
    Ok(answer.message)
}

/// Choose a password with the secret of an emailed link.
pub async fn set_password(st: AppState, token: &str, password: &str) -> Result<(), String> {
    let body = SetPassword {
        token: token.to_string(),
        password: password.to_string(),
    };
    send_only(st, "POST", "/auth/password/set", &body).await
}

/// Sign out: the server ends the session and removes the cookie.
pub async fn logout() -> Result<(), String> {
    status_of("POST", "/auth/logout", &Rotated::default())
        .await
        .map(|_| ())
}

/// Ask to change the signed-in person's email address: the new address gets a link (it is the
/// address the server stored), the old one a notice, and nothing changes until the link is used.
pub async fn change_email(
    st: AppState,
    new_email: &str,
    (password, code): (&str, &str),
) -> Result<String, String> {
    let body = ChangeEmail {
        new_email: new_email.to_string(),
        password: password.to_string(),
        code: code.to_string(),
    };
    let answer: PendingEmail = send(st, "POST", "/auth/email/change", &body).await?;
    Ok(answer.pending_email)
}

/// Use the link of the message to the new address up; the new address.
pub async fn confirm_email(st: AppState, token: &str) -> Result<String, String> {
    let body = ConfirmEmail {
        token: token.to_string(),
    };
    let answer: EmailChanged = send(st, "POST", "/auth/email/confirm", &body).await?;
    Ok(answer.email)
}

/// Change the signed-in person's password; the client keeps the new access token of this session (`api/after_save.rs`).
pub async fn change_password(st: AppState, current: &str, new: &str) -> Result<(), String> {
    let body = ChangePassword {
        current_password: current.to_string(),
        new_password: new.to_string(),
    };
    send_only(st, "POST", "/auth/password/change", &body).await
}

/// The signed-in person's sessions.
pub async fn sessions(st: AppState) -> Result<Vec<headla_wire::auth::Session>, String> {
    read(st, "/auth/sessions").await
}

/// The proof of who is asking: the password and, with two-factor sign-in, a code.
fn proof((password, code): (&str, &str)) -> Proof {
    Proof {
        password: password.to_string(),
        code: code.to_string(),
    }
}

/// Sign one of the signed-in person's sessions out.
pub async fn end_session(st: AppState, id: &str, credentials: (&str, &str)) -> Result<(), Refused> {
    let path = format!("/auth/sessions/{id}");
    send_only_refused(st, "DELETE", &path, &proof(credentials)).await
}

/// Sign every session of the signed-in person out, this one too: how many the server ended.
pub async fn end_all_sessions(st: AppState, credentials: (&str, &str)) -> Result<u64, Refused> {
    let ended: SessionsEnded = send_refused(
        st,
        "DELETE",
        "/auth/sessions?return=count",
        &proof(credentials),
    )
    .await?;
    Ok(ended.ended)
}

/// Two-factor status: on or off, required by a role, recovery codes left.
pub async fn two_factor(st: AppState) -> Result<TwoFactorStatus, String> {
    read(st, "/auth/2fa").await
}

/// Start the setup: the secret, its link and the QR code.
pub async fn two_factor_setup(st: AppState) -> Result<Enrollment, String> {
    ask(st, "POST", "/auth/2fa/setup").await
}

/// Confirm the setup with a code; the recovery codes (shown once).
pub async fn two_factor_enable(st: AppState, code: &str) -> Result<Vec<String>, String> {
    // The server ends every other session with this change in any case (#781): the body is the code alone (#894, #896).
    let body = EnableTwoFactor {
        code: code.to_string(),
    };
    let answer: RecoveryCodes = send(st, "POST", "/auth/2fa/enable", &body).await?;
    Ok(answer.recovery_codes)
}

/// A proof and the wish to sign the other sessions out too.
fn reauth(credentials: (&str, &str), end_others: bool) -> Reauth {
    Reauth {
        proof: proof(credentials),
        end_other_sessions: end_others,
    }
}

/// Turn two-factor sign-in off (password and a code); the person's other sessions are signed out with it (#781), so the body is
/// the proof alone (#896).
pub async fn two_factor_disable(st: AppState, credentials: (&str, &str)) -> Result<(), Refused> {
    send_only_refused(st, "POST", "/auth/2fa/disable", &proof(credentials)).await
}

/// Ten new recovery codes (password and a code).
pub async fn two_factor_codes(
    st: AppState,
    credentials: (&str, &str),
    end_others: bool,
) -> Result<Vec<String>, Refused> {
    let body = reauth(credentials, end_others);
    let answer: RecoveryCodes = send_refused(st, "POST", "/auth/2fa/codes", &body).await?;
    Ok(answer.recovery_codes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_asks_for_the_cookie_and_sends_a_code_only_when_one_was_typed() {
        let first = login_body(("a@b.c", "pw"), None, true);
        assert_eq!(first.session.as_deref(), Some("cookie"));
        assert_eq!((first.remember, first.otp.clone()), (Some(true), None));
        let blank = login_body(("a@b.c", "pw"), Some("  "), false);
        assert_eq!((blank.remember, blank.otp), (Some(false), None));
        let second = login_body(("a@b.c", "pw"), Some(" 123456 "), true);
        assert_eq!(second.otp.as_deref(), Some("123456"));
    }

    #[test]
    fn a_reauthentication_holds_the_proof_and_the_wish_to_end_other_sessions() {
        let r = reauth(("pw", "123456"), true);
        assert_eq!(
            (r.proof.password.as_str(), r.proof.code.as_str()),
            ("pw", "123456")
        );
        assert!(r.end_other_sessions);
    }

    // The closest test is `a_reauthentication_holds_the_proof_and_the_wish_to_end_other_sessions` above; it cannot be extended,
    // because it builds a body without sending it, and this checks what the two changes that always end the other sessions send
    // (#781): no wish that changes nothing (#896).
    #[test]
    fn turning_two_factor_on_or_off_sends_no_wish_to_end_other_sessions() {
        use crate::api::fake;
        use serde_json::json;
        fake::answer(200, json!({"data": {"recovery_codes": ["a-b-c"]}}));
        fake::answer(204, serde_json::Value::Null);
        let done = fake::run(|st| async move {
            let on = two_factor_enable(st, "123456").await;
            let off = two_factor_disable(st, ("pw", "654321")).await;
            (on.is_ok(), off.is_ok())
        });
        assert_eq!(done, Some((true, true)));
        let bodies: Vec<_> = fake::asked()
            .into_iter()
            .map(|a| (a.path, a.body))
            .collect();
        assert_eq!(
            bodies,
            [
                ("/auth/2fa/enable".into(), Some(json!({"code": "123456"}))),
                (
                    "/auth/2fa/disable".into(),
                    Some(json!({"password": "pw", "code": "654321"}))
                ),
            ]
        );
    }
}
