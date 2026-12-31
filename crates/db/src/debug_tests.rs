//! `{:?}` never writes a secret (issue #91): the connection settings hide the password of the
//! database address, the project hides its secret, and a new session and a recovery code hide their digests.

use crate::repositories::{NewSession, Race, RecoveryCode, Renew};
use crate::{DbConfig, Project};

const SECRET: &str = "S3CR3T-sentinel-9f3a";

fn both<T: std::fmt::Debug>(v: &T) -> Vec<String> {
    vec![format!("{v:?}"), format!("{v:#?}")]
}

#[test]
fn the_connection_settings_print_the_address_without_its_password() {
    let cfg = DbConfig {
        database_url: format!(
            "postgres://headla:{SECRET}@db.example.com:5432/headla?sslmode=verify-full"
        ),
        pg_schema: Some("main".into()),
        ca_file: Some("/etc/headla/ca.pem".into()),
        request_limit: crate::REQUEST_LIMIT,
    };
    for shown in both(&cfg) {
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(
            shown.contains("db.example.com") && shown.contains("headla:***"),
            "{shown}"
        );
    }
}

#[test]
fn the_project_a_new_session_and_a_recovery_code_print_without_their_secrets() {
    let project = Project {
        secret: SECRET.into(),
        seeded: true,
    };
    let session = NewSession {
        id: "s1",
        token_hash: SECRET,
        user_id: "u1",
        ttl_secs: 1.5,
        absolute_secs: 2.0,
        absolute_until: Some("2026-12-31T10:00:00Z"),
        persistent: true,
        user_agent: "agent",
        ip_address: Some("10.0.0.1"),
        created: None,
        token_version: 4,
    };
    let code = RecoveryCode {
        id: 1,
        code_hash: SECRET.into(),
    };
    // The save of a person (issue #1156): what it names is shown, but for the password hash.
    let change = crate::PersonChange {
        password_hash: Some(SECRET),
        status: Some("active"),
        ..crate::PersonChange::of("u1")
    };
    for shown in both(&project)
        .into_iter()
        .chain(both(&session))
        .chain(both(&code))
        .chain(both(&change))
    {
        assert!(!shown.contains(SECRET), "a secret was printed: {shown}");
    }
    assert!(both(&project)[0].contains("seeded: true"));
    // A new session shows every other field, in order, the token version too (#573).
    assert_eq!(
        both(&session)[0],
        "NewSession { id: \"s1\", token_hash: \"[redacted]\", user_id: \"u1\", ttl_secs: 1.5, \
         absolute_secs: 2.0, absolute_until: Some(\"2026-12-31T10:00:00Z\"), persistent: true, \
         user_agent: \"agent\", ip_address: Some(\"10.0.0.1\"), created: None, token_version: 4 }"
    );
    assert_eq!(
        both(&change)[0],
        "PersonChange { id: \"u1\", email: None, first_name: None, last_name: None, \
         password_hash: Some(\"[redacted]\"), status: Some(\"active\"), accepts_invite: false, proven_address: None }"
    );
}

// Issue #1398. The closest test is the one above, which holds the secrets of what is stored; it is at the function length limit.
#[test]
fn a_renewal_and_a_raced_use_print_without_their_digests() {
    // The renewal of a session (issue #418) names two digests.
    let renew = Renew {
        old_hash: SECRET,
        new_hash: SECRET,
        ttl_secs: 1.0,
        idle_secs: 1.0,
        grace_secs: 20.0,
        version: 4,
    };
    let race = Race {
        token_hash: SECRET,
        user_agent: "agent",
        idle_secs: 1.0,
        version: 4,
    };
    assert_eq!(
        both(&renew)[0],
        "Renew { old_hash: \"[redacted]\", new_hash: \"[redacted]\", ttl_secs: 1.0, idle_secs: 1.0, grace_secs: 20.0, version: 4 }"
    );
    assert_eq!(
        both(&race)[0],
        "Race { token_hash: \"[redacted]\", user_agent: \"agent\", idle_secs: 1.0, version: 4 }"
    );
}
