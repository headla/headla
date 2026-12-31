//! The administrator's reset of somebody's second factor (lost device), with fake repositories: it asks the administrator
//! for fresh proof through `Reauth` and is refused for one's own account (issue #564).
//!
//! Closest test: `an_administrator_can_reset_it_for_a_lost_device_and_it_signs_them_out`, which lived in `more_tests.rs`.
//! It is moved here and extended: that file would pass 300 lines with the proof cases.

use super::support::*;
use super::*;
use crate::auth::Proof;
use crate::testing::{grant, role, signed_in, user, Fakes};
use crate::Services;

const ADMIN_PASSWORD: &str = "the admin passphrase 42";

/// Ann (staff, two-factor on) and Ada (administrator, id `u2`), both signed in. Staff may change people.
async fn ann_and_ada() -> (Services, Fakes, Caller, Caller) {
    let mut snap = snap(false);
    snap.grants = vec![grant("staff", "headla:users", "update", "allow")];
    snap.roles.push(role("admin", true));
    snap.user_roles.push(UserRole {
        user_id: "u2".into(),
        role_id: "admin".into(),
    });
    let (s, f) = crate::testing::services(snap);
    let mut ann_user = user("u1", "ann@example.com");
    ann_user.password_hash = crate::auth::hash_password(PASSWORD)
        .await
        .unwrap_or_default();
    f.users.add(ann_user, &["staff"]);
    let mut ada = user("u2", "ada@example.com");
    ada.password_hash = crate::auth::hash_password(ADMIN_PASSWORD)
        .await
        .unwrap_or_default();
    f.users.add(ada, &["admin"]);
    let me = ann(&s).await;
    enrolled(&s, &me).await;
    let admin = signed_in(&s, "ada@example.com", ADMIN_PASSWORD, from()).await;
    (s, f, me, admin)
}

fn password(password: &str) -> Proof<'_> {
    Proof { password, code: "" }
}

