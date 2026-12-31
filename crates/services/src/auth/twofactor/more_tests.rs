//! Two-factor sign-in with fake repositories: turning it off, new recovery codes, roles that
//! require it and the administrator's reset.

use super::support::*;
use super::*;
use crate::testing::{role, AT};
use crate::Services;

#[tokio::test]
async fn turning_it_off_and_new_recovery_codes_need_the_password_and_a_code() {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let (secret, old) = enrolled(&s, &me).await;
    forget_step(&f);
    let code = now_code(&secret);
    let wrong_pw = s.two_factor.new_codes(&me, "not my password", &code).await;
    assert_eq!(field_of(wrong_pw).as_deref(), Some("password"));
    let wrong_code = s.two_factor.new_codes(&me, PASSWORD, "000000").await;
    assert_eq!(field_of(wrong_code).as_deref(), Some("code"));
    let Ok(fresh) = s.two_factor.new_codes(&me, PASSWORD, &code).await else {
        panic!("no new codes")
    };
    assert_eq!(fresh.len(), 10);
    // The old recovery codes stopped working.
    let old_login = s
        .auth
        .login_with("ann@example.com", PASSWORD, Some(&old[0]), from())
        .await;
    assert!(matches!(old_login, Err(ApiError::InvalidOtp)));
    // Off: with a recovery code as the proof; afterwards a plain sign-in works.
    let off = s.two_factor.disable(&me, PASSWORD, &fresh[0]).await;
    assert!(off.is_ok(), "not turned off: {:?}", off.err());
    assert!(s
        .auth
        .login("ann@example.com", PASSWORD, from())
        .await
        .is_ok());
    let off = s.two_factor.status(&me).await.ok();
    assert_eq!(off.map(|x| (x.enabled, x.codes_left)), Some((false, 0)));
}

// The closest test is `turning_it_off_and_new_recovery_codes_need_the_password_and_a_code` above, which set up these sessions too;
// it cannot be extended, because with these #781 checks it ran past the 50-line limit (issue #896).
#[tokio::test]
async fn turning_it_off_ends_the_other_sessions_and_renews_this_one() {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let (_, codes) = enrolled(&s, &me).await;
    // Ann signs in twice more elsewhere with recovery codes: three sessions in all.
    signed_in_with(&s, &codes[1..3]).await;
    assert_eq!(session_ids(&f).len(), 3);
    let before = token_version(&f);
    let Ok(raise) = s.two_factor.disable(&me, PASSWORD, &codes[0]).await else {
        panic!("not turned off")
    };
    // Her other sessions end with it (#781): her version is raised by one, and this session is renewed to it.
    only_this_session_renews(&s, &f, (&me, before), raise).await;
}

#[tokio::test]
async fn a_role_that_requires_it_forces_the_setup_and_cannot_be_turned_off() {
    let (s, f) = with_ann(true).await;
    let me = ann(&s).await;
    assert!(me.two_factor_pending, "required and not set up");
    assert_eq!(
        s.users
            .me(&me)
            .await
            .map(|m| m.two_factor_setup_required)
            .ok(),
        Some(true)
    );
    let (secret, _) = enrolled(&s, &me).await;
    let signed = s
        .auth
        .login_with(
            "ann@example.com",
            PASSWORD,
            Some(&used_code(&f, &secret)),
            from(),
        )
        .await;
    // (the step of the setup is used up, so its code is refused: the next one is not)
    assert!(signed.is_err());
    forget_step(&f);
    let again = ann_with_code(&s, &secret).await;
    assert!(!again.two_factor_pending, "set up: no longer pending");
    let off = s
        .two_factor
        .disable(&again, PASSWORD, &now_code(&secret))
        .await;
    assert!(matches!(off, Err(ApiError::Conflict(_))), "{off:?}");
}

/// Ann signed in with the code of this step (the caller made it usable again with `forget_step`).
async fn ann_with_code(s: &Services, secret: &str) -> Caller {
    let code = code_at(secret, AT).unwrap_or_default();
    let t = s
        .auth
        .login_with("ann@example.com", PASSWORD, Some(&code), from())
        .await;
    let Ok(t) = t else {
        panic!("sign-in failed: {:?}", t.err())
    };
    s.auth
        .authenticate(Some(&t.access_token), None)
        .await
        .unwrap_or_else(|_| Caller::anon())
}

