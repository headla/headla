//! Two-factor sign-in with fake repositories: setup and confirmation, the code at sign-in
//! (once per step), recovery codes (once each) and the rate limit.

use super::support::*;
use super::*;
use crate::testing::logs;
use headla_secrets::SecretBox;

#[tokio::test]
async fn setup_then_a_right_code_turns_it_on_and_gives_ten_recovery_codes() {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let before = s.two_factor.status(&me).await;
    assert_eq!(before.map(|x| x.enabled).ok(), Some(false));
    let Ok(e) = s.two_factor.begin(&me).await else {
        panic!("no setup")
    };
    assert!(e.uri.starts_with("otpauth://totp/") && e.qr_svg.contains("<svg"));
    // Not on until a code is confirmed; a wrong code does not turn it on.
    let wrong = s.two_factor.enable(&me, "000000").await;
    assert_eq!(field_of(wrong).as_deref(), Some("code"));
    let right = now_code(&e.secret);
    let Ok((codes, _raise)) = s.two_factor.enable(&me, &right).await else {
        panic!("not enabled")
    };
    assert_eq!(codes.len(), 10);
    let st = s.two_factor.status(&me).await.ok();
    assert_eq!(st.map(|x| (x.enabled, x.codes_left)), Some((true, 10)));
    // The secret is stored sealed, and the codes only as digests.
    let stored = f
        .users
        .users
        .lock()
        .map(|u| u[0].totp_secret_enc.clone())
        .unwrap_or_default();
    let stored = stored.unwrap_or_default();
    assert!(
        stored.starts_with("v2:") && !stored.contains(&e.secret),
        "{stored}"
    );
    // Setup cannot be started again while it is on.
    assert!(matches!(
        s.two_factor.begin(&me).await,
        Err(ApiError::Conflict(_))
    ));
    assert!(matches!(
        s.two_factor.enable(&me, &right).await,
        Err(ApiError::Conflict(_))
    ));
}

// The closest test is `setup_then_a_right_code_turns_it_on_and_gives_ten_recovery_codes` above, which set up these sessions too;
// it cannot be extended, because with these #781 checks it ran past the 50-line limit (issue #896).
#[tokio::test]
async fn turning_it_on_ends_the_other_sessions_and_renews_this_one() {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    // Ann is signed in twice more elsewhere: three sessions in all.
    ann(&s).await;
    ann(&s).await;
    assert_eq!(session_ids(&f).len(), 3);
    let Ok(e) = s.two_factor.begin(&me).await else {
        panic!("no setup")
    };
    let before = token_version(&f);
    let Ok((_, raise)) = s.two_factor.enable(&me, &now_code(&e.secret)).await else {
        panic!("not enabled")
    };
    // Her other sessions end with it (#781): her version is raised by one, and this session is renewed to it.
    only_this_session_renews(&s, &f, (&me, before), raise).await;
}

#[tokio::test]
async fn signing_in_needs_the_code_and_a_code_works_once() {
    let (s, _f, _me, secret) = ann_enrolled().await;
    let login =
        |otp: Option<&'static str>| s.auth.login_with("ann@example.com", PASSWORD, otp, from());
    assert!(matches!(login(None).await, Err(ApiError::OtpRequired)));
    assert!(matches!(
        login(Some("  ")).await,
        Err(ApiError::OtpRequired)
    ));
    assert!(matches!(
        login(Some("000000")).await,
        Err(ApiError::InvalidOtp)
    ));
    // A wrong password still looks like any other wrong password, code or not.
    let bad = s
        .auth
        .login_with(
            "ann@example.com",
            "wrong wrong wrong",
            Some("000000"),
            from(),
        )
        .await;
    assert!(matches!(bad, Err(ApiError::InvalidCredentials)));
    let code = now_code(&secret);
    let ok = s
        .auth
        .login_with("ann@example.com", PASSWORD, Some(&code), from())
        .await;
    assert!(ok.is_ok(), "{:?}", ok.err());
    // The same code, in the same 30 seconds, is refused.
    let again = s
        .auth
        .login_with("ann@example.com", PASSWORD, Some(&code), from())
        .await;
    assert!(matches!(again, Err(ApiError::InvalidOtp)));
}

#[tokio::test]
async fn a_recovery_code_works_once_and_each_code_is_separate() {
    let (s, _f) = with_ann(false).await;
    let me = ann(&s).await;
    let (_, codes) = enrolled(&s, &me).await;
    let with = |c: String| {
        let s = &s;
        async move {
            s.auth
                .login_with("ann@example.com", PASSWORD, Some(&c), from())
                .await
                .is_ok()
        }
    };
    assert!(with(codes[0].clone()).await);
    assert!(!with(codes[0].clone()).await, "a recovery code is used up");
    assert!(with(codes[1].to_uppercase()).await, "case does not matter");
    assert!(
        with(codes[2].replace('-', " ")).await,
        "nor spaces for dashes"
    );
    let left = s.two_factor.status(&me).await.map(|x| x.codes_left).ok();
    assert_eq!(left, Some(7));
}

