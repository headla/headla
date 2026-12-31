//! Which settings only an administrator changes (issue #1850), and that nobody below one gets a sign-in or a link through the others.
//!
//! Closest existing test: `a_column_grant_does_not_give_the_mail_server_and_still_limits_the_rest` in `mail_tests.rs`, which is about a
//! grant with a column list; its file is near 300 lines, and these go through every setting with the whole grant.

use super::tests::manager;
use super::*;
use crate::testing::{actions, services};
use serde_json::json;

fn patch(v: &Value) -> SettingsPatch {
    SettingsPatch::from_json(v).unwrap()
}

/// The refusal of the setting `field`.
fn only_administrators(field: &str) -> ApiError {
    ApiError::ForbiddenBecause(format!(
        "Only an administrator can change the setting \"{field}\"."
    ))
}

/// A change of each setting that only an administrator makes, with the name its refusal gives.
fn guarded() -> Vec<(&'static str, Value)> {
    vec![
        ("smtp_host", json!({"smtp_host": "mail.evil.example"})),
        ("smtp_port", json!({"smtp_port": 2525})),
        ("smtp_security", json!({"smtp_security": "none"})),
        ("smtp_username", json!({"smtp_username": "eve"})),
        ("smtp_password_set", json!({"smtp_password": "hunter2"})),
        ("mail_from", json!({"mail_from": "eve@evil.example"})),
    ]
}

/// A change of each other setting.
fn open() -> Value {
    json!({
        "project_name": "Shop", "default_language": "de", "default_time_zone": "Europe/Berlin",
        "signin_image_url": "/files/1", "signin_image_side": "left", "password_min_length": 20,
        "check_breached_passwords": true, "two_factor_offer_closed": true, "session_idle_hours": 12,
        "session_absolute_days": 20, "session_unremembered_hours": 8, "account_lock_failures": 8,
        "account_lock_minutes": 20, "keep_camera_data": true,
    })
}

#[tokio::test]
async fn every_setting_a_sign_in_can_be_taken_over_with_is_saved_by_an_administrator_only() {
    let (snap, who) = manager(None);
    let administrator = Caller {
        superuser: true,
        ..who.clone()
    };
    for (field, change) in guarded() {
        let (s, f) = services(snap.clone());
        let mut mixed = change.clone();
        mixed["project_name"] = json!("Taken over");
        for body in [&change, &mixed] {
            let refused = s.settings.update(&patch(body), &who).await;
            assert_eq!(refused.err(), Some(only_administrators(field)), "{body}");
        }
        assert_eq!(actions(&f.log), Vec::<String>::new(), "{field}");
        let (kept, _) = s.settings.get(&who).await.unwrap();
        assert_eq!(kept, Settings::default(), "{field}: nothing is saved");
        let saved = s.settings.update(&patch(&mixed), &administrator).await;
        assert_ne!(saved.unwrap().0.mail, Settings::default().mail, "{field}");
        assert_eq!(actions(&f.log), ["update settings project"], "{field}");
    }
}

#[tokio::test]
async fn the_other_settings_are_saved_with_the_grant_and_by_an_administrator() {
    let (snap, who) = manager(None);
    let open = open();
    // Every setting stands in one of the two lists.
    let settings = open.as_object().unwrap().len() + guarded().len();
    assert_eq!(settings, FIELDS.len());
    for superuser in [false, true] {
        let who = Caller {
            superuser,
            ..who.clone()
        };
        for (field, value) in open.as_object().unwrap() {
            let (s, _) = services(snap.clone());
            let change = patch(&json!({ field: value }));
            let (saved, seen) = s.settings.update(&change, &who).await.unwrap();
            assert_eq!(saved.to_json(&seen)[field], *value, "{field}: {superuser}");
        }
    }
}

#[tokio::test]
async fn a_guarded_setting_sent_as_it_is_counts_as_no_change() {
    let (snap, who) = manager(None);
    let (s, _) = services(snap);
    let same = json!({
        "project_name": "Shop", "smtp_host": " ", "smtp_port": 587, "smtp_security": "starttls",
        "smtp_username": "", "smtp_password": null, "mail_from": "",
    });
    let saved = s.settings.update(&patch(&same), &who).await;
    assert_eq!(saved.unwrap().0.project_name, "Shop");
    // A value that is not valid is no present one; beside a present one, an ordinary field that is not valid is what is wrong.
    let bad = json!({"smtp_host": "no spaces!", "project_name": " "});
    let refused = s.settings.update(&patch(&bad), &who).await;
    assert_eq!(refused.err(), Some(only_administrators("smtp_host")));
    let bad = json!({"smtp_host": "", "project_name": " "});
    let refused = s.settings.update(&patch(&bad), &who).await.err();
    let named = refused.map(|e| e.field_errors()).unwrap_or_default();
    let named: Vec<&str> = named.iter().map(|e| e.field.as_str()).collect();
    assert_eq!(named, ["project_name"]);
    // A saved password is taken away, or written again, by an administrator only: nobody below is told whether they guessed it.
    let sys = Caller::system(None);
    let password = patch(&json!({"smtp_password": "hunter2"}));
    s.settings.update(&password, &sys).await.unwrap();
    for body in [
        json!({"smtp_password": null}),
        json!({"smtp_password": "hunter2"}),
    ] {
        let refused = s.settings.update(&patch(&body), &who).await;
        let want = Some(only_administrators("smtp_password_set"));
        assert_eq!(refused.err(), want, "{body}");
    }
}