#[tokio::test]
async fn requiring_it_for_your_own_role_before_you_have_it_is_refused() {
    let (s, _f) = with_ann(false).await;
    let me = ann(&s).await;
    let on = crate::access::RolePatch {
        require_two_factor: Some(true),
        ..Default::default()
    };
    // Ann holds "staff" but has no roles permission: forbidden comes first, so use the system
    // caller who holds the role by name.
    let mut owner = Caller::system(me.user.clone());
    owner.roles = vec!["staff".into()];
    let r = s.roles.update("staff", &on, &owner).await;
    assert!(matches!(r, Err(ApiError::Conflict(_))), "{r:?}");
    // The same for a role that only a base of one of their roles is: its rule binds them too (issue #1197).
    let through_a_base = Caller {
        roles: vec!["lead".into()],
        held: vec!["staff".into()],
        ..owner.clone()
    };
    let r = s.roles.update("staff", &on, &through_a_base).await;
    assert!(matches!(r, Err(ApiError::Conflict(_))), "{r:?}");
    // Only turning it on is refused, and only to someone the role binds.
    let off = crate::access::RolePatch {
        require_two_factor: Some(false),
        ..Default::default()
    };
    let r = s.roles.update("staff", &off, &owner).await;
    assert!(r.is_ok(), "{r:?}");
    let (_secret, _) = enrolled(&s, &me).await;
    assert!(s.roles.update("staff", &on, &owner).await.is_ok());
    let (s, _f) = with_ann(false).await;
    let not_bound = Caller {
        roles: vec!["lead".into()],
        ..owner.clone()
    };
    assert!(s.roles.update("staff", &on, &not_bound).await.is_ok());
    // An API token is no person: the rule never limits it, and it could never set two-factor sign-in up (issue #1346).
    for bound in [owner, through_a_base] {
        let (s, _f) = with_ann(false).await;
        let token = Caller {
            user: None,
            token: Some("t1".into()),
            token_person: me.user.clone(),
            ..bound
        };
        assert!(s.roles.update("staff", &on, &token).await.is_ok());
    }
}

/// Issue #1198: a base brings its limits (#1197), so it may not lock the caller out either. Closest test:
/// `requiring_it_for_your_own_role_before_you_have_it_is_refused` above, which is at the limit of a function's length.
#[tokio::test]
async fn a_base_that_requires_it_is_refused_for_your_own_role_before_you_have_it() {
    let (s, f) = with_ann(false).await;
    let guarded = Role {
        require_two_factor: true,
        ..role("guarded", false)
    };
    let over_it = Role {
        based_on: Some("guarded".into()),
        ..role("over", false)
    };
    let more = [guarded, over_it, role("open", false)];
    f.snap.snap.lock().unwrap().roles.extend(more);
    let me = ann(&s).await;
    let of = |own: &str| Caller {
        roles: vec![own.into()],
        ..Caller::system(me.user.clone())
    };
    let rebase = |base: &str, by: Caller| {
        let to = crate::access::RolePatch {
            based_on: Some(Some(base.into())),
            ..Default::default()
        };
        let s = &s;
        async move { s.roles.update("staff", &to, &by).await }
    };
    for base in ["guarded", "over"] {
        let r = rebase(base, of("staff")).await;
        assert!(matches!(r, Err(ApiError::Conflict(_))), "{base}: {r:?}");
        assert_eq!(rebase(base, of("lead")).await, Ok(()), "not bound: {base}");
    }
    assert_eq!(rebase("open", of("staff")).await, Ok(()));
    let _ = enrolled(&s, &me).await;
    assert_eq!(rebase("over", of("staff")).await, Ok(()));
}

