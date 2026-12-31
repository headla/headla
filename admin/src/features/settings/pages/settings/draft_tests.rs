//! The one draft of the Settings page: what it holds when nothing is typed, and the one change it sends for all sections.

use super::*;

fn saved() -> Settings {
    Settings {
        project_name: Some("Headla Demo".into()),
        default_language: Some("en".into()),
        signin_image_url: Some(None),
        signin_image_side: Some("right".into()),
        password_min_length: Some(15),
        check_breached_passwords: Some(false),
        session_idle_hours: Some(24),
        session_absolute_days: Some(30),
        session_unremembered_hours: Some(12),
        account_lock_failures: Some(10),
        account_lock_minutes: Some(15),
        keep_camera_data: Some(false),
        ..super::super::email::tests::saved()
    }
}

fn body(c: &SettingsChange) -> serde_json::Value {
    serde_json::to_value(c).unwrap_or_default()
}

#[test]
fn a_draft_made_from_the_saved_settings_changes_nothing() {
    let draft = Draft::from_saved(&saved());
    assert!(!is_dirty(&saved(), &draft));
    assert!(changes(&saved(), &draft).is_empty());
}

#[test]
fn changes_in_several_sections_leave_in_one_change() {
    let mut draft = Draft::from_saved(&saved());
    draft.name = "Shop".into();
    draft.min_length = "20".into();
    draft.session[0] = "2".into();
    // Not a number: it goes as typed, for the server to refuse with its message (review of #412).
    draft.lock[0] = "x".into();
    draft.mail.host = "mail.example.com".into();
    draft.picture = "/media/a.jpg".into();
    draft.side = "left".into();
    draft.camera = true;
    assert!(is_dirty(&saved(), &draft));
    assert_eq!(
        body(&changes(&saved(), &draft)),
        serde_json::json!({
            "project_name": "Shop",
            "password_min_length": 20,
            "session_idle_hours": 2,
            "account_lock_failures": "x",
            "smtp_host": "mail.example.com",
            "signin_image_url": "/media/a.jpg",
            "signin_image_side": "left",
            "keep_camera_data": true
        })
    );
}

#[test]
fn an_emptied_picture_is_sent_as_no_picture() {
    let with = Settings {
        signin_image_url: Some(Some("/media/a.jpg".into())),
        ..saved()
    };
    let mut draft = Draft::from_saved(&with);
    draft.picture = String::new();
    assert_eq!(
        body(&changes(&with, &draft)),
        serde_json::json!({"signin_image_url": null})
    );
}

#[test]
fn a_typed_password_makes_the_draft_dirty_and_is_not_part_of_the_saved_settings() {
    let mut draft = Draft::from_saved(&saved());
    assert_eq!(draft.password, "");
    draft.password = "hunter2".into();
    assert!(is_dirty(&saved(), &draft));
    assert_eq!(
        body(&changes(&saved(), &draft)),
        serde_json::json!({"smtp_password": "hunter2"})
    );
}

#[test]
fn what_a_person_may_not_see_is_never_sent() {
    let public = Settings {
        project_name: Some("A".into()),
        default_language: Some("en".into()),
        ..Settings::default()
    };
    let mut draft = Draft::from_saved(&public);
    draft.min_length = "20".into();
    draft.session[1] = "3".into();
    draft.mail.host = "x".into();
    draft.camera = true;
    assert!(changes(&public, &draft).is_empty());
}

#[test]
fn the_public_settings_are_the_ones_the_server_calls_public() {
    for key in [
        "project_name",
        "default_language",
        "default_time_zone",
        "signin_image_url",
        "signin_image_side",
    ] {
        assert!(is_public(key), "{key}");
    }
    for key in [
        "password_min_length",
        "session_idle_hours",
        "smtp_host",
        "mail_from",
        "keep_camera_data",
    ] {
        assert!(!is_public(key), "{key}");
    }
}

// Closest test: `the_public_settings_are_the_ones_the_server_calls_public` above, which holds the names of the form against the server's list
// as well; this one is about the list of a grant (issue #1249), whose name for the mail password is another.
#[test]
fn every_setting_of_the_form_is_named_in_a_grant_by_a_field_the_server_knows() {
    let keys = [
        "project_name",
        "default_language",
        "default_time_zone",
        "password_min_length",
        "check_breached_passwords",
        "session_idle_hours",
        "session_absolute_days",
        "session_unremembered_hours",
        "account_lock_failures",
        "account_lock_minutes",
        "smtp_host",
        "smtp_port",
        "smtp_security",
        "smtp_username",
        "smtp_password",
        "mail_from",
        "signin_image_url",
        "signin_image_side",
        "keep_camera_data",
    ];
    for key in keys {
        assert!(
            headla_core::settings::FIELDS.contains(&grant_name(key)),
            "{key}"
        );
    }
    assert_eq!(grant_name("smtp_password"), "smtp_password_set");
}
