//! `{:?}` never writes a secret (issue #91; Rust API Guidelines C-DEBUG; OWASP Logging Cheat Sheet,
//! "Data to exclude"; ASVS 5.0.0 V16.2.5): the core types that hold a hash, a sealed value or a
//! password print `[redacted]` for it, in both the one-line and the pretty form.

use crate::*;

const SECRET: &str = "S3CR3T-sentinel-9f3a";

fn clean(shown: &[String]) {
    for s in shown {
        assert!(!s.contains(SECRET), "a secret was printed: {s}");
    }
}

fn both<T: std::fmt::Debug>(v: &T) -> Vec<String> {
    vec![format!("{v:?}"), format!("{v:#?}")]
}

#[test]
fn a_user_prints_without_its_password_hash_and_its_two_factor_secret() {
    let user = User {
        id: "u1".into(),
        email: "ann@example.com".into(),
        password_hash: SECRET.into(),
        totp_secret_enc: Some(SECRET.into()),
        ..Default::default()
    };
    let shown = both(&user);
    clean(&shown);
    assert!(
        shown[0].contains("u1") && shown[0].contains("ann@example.com"),
        "{}",
        shown[0]
    );
    assert!(shown[0].contains("[redacted]"));
}

#[test]
fn a_session_a_stored_token_and_a_link_print_without_their_digests() {
    let session = Session {
        token_hash: SECRET.into(),
        id: "s1".into(),
        user_id: "u1".into(),
        valid: true,
        user_agent: "Firefox".into(),
        ip_address: Some("10.0.0.1".into()),
        created: "2026-12-01T10:00:00Z".into(),
        last_active: "2026-12-01T11:00:00Z".into(),
        absolute_until: "2026-12-31T10:00:00Z".into(),
        persistent: true,
        token_version: 3,
    };
    let shown = both(&session);
    clean(&shown);
    // Every other field is shown, in order, the token version too (#573).
    assert_eq!(
        shown[0],
        "Session { token_hash: \"[redacted]\", id: \"s1\", user_id: \"u1\", valid: true, \
         user_agent: \"Firefox\", ip_address: Some(\"10.0.0.1\"), created: \"2026-12-01T10:00:00Z\", \
         last_active: \"2026-12-01T11:00:00Z\", absolute_until: \"2026-12-31T10:00:00Z\", \
         persistent: true, token_version: 3 }"
    );
    let link = NewLink {
        token_hash: SECRET.into(),
        user_id: "u1".into(),
        purpose: "invite".into(),
        ttl_secs: 60,
        payload: String::new(),
    };
    clean(&both(&link));
    let stored = StoredToken {
        token: ApiToken {
            id: "t1".into(),
            name: "build".into(),
            role: "editor".into(),
            prefix: "hl_abc".into(),
            created: String::new(),
            expires: None,
            last_used: None,
            status: "active".into(),
        },
        hash: SECRET.into(),
        person: Some("u1".into()),
    };
    let shown = both(&stored);
    clean(&shown);
    assert!(shown[0].contains("build"), "{}", shown[0]);
}

#[test]
fn the_email_settings_print_without_the_password_in_either_form() {
    let settings = MailSettings {
        host: "smtp.example.com".into(),
        password_enc: Some(SECRET.into()),
        ..Default::default()
    };
    let shown = both(&settings);
    clean(&shown);
    assert!(shown[0].contains("smtp.example.com"));
    let patch = MailPatch {
        password: Some(Some(SECRET.into())),
        ..Default::default()
    };
    clean(&both(&patch));
}
