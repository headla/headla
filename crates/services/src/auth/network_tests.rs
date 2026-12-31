//! The address list of a role with fake repositories (issue #1173): every way to get or use a token is refused from outside, and a
//! refusal leaves the session as it was. The same through the router and PostgreSQL: `crates/server/tests/role_addresses.rs`; that
//! file is in another crate, whose tests the merge gate does not run for a change here.
//!
//! The closest tests are those of the renewal (`renewal_tests.rs`, near the 300-line limit) and of the API tokens
//! (`api_tokens_tests.rs`). Their people hold no role, or no role with a list, so they cannot be extended.

use super::{hash_password, Origin, Renewal, Tokens};
use crate::testing::{actions, from, logs, role, services, user, Fakes};
use crate::Services;
use headla_core::*;

const PASSWORD: &str = "open sesame please";
pub(super) const INSIDE: &str = "203.0.113.5";
pub(super) const OUTSIDE: &str = "198.51.100.7";
const AGENT: &str = "curl/8.4.0";

/// Ann, who holds the role `held` ("office": 203.0.113.0/24 only, "root": the same for the administrator, "open": no list, "based":
/// no list, but based on "office", whose list binds it too, issue #1197).
pub(super) async fn with_ann(held: &str) -> (Services, Fakes) {
    let listed = |id: &str, superuser| Role {
        ip_allow: vec!["203.0.113.0/24".into()],
        ..role(id, superuser)
    };
    let based = Role {
        based_on: Some("office".into()),
        ..role("based", false)
    };
    let member = UserRole {
        user_id: "u1".into(),
        role_id: held.into(),
    };
    let (s, f) = services(Snapshot {
        roles: vec![
            listed("office", false),
            listed("root", true),
            role("open", false),
            based,
        ],
        user_roles: vec![member],
        ..Default::default()
    });
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = hash_password(PASSWORD).await.unwrap_or_default();
    f.users.add(ann, &[held]);
    (s, f)
}

async fn sign_in(s: &Services, ip: &str) -> ApiResult<Tokens> {
    let from = Origin {
        user_agent: Some(AGENT.into()),
        ..from(ip)
    };
    s.auth.login("ann@example.com", PASSWORD, from).await
}

/// The refusal: a 403 whose reason does not say what the list holds.
pub(super) fn refused<T: std::fmt::Debug>(answer: &ApiResult<T>) -> bool {
    let Err(ApiError::ForbiddenBecause(why)) = answer else {
        return false;
    };
    why == "Your role can't be used from this address."
}

#[tokio::test]
async fn an_access_token_is_refused_from_outside_and_from_an_address_that_is_not_known() {
    for held in ["office", "root", "based"] {
        let (s, f) = with_ann(held).await;
        let t = sign_in(&s, INSIDE).await.unwrap();
        let (logged, _capture) = logs::capture();
        let caller = |ip: Option<&str>| {
            let ip = ip.map(String::from);
            s.auth.authenticate(Some(&t.access_token), ip)
        };
        let inside = caller(Some(INSIDE)).await.unwrap();
        assert_eq!(inside.ip.as_deref(), Some(INSIDE), "{held}");
        assert_eq!(logs::names(&logged), Vec::<String>::new(), "{held}");
        for ip in [Some(OUTSIDE), None, Some("unknown")] {
            let answer = caller(ip).await;
            assert!(refused(&answer), "{held} from {ip:?}: {answer:?}");
        }
        assert_eq!(logs::names(&logged), ["role_address_refused"; 3], "{held}");
        // A refused request is no use of the session (issue #1255): it ends when it would have ended without that request.
        let idle = s.auth.timeouts.get().await.idle_secs() as i64;
        f.sessions.advance(idle - 60);
        assert!(refused(&caller(Some(OUTSIDE)).await), "{held}");
        f.sessions.advance(120);
        let late = caller(Some(INSIDE)).await;
        assert!(
            matches!(late, Err(ApiError::InvalidToken)),
            "{held}: {late:?}"
        );
    }
    let (s, _f) = with_ann("open").await;
    let t = sign_in(&s, OUTSIDE).await.unwrap();
    let open = s.auth.authenticate(Some(&t.access_token), None).await;
    assert!(open.is_ok(), "no list: {open:?}");
}

