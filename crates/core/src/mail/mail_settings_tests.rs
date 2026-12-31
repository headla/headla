//! Tests of the mail settings: checks of each field and what a patch changes.

use super::*;

fn patch(pairs: &[(&str, Value)]) -> MailPatch {
    let mut p = MailPatch::default();
    for (k, v) in pairs {
        let _ = p.set(k, v);
    }
    p
}

#[test]
fn email_is_ready_with_a_server_and_a_from_address() {
    let mut m = MailSettings::default();
    assert!(!m.is_ready());
    m.host = "smtp.example.com".into();
    assert!(!m.is_ready());
    m.from = "team@example.com".into();
    assert!(m.is_ready());
}

#[test]
fn the_password_is_never_in_the_json_only_whether_it_is_set() {
    let m = MailSettings {
        password_enc: Some("sealed".into()),
        ..Default::default()
    };
    let mut out = Map::new();
    m.add_to_json(&MAIL_FIELDS, &mut out);
    let text = Value::Object(out.clone()).to_string();
    assert!(!text.contains("sealed"), "{text}");
    assert_eq!(out["smtp_password_set"], json!(true));
    let mut none = Map::new();
    m.add_to_json(&["smtp_host"], &mut none);
    assert_eq!(none.len(), 1, "only the visible fields");
}

#[test]
fn from_addresses() {
    for ok in ["team@example.com", "Team <team@example.com>", "  a@b.co "] {
        assert!(check_from(ok).is_ok(), "{ok}");
    }
    assert_eq!(check_from(""), Ok(String::new()));
    for bad in [
        "nobody",
        "a@b",
        "@b.co",
        "a b@c.co",
        "Team <team@example.com",
        "a@b.co\nBcc: x@y.z",
        "a@@b.co",
    ] {
        assert!(check_from(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_change_is_checked_field_by_field() {
    let cur = MailSettings::default();
    let mut errors = vec![];
    let ok = patch(&[
        ("smtp_host", json!(" smtp.example.com ")),
        ("smtp_port", json!(465)),
        ("smtp_security", json!("tls")),
        ("smtp_username", json!("mailer")),
        ("mail_from", json!("Team <team@example.com>")),
    ])
    .apply(&cur, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        (ok.host.as_str(), ok.port, ok.security.as_str()),
        ("smtp.example.com", 465, "tls")
    );
    let mut errors = vec![];
    patch(&[
        ("smtp_host", json!("bad host!")),
        ("smtp_security", json!("ssl")),
        ("smtp_port", json!(0)),
        ("mail_from", json!("nobody")),
    ])
    .apply(&cur, &mut errors);
    let fields: Vec<&str> = errors.iter().map(|e| e.field.as_str()).collect();
    assert_eq!(
        fields,
        ["smtp_host", "mail_from", "smtp_security", "smtp_port"]
    );
}

#[test]
fn reading_the_body_refuses_wrong_types_and_handles_the_password() {
    let mut p = MailPatch::default();
    assert!(p.set("smtp_port", &json!("587")).is_err());
    assert!(p.set("smtp_port", &json!(70000)).is_err());
    assert!(p.set("smtp_host", &json!(5)).is_err());
    assert!(p.set("smtp_password", &json!("")).is_ok());
    assert_eq!(p.password, None, "an empty text leaves the password alone");
    assert!(p.set("smtp_password", &json!("secret")).is_ok());
    assert_eq!(p.password, Some(Some("secret".into())));
    assert!(p.set("smtp_password", &Value::Null).is_ok());
    assert_eq!(p.password, Some(None), "null removes it");
    let removed = p.apply(
        &MailSettings {
            password_enc: Some("x".into()),
            ..Default::default()
        },
        &mut vec![],
    );
    assert_eq!(removed.password_enc, None);
}

#[test]
fn the_password_uses_the_one_grant_column() {
    let p = patch(&[("smtp_password", json!("x")), ("smtp_host", json!("h"))]);
    assert_eq!(p.fields(), vec!["smtp_host", "smtp_password_set"]);
}
