//! The list of sessions and signing them out, with fake repositories.

use crate::auth::reauth::Proof;
use crate::auth::Origin;
use crate::testing::{services, user, Fakes};
use crate::Services;
use headla_core::*;

const PASSWORD: &str = "open sesame please";
const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0";
const CHROME: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

fn from(ip: &str, agent: &str) -> Origin {
    Origin {
        ip: Some(ip.into()),
        request: None,
        user_agent: Some(agent.into()),
    }
}

/// Ann and Bob, both with a password.
async fn with_people() -> (Services, Fakes) {
    let (s, f) = services(Snapshot::default());
    let hash = crate::auth::hash_password(PASSWORD)
        .await
        .unwrap_or_default();
    for (id, email) in [("u1", "ann@example.com"), ("u2", "bob@example.com")] {
        let mut u = user(id, email);
        u.password_hash = hash.clone();
        f.users.add(u, &[]);
    }
    (s, f)
}

/// The proof an own sign-out asks for.
fn proof() -> Proof<'static> {
    Proof {
        password: PASSWORD,
        code: "",
    }
}

async fn sign_in(s: &Services, email: &str, ip: &str, agent: &str) -> Caller {
    let t = s.auth.login(email, PASSWORD, from(ip, agent)).await;
    let Ok(t) = t else { panic!("sign-in failed") };
    s.auth
        .authenticate(Some(&t.access_token), None)
        .await
        .unwrap_or_else(|_| Caller::anon())
}

#[tokio::test]
async fn the_list_names_the_device_and_marks_this_session() {
    let (s, _f) = with_people().await;
    let _first = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let me = sign_in(&s, "ann@example.com", "10.0.0.2", CHROME).await;
    let _bob = sign_in(&s, "bob@example.com", "10.0.0.3", FIREFOX).await;
    let list = s.sessions.list_own(&me).await.unwrap_or_default();
    assert_eq!(list.len(), 2, "only Ann's sessions");
    let devices: Vec<&str> = list.iter().map(|i| i.device.as_str()).collect();
    assert!(devices.contains(&"Firefox on Linux") && devices.contains(&"Chrome on macOS"));
    let mine = list.iter().find(|i| i.current);
    assert_eq!(
        mine.map(|i| i.ip_address.clone()),
        Some(Some("10.0.0.2".into()))
    );
    assert_eq!(list.iter().filter(|i| i.current).count(), 1);
    assert!(list
        .iter()
        .all(|i| i.created.ends_with('Z') && !i.last_active.is_empty()));
}

#[tokio::test]
async fn one_session_can_be_signed_out_and_its_tokens_stop_at_once() {
    let (s, _f) = with_people().await;
    let first = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let me = sign_in(&s, "ann@example.com", "10.0.0.2", CHROME).await;
    let id = first.session.clone().unwrap_or_default();
    assert!(s.sessions.end("u1", &id, (&me, proof())).await.is_ok());
    assert!(matches!(
        s.sessions.end("u1", &id, (&me, proof())).await,
        Err(ApiError::NotFound(_))
    ));
    let left = s.sessions.list_own(&me).await.unwrap_or_default();
    assert_eq!(left.len(), 1);
    assert!(left[0].current);
}

#[tokio::test]
async fn nobody_manages_another_persons_sessions_without_the_grant() {
    let (s, _f) = with_people().await;
    let ann = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let bob = sign_in(&s, "bob@example.com", "10.0.0.3", FIREFOX).await;
    let id = ann.session.clone().unwrap_or_default();
    assert!(matches!(
        s.sessions.list_for("u1", &bob).await,
        Err(ApiError::Forbidden)
    ));
    assert!(matches!(
        s.sessions.end("u1", &id, (&bob, proof())).await,
        Err(ApiError::Forbidden)
    ));
    assert!(matches!(
        s.sessions.end_all("u1", (&bob, proof())).await,
        Err(ApiError::Forbidden)
    ));
    // An administrator may; "current" is not marked on someone else's list.
    let admin = Caller::system(None);
    let list = s.sessions.list_for("u1", &admin).await.unwrap_or_default();
    assert_eq!(list.len(), 1);
    assert!(!list[0].current);
    assert!(s
        .sessions
        .end_all("u1", (&admin, Proof::default()))
        .await
        .is_ok());
    assert!(s
        .sessions
        .list_for("u1", &admin)
        .await
        .map(|l| l.is_empty())
        .unwrap_or(false));
    assert!(s.sessions.list_for("nobody", &admin).await.is_err());
}

#[tokio::test]
async fn sign_out_everywhere_ends_this_session_too() {
    let (s, f) = with_people().await;
    let _first = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let me = sign_in(&s, "ann@example.com", "10.0.0.2", CHROME).await;
    assert_eq!(s.sessions.end_all("u1", (&me, proof())).await.ok(), Some(2));
    let after = s.sessions.list_own(&me).await.unwrap_or_default();
    assert!(after.is_empty());
    // The cleanup after a raised token version (#573) removes every row of that person, and only theirs.
    let _again = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let _bob = sign_in(&s, "bob@example.com", "10.0.0.3", FIREFOX).await;
    super::remove_rows(f.sessions.as_ref(), "u1", None).await;
    let rows = |id: &str| {
        let all = f
            .sessions
            .sessions
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default();
        all.values().filter(|r| r.user_id == id).count()
    };
    assert_eq!((rows("u1"), rows("u2")), (0, 1));
}

#[tokio::test]
async fn ending_your_own_sessions_asks_for_the_password_again() {
    // OWASP ASVS 5.0.0 V7.5.2: "having authenticated again with at least one factor".
    let (s, _f) = with_people().await;
    let first = sign_in(&s, "ann@example.com", "10.0.0.1", FIREFOX).await;
    let me = sign_in(&s, "ann@example.com", "10.0.0.2", CHROME).await;
    let id = first.session.clone().unwrap_or_default();
    for given in [
        Proof::default(),
        Proof {
            password: "wrong password",
            code: "",
        },
    ] {
        let one = s.sessions.end("u1", &id, (&me, given)).await;
        let all = s.sessions.end_all("u1", (&me, given)).await;
        for r in [one.err(), all.err()] {
            let fields = r.map(|e| e.field_errors()).unwrap_or_default();
            assert_eq!(fields.first().map(|e| e.field.as_str()), Some("password"));
        }
    }
    assert_eq!(
        s.sessions.list_own(&me).await.map(|l| l.len()).ok(),
        Some(2)
    );
    assert!(s.sessions.end("u1", &id, (&me, proof())).await.is_ok());
}
