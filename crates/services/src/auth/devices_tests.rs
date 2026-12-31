//! New-device notices: the first sign-in is silent, a second browser is reported,
//! a known browser is not, and without email nothing is queued.

use super::Origin;
use crate::testing::{services, user, Fakes};
use crate::Services;
use headla_core::*;

fn from(agent: Option<&str>) -> Origin {
    Origin {
        ip: Some("203.0.113.9".into()),
        request: None,
        user_agent: agent.map(String::from),
    }
}

async fn with_ann() -> (Services, Fakes) {
    let (s, f) = services(Snapshot::default());
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = crate::auth::hash_password("open sesame 1")
        .await
        .unwrap_or_default();
    f.users.add(ann, &[]);
    (s, f)
}

async fn sign_in(s: &Services, agent: Option<&str>) {
    let r = s
        .auth
        .login("ann@example.com", "open sesame 1", from(agent))
        .await;
    assert!(r.is_ok());
}

#[tokio::test]
async fn only_a_second_new_browser_is_reported_and_with_what_the_person_needs_to_know() {
    let (s, f) = with_ann().await;
    sign_in(&s, Some("Firefox/130")).await;
    assert!(f.outbox.queued().is_empty(), "the first device is not news");
    sign_in(&s, Some("Firefox/130")).await;
    assert!(f.outbox.queued().is_empty(), "a known device is not news");
    sign_in(&s, Some("Safari/17")).await;
    assert_eq!(
        f.outbox.queued(),
        vec![("ann@example.com".to_string(), "new_sign_in".to_string())]
    );
    let mail = f.outbox.first();
    assert_eq!(
        mail.vars.get("device").map(String::as_str),
        Some("Safari/17")
    );
    assert_eq!(mail.vars.get("ip").map(String::as_str), Some("203.0.113.9"));
    assert!(mail.vars["when"].ends_with(" UTC"));
    sign_in(&s, Some("Safari/17")).await;
    assert_eq!(f.outbox.queued().len(), 1, "told once");
    // Issue #1001: once the person chose a time zone, the next notice says when in it.
    f.users.choose_zone("u1", "Asia/Yangon");
    sign_in(&s, Some("Chrome/129")).await;
    crate::testing::assert_says_when_in_yangon(&f, "new_sign_in");
}

#[tokio::test]
async fn no_user_agent_and_no_email_mean_no_notice_and_the_sign_in_still_works() {
    let (s, f) = with_ann().await;
    sign_in(&s, None).await;
    sign_in(&s, None).await;
    sign_in(&s, Some("Firefox/130")).await;
    f.outbox.set_ready(false);
    sign_in(&s, Some("Chrome/129")).await;
    assert!(f.outbox.queued().is_empty());
}
