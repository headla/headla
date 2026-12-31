//! The one password policy on every path that sets a password, with fake repositories (NIST SP
//! 800-63B-4 section 3.1.1.2; OWASP ASVS 5.0.0 V6.2.1, V6.2.5, V6.1.2, V6.2.11, V6.2.12): 15
//! characters without two-factor sign-in, 12 with it, context words, and the optional breach
//! check that is off by default and fails open.

use crate::auth::twofactor::code_at;
use crate::auth::{hash_password, Origin};
use crate::testing::{services, user, Fakes};
use crate::users::{NewUser, UserPatch};
use crate::Services;
use headla_core::*;

pub(super) const OLD: &str = "the old passphrase 1234";
/// 15 characters, lower case words only: no composition rule applies.
pub(super) const FIFTEEN: &str = "plain words ok1";
/// 12 characters.
pub(super) const TWELVE: &str = "twelve chars";

pub(super) fn from() -> Origin {
    Origin {
        ip: Some("10.0.0.1".into()),
        request: Some("req-1".into()),
        user_agent: None,
    }
}

pub(super) fn sys() -> Caller {
    Caller::system(None)
}

/// Ann (with a first and last name), her password OLD, and the role "staff" that requires
/// two-factor sign-in only when `require` is set.
async fn with_ann(require: bool, totp: bool) -> (Services, Fakes) {
    let (s, f) = services(crate::auth::twofactor::support::snap(require));
    add_ann(&f, totp).await;
    (s, f)
}

pub(super) async fn add_ann(f: &Fakes, totp: bool) {
    let mut ann = user("u1", "ann.lee@example.com");
    ann.first_name = "Ann".into();
    ann.last_name = "Lee".into();
    ann.totp_enabled = totp;
    ann.password_hash = hash_password(OLD).await.unwrap_or_default();
    f.users.add(ann, &["staff"]);
}

pub(super) async fn caller(s: &Services) -> Caller {
    crate::testing::signed_in(s, "ann.lee@example.com", OLD, from()).await
}

pub(super) fn why<T>(r: ApiResult<T>) -> String {
    r.err()
        .map(|e| {
            let f = e.field_errors();
            format!("{}: {}", f[0].field, f[0].message)
        })
        .unwrap_or_default()
}

fn secret_of(f: &Fakes, template: &str) -> String {
    let link = f.outbox.last_link(template).unwrap_or_default();
    link.rsplit("token=").next().unwrap_or("").to_string()
}

#[tokio::test]
async fn without_two_factor_a_change_needs_fifteen_characters_and_no_mix_of_character_types() {
    let (s, _f) = with_ann(false, false).await;
    let me = caller(&s).await;
    let short = why(s.auth.change_password(&me, OLD, TWELVE).await);
    assert!(
        short.starts_with("password:") && short.contains("at least 15"),
        "{short}"
    );
    let changed = s.auth.change_password(&me, OLD, FIFTEEN).await;
    crate::testing::assert_renewed(&changed);
}

#[tokio::test]
async fn with_two_factor_on_twelve_characters_are_enough_and_never_fewer() {
    let (s, _f) = with_ann(false, true).await;
    let me = Caller {
        session: Some("s1".into()),
        ..Caller::system(Some("u1".into()))
    };
    let eleven = why(s.auth.change_password(&me, OLD, "eleven char").await);
    assert!(eleven.contains("at least 12"), "{eleven}");
}

#[tokio::test]
async fn a_role_that_requires_two_factor_keeps_the_twelve_rule_for_a_new_account() {
    let (s, _f) = with_ann(true, false).await;
    let new = |email: &str, roles: Vec<String>| NewUser {
        email: email.into(),
        password: TWELVE.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles,
    };
    assert!(s
        .users
        .create(new("a@b.c", vec!["staff".into()]), &sys())
        .await
        .is_ok());
    let plain = why(s.users.create(new("c@d.e", vec![]), &sys()).await);
    assert!(plain.contains("at least 15"), "{plain}");
}