#[tokio::test]
async fn an_administrator_can_reset_it_for_a_lost_device_and_it_signs_them_out() {
    let (s, f, me, admin) = ann_and_ada().await;
    let editor = Caller::anon();
    assert!(matches!(
        s.two_factor
            .reset("u1", (&editor, password(ADMIN_PASSWORD)))
            .await,
        Err(ApiError::Forbidden)
    ));
    // Without proof, or with a wrong password: refused on the password field, and nothing changes.
    for proof in [Proof::default(), password("not the admin password")] {
        let r = s.two_factor.reset("u1", (&admin, proof)).await;
        assert_eq!(field_of(r).as_deref(), Some("password"));
    }
    assert!(s.two_factor.status(&me).await.is_ok_and(|st| st.enabled));
    let done = s
        .two_factor
        .reset("u1", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert!(done.is_ok(), "{:?}", done.err());
    // The old session is gone and a plain sign-in works again.
    assert!(s
        .sessions
        .list_own(&me)
        .await
        .map(|l| l.is_empty())
        .unwrap_or(false));
    let Ok(old) = s.auth.login("ann@example.com", PASSWORD, from()).await else {
        panic!("a plain sign-in after the reset failed")
    };
    // The person is loaded first: an unknown one is refused as forbidden, as every users answer does (#889).
    let nobody = s
        .two_factor
        .reset("nobody", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert!(matches!(nobody, Err(ApiError::Forbidden)), "{nobody:?}");
    // Issue #747: the reset raises Ann's token version, so a session from before it ends even when its rows cannot be
    // removed (the fake refuses the delete).
    let me = s.auth.authenticate(Some(&old.access_token), None).await;
    enrolled(&s, &me.unwrap_or_else(|_| Caller::anon())).await;
    f.sessions
        .fail_delete
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let reset = s
        .two_factor
        .reset("u1", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert_eq!(reset, Ok(()), "the reset goes on when the rows stay");
    let renewal = s.auth.refresh(&old.refresh_token).await;
    assert!(matches!(renewal, Err(ApiError::InvalidToken)), "renewed");
}

#[tokio::test]
async fn a_reset_of_ones_own_second_factor_is_refused() {
    let (s, _f, _me, admin) = ann_and_ada().await;
    let own = s
        .two_factor
        .reset("u2", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert!(matches!(own, Err(ApiError::ForbiddenBecause(_))), "{own:?}");
    // A caller with no person (a system task) has no password to prove: refused.
    let system = s
        .two_factor
        .reset("u1", (&Caller::system(None), password(ADMIN_PASSWORD)))
        .await;
    assert!(matches!(system, Err(ApiError::Forbidden)), "{system:?}");
}

// Issue #1093. Closest test: `an_administrator_can_reset_it_for_a_lost_device_and_it_signs_them_out` above. It cannot be extended: its
// caller is the administrator and its person is staff, and here the two change places.
#[tokio::test]
async fn a_user_manager_cannot_turn_off_the_two_factor_sign_in_of_an_administrator() {
    let (s, _f, me, admin) = ann_and_ada().await;
    enrolled(&s, &admin).await;
    // Refused before the proof is read, so a right password and none at all get the same answer.
    for proof in [password(PASSWORD), Proof::default()] {
        let refused = s.two_factor.reset("u2", (&me, proof)).await;
        assert_eq!(
            refused,
            Err(ApiError::ForbiddenBecause(
                "Only an administrator can change the account of an administrator.".into()
            ))
        );
    }
    assert!(s.two_factor.status(&admin).await.is_ok_and(|st| st.enabled));
}

#[tokio::test]
async fn wrong_passwords_for_a_reset_count_for_the_reauth_limit() {
    let (s, _f, me, admin) = ann_and_ada().await;
    for i in 0..PER_EMAIL.free {
        let r = s
            .two_factor
            .reset("u1", (&admin, password("not the admin password")))
            .await;
        assert_eq!(field_of(r).as_deref(), Some("password"), "wrong one {i}");
    }
    // The administrator is locked out of fresh proof now, so even the right password waits.
    let locked = s
        .two_factor
        .reset("u1", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    // The same count guards ending one's own sessions (scope `reauth`).
    let ended = s
        .sessions
        .end_all("u2", (&admin, password(ADMIN_PASSWORD)))
        .await;
    assert!(
        matches!(ended, Err(ApiError::TooManyAttempts(_))),
        "{ended:?}"
    );
    assert!(s.two_factor.status(&me).await.is_ok_and(|st| st.enabled));
}

fn code(code: &str) -> Proof<'_> {
    Proof { password: "", code }
}

/// Let Ada's next code of the step her setup used be used again (the clock of the services stands still).
fn forget_adas_step(f: &Fakes) {
    if let Ok(mut all) = f.users.users.lock() {
        all.iter_mut()
            .filter(|u| u.id == "u2")
            .for_each(|u| u.totp_last_step = 0);
    }
}

// Issue #791. Closest test: `an_administrator_can_reset_it_for_a_lost_device_and_it_signs_them_out` above. It cannot be
// extended: its administrator has no second factor, and this path needs Ada with two-factor sign-in on, sending only a code.
#[tokio::test]
async fn an_administrator_with_two_factor_on_can_reset_with_a_code_instead_of_the_password() {
    let (s, f, me, admin) = ann_and_ada().await;
    let (secret, _) = enrolled(&s, &admin).await;
    forget_adas_step(&f);
    let wrong = s.two_factor.reset("u1", (&admin, code("000000"))).await;
    assert_eq!(field_of(wrong).as_deref(), Some("code"), "a wrong code");
    assert!(s.two_factor.status(&me).await.is_ok_and(|st| st.enabled));
    let right = now_code(&secret);
    // An unknown person is refused (forbidden, #889) before the proof is checked, so the right code is not used up on them.
    let unknown = s.two_factor.reset("nobody", (&admin, code(&right))).await;
    assert!(matches!(unknown, Err(ApiError::Forbidden)), "{unknown:?}");
    let done = s.two_factor.reset("u1", (&admin, code(&right))).await;
    assert_eq!(done, Ok(()), "the right code resets it");
    let plain = s.auth.login("ann@example.com", PASSWORD, from()).await;
    assert!(
        plain.is_ok(),
        "a plain sign-in after the reset: {:?}",
        plain.err()
    );
}
