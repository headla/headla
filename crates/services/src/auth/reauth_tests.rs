//! Re-authentication with fake repositories: wrong answers count against the person and the address, and a right one clears
//! the person (issue #631).

use super::*;
use crate::auth::twofactor::support::{ann_enrolled, field_of, forget_step, now_code, PASSWORD};

fn with_password(password: &str) -> Proof<'_> {
    Proof { password, code: "" }
}

fn with_code(code: &str) -> Proof<'_> {
    Proof { password: "", code }
}

/// Issue #631. Closest test: `wrong_codes_count_against_the_rate_limit` (two-factor tests), which counts wrong codes at sign-in;
/// no test confirmed a person through `Reauth` itself, and this one needs both kinds of proof of `PasswordOrCode`.
#[tokio::test]
async fn a_right_reauth_clears_the_person() {
    let (s, f, me, secret) = ann_enrolled().await;
    let reauth = Reauth::new(f.users.clone(), s.auth.verifier.clone(), s.auth.limiter());
    let need = Need::PasswordOrCode;
    // Each right proof takes the last free attempt (issue #749).
    for i in 0..PER_EMAIL.free - 1 {
        let r = reauth
            .confirm(&me, with_password("not my password"), need)
            .await;
        assert_eq!(
            field_of(r).as_deref(),
            Some("password"),
            "wrong password {i}"
        );
    }
    let right = reauth.confirm(&me, with_password(PASSWORD), need).await;
    assert!(right.is_ok(), "{:?}", right.err());
    for i in 0..PER_EMAIL.free - 1 {
        let r = reauth.confirm(&me, with_code("000000"), need).await;
        assert_eq!(field_of(r).as_deref(), Some("code"), "wrong code {i}");
    }
    forget_step(&f);
    let code = now_code(&secret);
    let by_code = reauth.confirm(&me, with_code(&code), need).await;
    assert_eq!(by_code.map(|u| u.id).ok().as_deref(), Some("u1"));
    // `PasswordAndCode` with two-factor on: the right password alone is not enough, a wrong code is refused on `code`.
    let both = Need::PasswordAndCode;
    let wrong_code = Proof {
        password: PASSWORD,
        code: "000000",
    };
    let r = reauth.confirm(&me, wrong_code, both).await;
    assert_eq!(field_of(r).as_deref(), Some("code"), "wrong code with both");
    forget_step(&f);
    let code = now_code(&secret);
    let right_both = Proof {
        password: PASSWORD,
        code: &code,
    };
    let r = reauth.confirm(&me, right_both, both).await;
    assert_eq!(r.map(|u| u.id).ok().as_deref(), Some("u1"));
}

/// Issue #752. Closest test: `a_right_reauth_clears_the_person`, which counts wrong answers but never reaches the lock; a
/// right answer there clears the count, so the locked case needs its own run.
#[tokio::test]
async fn a_locked_caller_of_reauth_causes_no_user_read() {
    let (s, f, me, _) = ann_enrolled().await;
    let reauth = Reauth::new(f.users.clone(), s.auth.verifier.clone(), s.auth.limiter());
    let need = Need::PasswordOrCode;
    for _ in 0..=PER_EMAIL.free {
        let r = reauth.confirm(&me, with_password("not mine"), need).await;
        assert!(r.is_err(), "a wrong password was accepted");
    }
    let confirm = reauth.confirm(&me, with_password(PASSWORD), need);
    crate::testing::refused_unread(&f, "u1", confirm).await;
}