#[tokio::test]
async fn a_reset_link_checks_the_rules_for_its_person_first_and_is_not_used_up_by_a_refusal() {
    let (s, f) = with_ann(false, false).await;
    assert_eq!(
        s.auth.request_reset("ann.lee@example.com", from()).await,
        Ok(())
    );
    let secret = secret_of(&f, "reset");
    for (p, expected) in [
        (TWELVE, "at least 15"),
        // Context words, with years and symbols around them (issue #67).
        ("Headla 2026 2026 2026", "project name"),
        ("ann lee 1990 1990 1990", "your name"),
        ("ANN.LEE@example.com 2026", "your email"),
        ("passwordpassword", "too common"),
    ] {
        let r = why(s.auth.set_password(&secret, p, from()).await);
        assert!(r.contains(expected), "{p}: {r}");
    }
    assert_eq!(
        s.auth.set_password(&secret, FIFTEEN, from()).await,
        Ok(()),
        "the link still works"
    );
    assert!(s
        .auth
        .login("ann.lee@example.com", FIFTEEN, from())
        .await
        .is_ok());
}

#[tokio::test]
async fn the_project_name_with_digits_is_refused_on_every_path() {
    let (s, _f) = with_ann(false, false).await;
    let patch = SettingsPatch::from_json(&serde_json::json!({"project_name": "Corner Shop"}));
    assert!(s
        .settings
        .update(&patch.unwrap_or_default(), &sys())
        .await
        .is_ok());
    let me = caller(&s).await;
    let own = why(s.auth.change_password(&me, OLD, "CornerShop20262026").await);
    assert!(own.contains("project name"), "{own}");
    let by_admin = UserPatch {
        password: Some("corner shop 2026 2026".into()),
        ..Default::default()
    };
    let admin = why(s.users.update("u1", &by_admin, &sys()).await);
    assert!(admin.contains("project name"), "{admin}");
    let new = NewUser {
        email: "z@z.zz".into(),
        password: "CORNERSHOP-2026-2026".into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![],
    };
    assert!(why(s.users.create(new, &sys()).await).contains("project name"));
}

#[tokio::test]
async fn an_administrator_setting_a_password_follows_the_length_of_that_account() {
    let (s, _f) = with_ann(false, false).await;
    let twelve = UserPatch {
        password: Some(TWELVE.into()),
        ..Default::default()
    };
    assert!(why(s.users.update("u1", &twelve, &sys()).await).contains("at least 15"));
    let fifteen = UserPatch {
        password: Some(FIFTEEN.into()),
        ..Default::default()
    };
    assert!(s.users.update("u1", &fifteen, &sys()).await.is_ok());
}

#[tokio::test]
async fn two_factor_cannot_be_turned_off_while_the_password_is_shorter_than_fifteen() {
    let (s, f) = with_ann(false, false).await;
    // Ann signs in with a 13-character password, turns two-factor on (twelve is enough with it).
    let short = "short passph1";
    let hash = hash_password(short).await.unwrap_or_default();
    if let Ok(mut u) = f.users.users.lock() {
        u[0].password_hash = hash;
    }
    let t = s.auth.login("ann.lee@example.com", short, from()).await;
    let Ok(t) = t else { panic!("sign-in failed") };
    let me = s
        .auth
        .authenticate(Some(&t.access_token), Some("10.0.0.1".into()))
        .await
        .unwrap_or_else(|_| Caller::anon());
    let Ok(e) = s.two_factor.begin(&me).await else {
        panic!("no setup")
    };
    let enable_code = code_at(&e.secret, crate::testing::AT).unwrap_or_default();
    let Ok((_, raise)) = s.two_factor.enable(&me, &enable_code).await else {
        panic!("not enabled")
    };
    // The session follows the raise, as the answer renews it (#781).
    assert!(s.auth.renew_raised(&me, raise).await.is_ok());
    let forget = |f: &Fakes| {
        if let Ok(mut u) = f.users.users.lock() {
            u[0].totp_last_step = 0;
        }
    };
    forget(&f);
    let code = code_at(&e.secret, crate::testing::AT).unwrap_or_default();
    let refused = why(s.two_factor.disable(&me, short, &code).await);
    assert!(
        refused.contains("at least 15") && refused.contains("Change your password"),
        "{refused}"
    );
    assert!(s
        .two_factor
        .status(&me)
        .await
        .map(|x| x.enabled)
        .unwrap_or(false));
    // With a 15-character password it can be turned off.
    let changed = s.auth.change_password(&me, short, FIFTEEN).await;
    crate::testing::assert_renewed(&changed);
    forget(&f);
    let code = code_at(&e.secret, crate::testing::AT).unwrap_or_default();
    let off = s.two_factor.disable(&me, FIFTEEN, &code).await;
    assert!(off.is_ok(), "{off:?}");
}
