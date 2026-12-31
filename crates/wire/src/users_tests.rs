//! Tests of the user shapes: each is read and written as the server wrote it.

use super::*;
use crate::testing::round_trip;

/// What the server answered, recorded.
const USER: &str = r#"{"id":"3f2a","email":"mara@example.com","first_name":"Mara","last_name":"Lindqvist","roles":["editor"],"status":"active","last_access":"2026-11-26T10:00:00+00:00"}"#;
const INVITED: &str = r#"{"id":"9c1d","email":"new@example.com","first_name":"","last_name":"","roles":[],"status":"invited","last_access":null}"#;
const ME: &str = r#"{"id":"3f2a","email":"mara@example.com","first_name":"Mara","last_name":"Lindqvist","roles":["editor"],"status":"active","last_access":null,"superuser":false,"mail_ready":true,"two_factor":false,"two_factor_required":false,"two_factor_setup_required":false,"admin_access":true,"password_min_length":15,"can_manage":{"schema":false,"users":true,"roles":false,"activity":true,"settings":false,"tokens":false,"jobs":false,"webhooks":false},"preferences":{"theme":"dark","custom_theme":null,"language":"ar","time_zone":"Asia/Yangon","text_size":"large","font":"atkinson"}}"#;

#[test]
fn the_email_of_a_person_is_found_by_id() {
    let users: Vec<User> = vec![serde_json::from_str(USER).unwrap()];
    assert_eq!(email_of(&users, "3f2a"), Some("mara@example.com"));
    assert_eq!(email_of(&users, "gone"), None);
    assert_eq!(email_of(&[], "3f2a"), None);
}

#[test]
fn an_area_is_allowed_by_its_name() {
    let me: Me = serde_json::from_str(ME).unwrap();
    assert!(me.can_manage.allows("users") && me.can_manage.allows("activity"));
    assert!(!me.can_manage.allows("schema") && !me.can_manage.allows("jobs"));
    assert!(!me.can_manage.allows("everything") && !me.can_manage.allows(""));
}

#[test]
fn a_person_is_read_and_written_as_the_server_wrote_them() {
    let u: User = round_trip(USER);
    assert_eq!(
        (u.state(), u.held(), u.last_sign_in()),
        (
            "active",
            &["editor".to_string()][..],
            Some("2026-11-26T10:00:00+00:00")
        )
    );
    let invited: User = round_trip(INVITED);
    // Never signed in is `null`, which is not the same as a time the caller may not read.
    assert_eq!(invited.last_access, Some(None));
    assert_eq!((invited.last_sign_in(), invited.held().len()), (None, 0));
}

// Closest test: `a_person_is_read_and_written_as_the_server_wrote_them`, whose two people show every field; here the caller may not read
// some (issue #1142), and what is left out must stay so when it is written again.
#[test]
fn a_person_with_hidden_fields_is_read_and_called_by_what_is_shown() {
    let bare: User = round_trip(r#"{"id":"3f2a"}"#);
    assert_eq!((bare.address(), bare.state(), bare.name()), ("", "", None));
    assert_eq!((bare.last_sign_in(), bare.held().len()), (None, 0));
    let last: User = round_trip(r#"{"id":"3f2a","last_name":"Lindqvist"}"#);
    assert_eq!(last.full_name().as_deref(), Some("Lindqvist"));
    let unnamed: User =
        round_trip(r#"{"id":"3f2b","email":"a@b.c","first_name":" ","last_name":""}"#);
    assert_eq!(
        (unnamed.full_name(), unnamed.name().as_deref()),
        (None, Some("a@b.c"))
    );
    let mara: User = serde_json::from_str(USER).unwrap();
    assert_eq!(
        (mara.name().as_deref(), mara.address()),
        (Some("Mara Lindqvist"), "mara@example.com")
    );
    let people = [
        last,
        unnamed,
        User {
            id: "x".into(),
            ..User::default()
        },
    ];
    let called = |id: &str| email_or_name(&people, id);
    assert_eq!(
        called("3f2a").as_deref(),
        Some("Lindqvist"),
        "no email to read"
    );
    assert_eq!(called("3f2b").as_deref(), Some("a@b.c"));
    assert_eq!((called("x"), called("gone")), (None, None));
    assert_eq!(
        email_or_name(&[mara], "3f2a").as_deref(),
        Some("mara@example.com")
    );
}

#[test]
fn the_signed_in_person_is_the_person_and_what_the_admin_needs() {
    let me: Me = round_trip(ME);
    assert_eq!(me.user.address(), "mara@example.com");
    assert!(me.mail_ready && me.can_manage.users && !me.can_manage.schema);
    assert!(me.admin_access);
    assert_eq!(
        (me.password_min_length, me.preferences.theme.as_str()),
        (15, "dark")
    );
    assert!(me.preferences.custom_theme.is_null());
    assert_eq!(me.preferences.language.as_deref(), Some("ar"));
    assert_eq!(me.preferences.time_zone.as_deref(), Some("Asia/Yangon"));
    assert_eq!(
        (
            me.preferences.text_size.as_str(),
            me.preferences.font.as_str()
        ),
        ("large", "atkinson")
    );
}

#[test]
fn what_is_missing_from_an_answer_is_the_default() {
    let me: Me = serde_json::from_str(r#"{"id":"u","email":"e"}"#).unwrap();
    assert!(!me.superuser && !me.can_manage.jobs);
    assert_eq!(me.preferences, Preferences::default());
    assert_eq!(me.preferences.theme, "system");
}

#[test]
fn a_body_leaves_out_what_it_does_not_set() {
    let new = NewUser {
        email: "a@b.c".into(),
        roles: vec!["r".into()],
        ..NewUser::default()
    };
    assert_eq!(
        serde_json::to_string(&new).unwrap(),
        r#"{"email":"a@b.c","first_name":"","last_name":"","roles":["r"]}"#
    );
    let change = UserChange {
        roles: Some(vec![]),
        ..UserChange::default()
    };
    assert_eq!(serde_json::to_string(&change).unwrap(), r#"{"roles":[]}"#);
    let prefs = PreferencesChange {
        theme: "dark".into(),
        custom_theme: None,
    };
    assert_eq!(
        serde_json::to_string(&prefs).unwrap(),
        r#"{"theme":"dark"}"#
    );
    let arabic = LanguageChange {
        language: Some("ar".into()),
    };
    assert_eq!(
        serde_json::to_string(&arabic).unwrap(),
        r#"{"language":"ar"}"#
    );
    let browser = serde_json::to_string(&LanguageChange::default()).unwrap();
    assert_eq!(browser, r#"{"language":null}"#);
    let removed = PreferencesChange {
        theme: "light".into(),
        custom_theme: Some(Value::Null),
    };
    assert_eq!(
        serde_json::to_string(&removed).unwrap(),
        r#"{"theme":"light","custom_theme":null}"#
    );
}