#[tokio::test]
async fn wrong_codes_count_against_the_rate_limit() {
    let (s, _f, _me, secret) = ann_enrolled().await;
    let mut last = None;
    for _ in 0..12 {
        last = s
            .auth
            .login_with("ann@example.com", PASSWORD, Some("000000"), from())
            .await
            .err();
    }
    assert!(
        matches!(last, Some(ApiError::TooManyAttempts(_))),
        "{last:?}"
    );
    // Locked out even with the right code, until the wait is over.
    let code = now_code(&secret);
    let locked = s
        .auth
        .login_with("ann@example.com", PASSWORD, Some(&code), from())
        .await;
    assert!(matches!(locked, Err(ApiError::TooManyAttempts(_))));
}

/// Issue #631. Closest test: `wrong_codes_count_against_the_rate_limit`, which counts wrong codes at sign-in only; this one needs
/// two proofs of the signed-in person in scope `2fa` (the setup, then new recovery codes), one after the other.
#[tokio::test]
async fn a_right_code_to_turn_it_on_clears_the_wrong_codes_before_it() {
    let (s, f, me, e) = ann_in_setup().await;
    // Each right code takes the last free attempt (issue #749).
    for i in 0..PER_EMAIL.free - 1 {
        let r = s.two_factor.enable(&me, "000000").await;
        assert_eq!(field_of(r).as_deref(), Some("code"), "wrong code {i}");
    }
    let on = s.two_factor.enable(&me, &now_code(&e.secret)).await;
    assert!(on.is_ok(), "{:?}", on.err());
    for i in 0..PER_EMAIL.free - 1 {
        let r = s.two_factor.new_codes(&me, PASSWORD, "000000").await;
        assert_eq!(field_of(r).as_deref(), Some("code"), "wrong code {i}");
    }
    forget_step(&f);
    let fresh = s
        .two_factor
        .new_codes(&me, PASSWORD, &now_code(&e.secret))
        .await;
    assert_eq!(fresh.map(|c| c.len()).ok(), Some(10));
}

/// Issue #1466: after a restore with another server secret the sealed key of the app cannot be opened. Closest test:
/// `wrong_codes_count_against_the_rate_limit`, which locks the account with wrong codes; this one needs a right code that is
/// refused, a recovery code that works in between, and the log.
#[tokio::test]
async fn a_right_code_under_another_server_secret_is_refused_like_a_wrong_one() {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let (secret, codes) = enrolled(&s, &me).await;
    forget_step(&f);
    let other = SecretBox::new(b"the secret of another server....", "totp-secret");
    let sealed = other.seal(&secret).unwrap();
    f.users.users.lock().unwrap()[0].totp_secret_enc = Some(sealed.clone());
    let (logged, _guard) = logs::capture_lines();
    let sign_in = |code: String| {
        let s = &s;
        async move {
            s.auth
                .login_with("ann@example.com", PASSWORD, Some(&code), from())
                .await
                .map(|_| ())
        }
    };
    let right = now_code(&secret);
    assert_eq!(sign_in(right.clone()).await, Err(ApiError::InvalidOtp));
    // A recovery code needs no server secret; signing in clears the count.
    assert_eq!(sign_in(codes[0].clone()).await, Ok(()));
    // Each refusal counts like a wrong code: after the free ones even a recovery code waits.
    for i in 0..PER_EMAIL.free {
        let refused = sign_in(right.clone()).await;
        assert_eq!(refused, Err(ApiError::InvalidOtp), "refusal {i}");
    }
    let locked = sign_in(codes[1].clone()).await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    // The log names the cause, once for all these refusals, and holds neither the key nor its sealed form.
    let lines = logs::names(&logged);
    let named = |l: &&String| l.contains("sealed with another server secret");
    assert_eq!(lines.iter().filter(named).count(), 1, "{lines:?}");
    let all = lines.concat();
    let body = sealed.rsplit(':').next().unwrap();
    assert!(!all.contains(&secret) && !all.contains(body), "{all}");
}

/// Issue #1527: the log names each cause once after a start, so a damaged value does not hide that a server secret is missing.
/// Closest test: `a_right_code_under_another_server_secret_is_refused_like_a_wrong_one`, whose refusals lock the account; this one
/// needs more refusals, so it asks the verifier itself.
#[tokio::test]
async fn the_log_names_each_reason_a_key_cannot_be_opened_once() {
    let (_, f) = with_ann(false).await;
    let sealed_by = |secret: &[u8]| {
        let other = SecretBox::new(secret, "totp-secret");
        let id = other.current_id().to_string();
        (other.seal("JBSWY3DPEHPK3PXP").unwrap(), id)
    };
    let (first, first_id) = sealed_by(b"the secret of another server....");
    let (second, second_id) = sealed_by(b"the secret of a third server....");
    let server = SecretBox::new(b"the secret of this server.......", "totp-secret");
    let damaged = format!("v2:{}:00", server.current_id());
    let codes = verify::Verifier::new(f.two_factor.clone(), server);
    let mut ann = f.users.users.lock().unwrap()[0].clone();
    let (logged, _guard) = logs::capture_lines();
    for sealed in [&damaged, &first, &damaged, &second, &first, &second] {
        ann.totp_secret_enc = Some(sealed.clone());
        assert_eq!(codes.totp_step(&ann, "123456"), None);
    }
    let lines = logs::names(&logged);
    assert_eq!(lines.len(), 3, "{lines:?}");
    let causes = ["cannot be opened with this key", &first_id, &second_id];
    for (line, cause) in lines.iter().zip(causes) {
        assert!(line.contains("two_factor_key_not_opened"), "{line}");
        assert!(line.contains(cause), "{cause}: {line}");
    }
}
