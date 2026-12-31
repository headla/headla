//! A stored session row becomes the `Session` the list and the renewal read, field for field.
//!
//! New file: no test builds a `Row` yet. The closest test, `the_project_a_new_session_and_a_recovery_code_print_without_their_secrets`
//! in `crates/db/src/debug_tests.rs`, cannot be extended: `Row` is private to the session repository, so only a module inside
//! it can build one.

use super::Row;
use headla_core::Session;

#[test]
fn a_row_gives_a_session_with_every_field_the_token_version_too() {
    let row = Row {
        token_hash: "digest-1".into(),
        id: "s1".into(),
        user_id: "u1".into(),
        valid: true,
        persistent: true,
        user_agent: "Firefox".into(),
        ip_address: Some("10.0.0.1".into()),
        created: "2026-12-01T10:00:00Z".into(),
        last_active: "2026-12-01T11:00:00Z".into(),
        absolute_until: "2026-12-31T10:00:00Z".into(),
        token_version: 7,
    };
    let session = Session::from(row);
    assert_eq!(session.token_hash, "digest-1");
    assert_eq!(session.id, "s1");
    assert_eq!(session.user_id, "u1");
    assert!(session.valid);
    assert!(session.persistent);
    assert_eq!(session.user_agent, "Firefox");
    assert_eq!(session.ip_address.as_deref(), Some("10.0.0.1"));
    assert_eq!(session.created, "2026-12-01T10:00:00Z");
    assert_eq!(session.last_active, "2026-12-01T11:00:00Z");
    assert_eq!(session.absolute_until, "2026-12-31T10:00:00Z");
    assert_eq!(session.token_version, 7);
}
