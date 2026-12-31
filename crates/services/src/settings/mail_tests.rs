//! The email settings and the test email: the password is sealed and never
//! shown or written to the log, the columns are private, and a test email is a queued job.

use super::*;
use crate::testing::{actions, calling, grant, role, services};
use headla_access::column_forbidden;
use headla_secrets::SecretBox;
use serde_json::json;

fn patch(v: Value) -> SettingsPatch {
    SettingsPatch::from_json(&v).unwrap_or_default()
}

fn snapshot() -> Snapshot {
    Snapshot {
        roles: vec![role("manager", false)],
        user_roles: vec![UserRole {
            user_id: "m".into(),
            role_id: "manager".into(),
        }],
        grants: vec![
            grant("manager", "headla:settings", "select", "allow"),
            grant("manager", "headla:settings", "update", "allow"),
        ],
        ..Default::default()
    }
}

fn manager() -> Caller {
    Caller {
        user: Some("m".into()),
        roles: vec!["manager".into()],
        superuser: false,
        ip: None,
        request: Some("req-1".into()),
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    }
}

/// The mail server is changed by administrators only (issue #1850).
fn administrator() -> Caller {
    Caller {
        superuser: true,
        ..manager()
    }
}

fn smtp() -> Value {
    json!({
        "smtp_host": "smtp.example.com",
        "smtp_port": 465,
        "smtp_security": "tls",
        "smtp_username": "mailer",
        "smtp_password": "hunter2-secret",
        "mail_from": "Team <team@example.com>",
    })
}

#[tokio::test]
async fn the_password_is_stored_sealed_and_never_shown_or_logged() {
    let (s, f) = services(snapshot());
    let who = administrator();
    let (saved, _) = s
        .settings
        .update(&patch(smtp()), &who)
        .await
        .unwrap_or_default();
    // Stored: sealed with a key from the server secret, not the text.
    let sealed = saved.mail.password_enc.clone().unwrap_or_default();
    assert!(
        sealed.starts_with("v2:") && !sealed.contains("hunter2"),
        "{sealed}"
    );
    let key = SecretBox::new(b"0123456789abcdef0123456789abcdef", "smtp-password");
    assert_eq!(key.open(&sealed).as_deref(), Ok("hunter2-secret"));
    // Shown: only that one is set.
    let (current, seen) = s.settings.get(&who).await.unwrap_or_default();
    let shown = current.to_json(&seen);
    assert_eq!(shown["smtp_password_set"], json!(true));
    assert_eq!(shown["smtp_host"], "smtp.example.com");
    assert!(
        !shown.to_string().contains("hunter2") && !shown.to_string().contains("v2:"),
        "{shown}"
    );
    // Logged: that it changed, not what it is.
    let log = format!("{:?}", f.log.lock().map(|l| l.clone()).unwrap_or_default());
    assert!(!log.contains("hunter2") && !log.contains("v2:"), "{log}");
    assert!(
        log.contains("smtp_password"),
        "the change is recorded: {log}"
    );
    assert_eq!(actions(&f.log), vec!["update settings project"]);
}

#[tokio::test]
async fn the_email_settings_are_private_to_those_with_the_grant() {
    let (s, _f) = services(snapshot());
    let _ = s.settings.update(&patch(smtp()), &administrator()).await;
    let (anon, seen) = s.settings.get(&Caller::anon()).await.unwrap_or_default();
    let shown = anon.to_json(&seen);
    for key in MAIL_FIELDS {
        assert!(shown.get(key).is_none(), "{key} is public");
    }
    let nobody = s
        .settings
        .update(
            &patch(json!({"smtp_host": "evil.example"})),
            &Caller::anon(),
        )
        .await;
    assert!(nobody.is_err());
}

#[tokio::test]
async fn a_column_grant_does_not_give_the_mail_server_and_still_limits_the_rest() {
    let mut write = grant("manager", "headla:settings", "update", "allow");
    write.columns = Some(vec!["smtp_host".into()]);
    let snap = Snapshot {
        grants: vec![write],
        ..snapshot()
    };
    let (s, f) = services(snap);
    let host = s
        .settings
        .update(&patch(json!({"smtp_host": "smtp.example.com"})), &manager())
        .await;
    assert_eq!(
        host.err(),
        Some(ApiError::ForbiddenBecause(
            "Only an administrator can change the setting \"smtp_host\".".into()
        ))
    );
    let password = s
        .settings
        .update(&patch(json!({"smtp_password": "x"})), &manager())
        .await;
    assert_eq!(
        password.err(),
        Some(column_forbidden("smtp_password_set", "headla:settings"))
    );
    assert_eq!(actions(&f.log), Vec::<String>::new());
}