#[tokio::test]
async fn an_api_token_is_refused_from_outside_its_roles_list() {
    let (s, f) = with_ann("open").await;
    let root = Caller::system(None);
    for (role, ip, works) in [
        ("office", INSIDE, true),
        ("office", OUTSIDE, false),
        ("open", OUTSIDE, true),
        ("based", INSIDE, true),
        ("based", OUTSIDE, false),
    ] {
        let made = s.api_tokens.create("CI", role, None, &root).await.unwrap();
        let answer = s
            .auth
            .authenticate(Some(&made.secret), Some(ip.into()))
            .await;
        assert_eq!(refused(&answer), !works, "{role} from {ip}: {answer:?}");
        let seen = answer.ok().and_then(|c| c.ip);
        assert_eq!(seen.as_deref(), works.then_some(ip), "{role}");
        // Only a call that was let in is recorded as a use of the token (issue #1255).
        let uses = std::mem::take(&mut *f.api_tokens.touched.lock().unwrap());
        assert_eq!(uses.contains(&made.token.id), works, "{role} from {ip}");
    }
}

#[tokio::test]
async fn a_sign_in_from_outside_makes_no_session_and_is_no_sign_in() {
    let (s, f) = with_ann("office").await;
    let answer = sign_in(&s, OUTSIDE).await;
    assert!(refused(&answer), "{answer:?}");
    assert!(f.sessions.sessions.lock().unwrap().is_empty());
    let log = actions(&f.log);
    assert!(!log.iter().any(|a| a.starts_with("login")), "{log:?}");
    // The person proved who they are, so the refusals count as no wrong password: the right address still works.
    for _ in 0..PER_EMAIL.free + 1 {
        assert!(refused(&sign_in(&s, OUTSIDE).await));
    }
    assert!(sign_in(&s, INSIDE).await.is_ok());
}

#[tokio::test]
async fn a_renewal_from_outside_is_refused_and_leaves_the_session_as_it_was() {
    let (s, _f) = with_ann("office").await;
    let t = sign_in(&s, INSIDE).await.unwrap();
    let gate = |ip| s.auth.renewal_gate(ip);
    // Whose token it is can be asked first, from an allowed address, and uses nothing up (issue #1251).
    let session = s
        .auth
        .authenticate(Some(&t.access_token), Some(INSIDE.into()));
    let session = session.await.unwrap().session;
    let asked = gate(Some(INSIDE)).await.unwrap();
    let ann = asked.person_of(&t.refresh_token).await.unwrap().unwrap();
    assert_eq!((ann.user.as_deref(), ann.session), (Some("u1"), session));
    assert!(asked.person_of("made up").await.unwrap().is_none());
    // As often as unknown tokens would lock the address: a refusal here is no guess.
    for _ in 0..PER_IP.free + 1 {
        let asked = gate(Some(OUTSIDE)).await.unwrap();
        let asked = asked.person_of(&t.refresh_token).await.map(|_| ());
        assert!(refused(&asked), "{asked:?}");
        let answer = gate(Some(OUTSIDE)).await.unwrap();
        let answer = answer.refresh(&t.refresh_token).await;
        assert!(refused(&answer), "{answer:?}");
    }
    let nowhere = gate(None).await.unwrap().refresh(&t.refresh_token).await;
    assert!(refused(&nowhere), "{nowhere:?}");
    let browser = gate(Some(OUTSIDE)).await.unwrap();
    let browser = browser
        .refresh_in_browser(&t.refresh_token, Some(AGENT))
        .await;
    assert!(refused(&browser), "{browser:?}");
    let inside = gate(Some(INSIDE)).await.unwrap();
    let next = inside
        .refresh_in_browser(&t.refresh_token, Some(AGENT))
        .await;
    assert!(matches!(next, Ok(Renewal::New(_))), "{next:?}");
    // The cookie that renewal replaced: within the race grace it gives an access token, but not outside.
    let raced = gate(Some(OUTSIDE)).await.unwrap();
    let raced = raced
        .refresh_in_browser(&t.refresh_token, Some(AGENT))
        .await;
    assert!(refused(&raced), "{raced:?}");
    // The refusal did not use the grace up: the browser still gets its access token from inside.
    let back = gate(Some(INSIDE)).await.unwrap();
    let back = back.refresh_in_browser(&t.refresh_token, Some(AGENT)).await;
    assert!(matches!(back, Ok(Renewal::Raced(_))), "{back:?}");
}