/// The closest test is `setup_then_a_right_code_turns_it_on_and_gives_ten_recovery_codes`, which uses the code of the step the services are
/// in; it cannot show that the services judge a code by their own clock, so this one makes codes for other moments (issue #323).
#[tokio::test]
async fn a_code_is_judged_at_the_time_of_the_services_and_never_at_the_wall_clock() {
    let (s, f, me, e) = ann_in_setup().await;
    // The code of the wall clock's step is refused: the services are at `AT`, years before.
    let wall = code_at(&e.secret, crate::shared::clock::now_secs()).unwrap_or_default();
    let refused = s.two_factor.enable(&me, &wall).await;
    assert!(refused.is_err(), "a code of the wall clock was taken");
    // A code a quarter of an hour away is refused too; the code of `AT` is the one.
    let far = code_at(&e.secret, AT + 900).unwrap_or_default();
    assert!(s.two_factor.enable(&me, &far).await.is_err());
    assert!(s.two_factor.enable(&me, &now_code(&e.secret)).await.is_ok());
    // The step of the code is the step of `AT` (the middle of it): no end of a step comes between making a code and using it.
    let used = f
        .users
        .users
        .lock()
        .map(|u| u[0].totp_last_step)
        .unwrap_or(0);
    assert_eq!(used, i64::try_from(AT / 30).unwrap_or(0));
    assert_eq!(AT % 30, 15, "the clock stands in the middle of a step");
}

/// Issue #631. Closest test: `turning_it_off_and_new_recovery_codes_need_the_password_and_a_code`, which gives one wrong answer of
/// each kind; this one needs a full round of wrong answers before each right one, so the rounds would hit the lock on main.
#[tokio::test]
async fn a_right_password_and_code_clear_the_wrong_ones_before_them() {
    let (s, f, me, secret) = ann_enrolled().await;
    let code = now_code(&secret);
    for i in 0..PER_EMAIL.free - 1 {
        let (pw, typed, field) = if i % 2 == 0 {
            ("not my password", code.as_str(), "password")
        } else {
            (PASSWORD, "000000", "code")
        };
        let r = s.two_factor.new_codes(&me, pw, typed).await;
        assert_eq!(field_of(r).as_deref(), Some(field), "wrong answer {i}");
    }
    let fresh = s.two_factor.new_codes(&me, PASSWORD, &code).await;
    assert_eq!(fresh.map(|c| c.len()).ok(), Some(10));
    for i in 0..PER_EMAIL.free - 1 {
        let (pw, typed, field) = if i % 2 == 0 {
            (PASSWORD, "000000", "code")
        } else {
            ("not my password", "000000", "password")
        };
        let r = s.two_factor.disable(&me, pw, typed).await;
        assert_eq!(field_of(r).as_deref(), Some(field), "wrong answer {i}");
    }
    forget_step(&f);
    let off = s
        .two_factor
        .disable(&me, PASSWORD, &now_code(&secret))
        .await;
    assert!(off.is_ok(), "{off:?}");
}

/// Issue #631. Closest test: `a_right_password_and_code_clear_the_wrong_ones_before_them` (above), which stays under the address
/// limit; this one must pass it, and then try a second address, so it cannot share that test's rounds.
#[tokio::test]
async fn a_right_answer_does_not_clear_the_address() {
    let (s, f, me, secret) = ann_enrolled().await;
    let mut failures = 0;
    // Rounds of one failure less than the person's free number, each ended by a right proof (which takes the person's last
    // free attempt, issue #749), until the address has used all its free failures.
    while failures < PER_IP.free {
        let r = s.two_factor.new_codes(&me, PASSWORD, "000000").await;
        assert_eq!(field_of(r).as_deref(), Some("code"), "failure {failures}");
        failures += 1;
        if failures % (PER_EMAIL.free - 1) == 0 && failures < PER_IP.free {
            forget_step(&f);
            let right = s
                .two_factor
                .new_codes(&me, PASSWORD, &now_code(&secret))
                .await;
            assert!(
                right.is_ok(),
                "after {failures} failures: {:?}",
                right.err()
            );
        }
    }
    forget_step(&f);
    let locked = s
        .two_factor
        .new_codes(&me, PASSWORD, &now_code(&secret))
        .await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    let elsewhere = Caller {
        ip: Some("10.0.0.2".into()),
        ..me.clone()
    };
    let fresh = s
        .two_factor
        .new_codes(&elsewhere, PASSWORD, &now_code(&secret))
        .await;
    assert_eq!(fresh.map(|c| c.len()).ok(), Some(10));
}