#[tokio::test]
async fn the_password_can_be_replaced_kept_and_removed() {
    let (s, _f) = services(snapshot());
    let who = administrator();
    let sealed = |s: &Settings| s.mail.password_enc.clone();
    let (a, _) = s
        .settings
        .update(&patch(smtp()), &who)
        .await
        .unwrap_or_default();
    // A change that leaves the password out keeps it.
    let (b, _) = s
        .settings
        .update(&patch(json!({"smtp_port": 25})), &who)
        .await
        .unwrap_or_default();
    assert_eq!(sealed(&a), sealed(&b));
    let (c, _) = s
        .settings
        .update(&patch(json!({"smtp_password": "another one"})), &who)
        .await
        .unwrap_or_default();
    assert_ne!(sealed(&b), sealed(&c));
    let (d, _) = s
        .settings
        .update(&patch(json!({"smtp_password": null})), &who)
        .await
        .unwrap_or_default();
    assert_eq!(sealed(&d), None);
    let long = s
        .settings
        .update(&patch(json!({"smtp_password": "x".repeat(257)})), &who)
        .await;
    assert!(
        matches!(&long, Err(ApiError::Invalid(e)) if e[0].message == "At most 256 characters."),
        "{long:?}"
    );
    let (most, _) = s
        .settings
        .update(&patch(json!({"smtp_password": "x".repeat(256)})), &who)
        .await
        .unwrap_or_default();
    assert!(sealed(&most).is_some());
}

#[tokio::test]
async fn bad_email_settings_are_refused_field_by_field() {
    let (s, _f) = services(snapshot());
    let bad = s
        .settings
        .update(
            &patch(json!({"smtp_host": "no spaces!", "smtp_port": 0, "mail_from": "nobody"})),
            &administrator(),
        )
        .await
        .err()
        .map(|e| {
            e.field_errors()
                .into_iter()
                .map(|f| f.field)
                .collect::<Vec<_>>()
        });
    assert_eq!(
        bad,
        Some(vec![
            "smtp_host".to_string(),
            "mail_from".to_string(),
            "smtp_port".to_string()
        ])
    );
}

#[tokio::test]
async fn a_test_email_is_a_queued_message_and_needs_the_right_to_change_settings() {
    let (s, f) = services(snapshot());
    let who = manager();
    assert_eq!(s.settings.send_test("me@example.com", &who).await, Ok(()));
    assert_eq!(
        f.outbox.queued(),
        vec![("me@example.com".to_string(), "test".to_string())]
    );
    let refused = s
        .settings
        .send_test("me@example.com", &Caller::anon())
        .await;
    assert_eq!(refused, Err(ApiError::Forbidden));
    let bad = s.settings.send_test("not an address", &who).await;
    let fields = bad.err().map(|e| e.field_errors()).unwrap_or_default();
    assert_eq!(fields.first().map(|e| e.field.as_str()), Some("email"));
    f.outbox.set_ready(false);
    let not_set_up = s.settings.send_test("me@example.com", &who).await;
    assert!(
        matches!(not_set_up, Err(ApiError::Conflict(_))),
        "{not_set_up:?}"
    );
    assert_eq!(f.outbox.queued().len(), 1, "nothing more was queued");
}

// Closest existing test: `a_test_email_is_a_queued_message_and_needs_the_right_to_change_settings`, whose person holds the whole grant and
// which is near 40 lines; this one tries three column lists (issue #1140).
#[tokio::test]
async fn a_test_email_needs_a_grant_on_every_email_setting() {
    let sent = |columns: Vec<String>| async move {
        let mut write = grant("manager", "headla:settings", "update", "allow");
        write.columns = Some(columns);
        let (s, f) = services(Snapshot {
            grants: vec![write],
            ..snapshot()
        });
        let answer = s.settings.send_test("me@example.com", &manager()).await;
        (answer, f.outbox.queued().len())
    };
    let email: Vec<String> = MAIL_FIELDS.iter().map(|f| f.to_string()).collect();
    let refused = |field: &str| (Err(column_forbidden(field, "headla:settings")), 0);
    assert_eq!(
        sent(vec!["project_name".into()]).await,
        refused(MAIL_FIELDS[0])
    );
    let last = MAIL_FIELDS[MAIL_FIELDS.len() - 1];
    assert_eq!(
        sent(email[..email.len() - 1].to_vec()).await,
        refused(last),
        "one email setting is missing"
    );
    assert_eq!(sent(email).await, (Ok(()), 1));
}

// Closest existing test: `the_password_is_stored_sealed_and_never_shown_or_logged`, where every host may be called.
#[tokio::test]
async fn a_mail_server_that_the_operator_has_not_listed_is_refused_at_its_field() {
    let s = calling(&services(snapshot()).1, "smtp.example.com");
    let save = async |host: &str| {
        let host = patch(json!({ "smtp_host": host }));
        let saved = s.settings.update(&host, &administrator()).await;
        let field = |e: ApiError| e.field_errors()[0].field.clone();
        saved.map(|(now, _)| now.mail.host).map_err(field)
    };
    assert_eq!(
        save("smtp.example.com").await,
        Ok("smtp.example.com".into())
    );
    assert_eq!(save("mail.evil.test").await, Err("smtp_host".into()));
    assert_eq!(save("").await, Ok(String::new()));
}
