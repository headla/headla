//! Helpers of the two-factor tests: Ann with a password, signed in, and enrolled.

use super::*;
use crate::auth::Origin;
use crate::testing::{services, user, Fakes, AT};
use crate::Services;

pub(crate) const PASSWORD: &str = "open sesame please";

pub(crate) fn from() -> Origin {
    Origin {
        ip: Some("10.0.0.1".into()),
        request: None,
        user_agent: Some("curl/8.4.0".into()),
    }
}

/// A snapshot with the role "staff" (two-factor required or not) that Ann holds.
pub(crate) fn snap(require: bool) -> Snapshot {
    Snapshot {
        roles: vec![Role {
            id: "staff".into(),
            key: None,
            name: "Staff".into(),
            description: String::new(),
            is_superuser: false,
            require_two_factor: require,
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        }],
        user_roles: vec![UserRole {
            user_id: "u1".into(),
            role_id: "staff".into(),
        }],
        ..Default::default()
    }
}

pub(crate) async fn with_ann(require: bool) -> (Services, Fakes) {
    let (s, f) = services(snap(require));
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = crate::auth::hash_password(PASSWORD)
        .await
        .unwrap_or_default();
    f.users.add(ann, &["staff"]);
    (s, f)
}

/// Ann signed in (without a code: two-factor is off), as the caller of a request.
pub(crate) async fn ann(s: &Services) -> Caller {
    crate::testing::signed_in(s, "ann@example.com", PASSWORD, from()).await
}

/// Ann signed in with the setup begun (two-factor not on yet): the services, the fakes, Ann and the setup.
pub(crate) async fn ann_in_setup() -> (Services, Fakes, Caller, Enrollment) {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let Ok(e) = s.two_factor.begin(&me).await else {
        panic!("no setup")
    };
    (s, f, me, e)
}

/// Ann signed in with two-factor on, the step of the setup usable again: the services, the fakes, Ann and her secret.
pub(crate) async fn ann_enrolled() -> (Services, Fakes, Caller, String) {
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let (secret, _) = enrolled(&s, &me).await;
    forget_step(&f);
    (s, f, me, secret)
}

/// Turn two-factor on for Ann: the secret and the recovery codes.
pub(crate) async fn enrolled(s: &Services, me: &Caller) -> (String, Vec<String>) {
    let Ok(e) = s.two_factor.begin(me).await else {
        panic!("no setup")
    };
    let code = code_at(&e.secret, AT).unwrap_or_default();
    let Ok((codes, raise)) = s.two_factor.enable(me, &code).await else {
        panic!("not enabled")
    };
    // Her session follows the raise, as the answer renews it (#781).
    assert!(s.auth.renew_raised(me, raise).await.is_ok());
    (e.secret, codes)
}

/// Let the next code of the same step be used again (the clock of the services stands still at `AT`).
pub(crate) fn forget_step(f: &Fakes) {
    if let Ok(mut u) = f.users.users.lock() {
        u[0].totp_last_step = 0;
    }
}

/// The code of the step the setup used up: refused whether the clock is still in that step or
/// has moved on (a test that slows down, or is paused, must not get a fresh code by accident).
pub(crate) fn used_code(f: &Fakes, secret: &str) -> String {
    let step = f
        .users
        .users
        .lock()
        .map(|u| u[0].totp_last_step)
        .unwrap_or(0);
    let at = u64::try_from(step).unwrap_or(0) * totp::STEP_SECS;
    code_at(secret, at).unwrap_or_default()
}

/// The code of the step the services are in (their clock is `AT`).
pub(crate) fn now_code(secret: &str) -> String {
    code_at(secret, AT).unwrap_or_default()
}

/// The field a refusal names (`code`, `password`), or `None` when it is not a field error (such as a 429).
pub(crate) fn field_of<T>(r: ApiResult<T>) -> Option<String> {
    r.err()
        .and_then(|e| e.field_errors().into_iter().next().map(|x| x.field))
}

/// The ids of the session rows the fake store holds, sorted.
pub(crate) fn session_ids(f: &Fakes) -> Vec<String> {
    let mut ids: Vec<String> = f
        .sessions
        .sessions
        .lock()
        .map(|all| all.values().map(|x| x.id.clone()).collect())
        .unwrap_or_default();
    ids.sort();
    ids
}

/// Ann signed in once with each of `codes` (recovery codes or codes of usable steps): one new session per code.
pub(crate) async fn signed_in_with(s: &Services, codes: &[String]) {
    for code in codes {
        let t = s
            .auth
            .login_with("ann@example.com", PASSWORD, Some(code), from())
            .await;
        assert!(t.is_ok(), "{:?}", t.err());
    }
}

/// Ann's token version in the fake store (-1 when it cannot be read).
pub(crate) fn token_version(f: &Fakes) -> i64 {
    f.users
        .users
        .lock()
        .map(|u| u[0].token_version)
        .unwrap_or(-1)
}

/// After a two-factor change by `me` that raised Ann's version from `before` (#781): the version is one higher, only `me`'s session
/// row is left (the others are gone, not only stale), and `me`'s session renews to the raised version.
pub(crate) async fn only_this_session_renews(
    s: &Services,
    f: &Fakes,
    (me, before): (&Caller, i64),
    raise: OwnRaise,
) {
    assert_eq!(token_version(f), before + 1);
    assert_eq!(
        session_ids(f),
        me.session.clone().into_iter().collect::<Vec<_>>()
    );
    let renewed = s.auth.renew_raised(me, raise).await;
    assert!(renewed.is_ok(), "{:?}", renewed.err());
}
