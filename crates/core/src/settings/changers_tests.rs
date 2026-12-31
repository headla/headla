//! Who changes each setting. The closest tests are those of `settings_tests.rs`, which are about the values of the settings; that every
//! setting is refused or saved for each caller is tested in `crates/services/src/settings/administrator_tests.rs`.

use super::*;
use crate::mail::settings::MAIL_FIELDS;
use serde_json::{json, Value};

fn refused(current: &Settings, body: Value) -> Option<&'static str> {
    let patch = SettingsPatch::from_json(&body).unwrap();
    patch.for_administrators(current)
}

#[test]
fn every_setting_says_who_changes_it_and_why() {
    let names: Vec<&str> = CHANGERS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, FIELDS, "one line for each setting, in its order");
    for (name, changer) in CHANGERS {
        let (Grant(why) | Administrator(why)) = changer;
        assert!(why.ends_with('.'), "{name} gives no reason");
    }
}

#[test]
fn the_mail_server_and_a_setting_that_is_not_known_are_an_administrators() {
    let guarded: Vec<&str> = FIELDS
        .into_iter()
        .filter(|f| needs_administrator(f))
        .collect();
    assert_eq!(guarded, MAIL_FIELDS);
    assert!(needs_administrator("a_setting_of_tomorrow"));
}

#[test]
fn only_another_value_is_a_change() {
    let mut current = Settings::default();
    current.mail.host = "smtp.example.com".into();
    let same = json!({"smtp_host": " smtp.example.com ", "smtp_port": 587, "smtp_password": null});
    assert_eq!(refused(&current, same), None);
    let ordinary = json!({"project_name": "", "smtp_port": 587});
    assert_eq!(refused(&current, ordinary), None);
    for (body, field) in [
        (json!({"smtp_host": ""}), "smtp_host"),
        (json!({"smtp_host": "a b"}), "smtp_host"),
        (
            json!({"smtp_port": 587, "smtp_security": "tls"}),
            "smtp_security",
        ),
        (json!({"smtp_password": "x"}), "smtp_password_set"),
    ] {
        assert_eq!(refused(&current, body.clone()), Some(field), "{body}");
    }
    current.mail.password_enc = Some("v2:sealed".into());
    for body in [
        json!({"smtp_password": null}),
        json!({"smtp_password": "x"}),
    ] {
        let named = refused(&current, body.clone());
        assert_eq!(named, Some("smtp_password_set"), "{body}");
    }
    assert_eq!(refused(&current, json!({"smtp_password": ""})), None);
}
