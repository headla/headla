//! `Origin` makes the callers that sign-in routes record: address, `User-Agent` and request reference reach the activity record.
//!
//! Closest existing test: `setup_makes_the_first_superuser_with_a_hashed_password` in `setup/setup_tests.rs`, which
//! reads the same fields through setup only; `Origin` itself has no test, so these are plain unit tests.

use super::Origin;

fn origin() -> Origin {
    Origin {
        ip: Some("9.9.9.9".into()),
        request: Some("req-1".into()),
        user_agent: Some("Agent/4.0".into()),
    }
}

#[test]
fn an_anonymous_caller_keeps_address_agent_and_request() {
    let c = origin().anonymous_caller();
    assert_eq!(c.user, None);
    assert_eq!(c.ip.as_deref(), Some("9.9.9.9"));
    assert_eq!(c.agent.as_deref(), Some("Agent/4.0"));
    assert_eq!(c.request.as_deref(), Some("req-1"));
}

#[test]
fn a_known_caller_keeps_address_agent_and_request() {
    let c = origin().caller_for("u7");
    assert_eq!(c.user.as_deref(), Some("u7"));
    assert_eq!(c.ip.as_deref(), Some("9.9.9.9"));
    assert_eq!(c.agent.as_deref(), Some("Agent/4.0"));
    assert_eq!(c.request.as_deref(), Some("req-1"));
}
