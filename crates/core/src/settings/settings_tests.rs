//! Tests of the settings rules: public and private fields, each check, and what a
//! change does.

use super::*;

fn patch(v: Value) -> SettingsPatch {
    SettingsPatch::from_json(&v).unwrap_or_default()
}

fn fields_of(e: ApiError) -> Vec<String> {
    e.field_errors().into_iter().map(|f| f.field).collect()
}

#[test]
fn public_and_private_fields_cover_every_setting() {
    let mut all: Vec<&str> = PUBLIC_FIELDS
        .iter()
        .chain(PRIVATE_FIELDS.iter())
        .copied()
        .collect();
    all.sort_unstable();
    let mut want = FIELDS.to_vec();
    want.sort_unstable();
    assert_eq!(all, want);
    let json = Settings::default().to_json(&FIELDS);
    assert_eq!(json.as_object().map(|o| o.len()), Some(FIELDS.len()));
}

#[test]
fn json_holds_only_the_visible_fields() {
    let s = Settings::default();
    let public = s.to_json(&PUBLIC_FIELDS);
    assert_eq!(public["project_name"], "Headla");
    assert!(public.get("password_min_length").is_none(), "{public}");
    assert_eq!(public["signin_image_url"], Value::Null);
}

#[test]
fn languages() {
    for ok in ["en", "de", "pt-BR", "fil", "zh-CN"] {
        assert!(valid_language(ok), "{ok}");
    }
    for bad in [
        "", "e", "english", "EN", "en_US", "en-us", "en-USA", "-", "en-",
    ] {
        assert!(!valid_language(bad), "{bad}");
    }
}

#[test]
fn picture_addresses() {
    assert_eq!(
        check_picture(Some(" /media/a.jpg ")),
        Ok(Some("/media/a.jpg".into()))
    );
    assert_eq!(check_picture(Some("")), Ok(None));
    assert_eq!(check_picture(None), Ok(None));
    assert!(check_picture(Some("javascript:alert(1)")).is_err());
    assert!(check_picture(Some("//evil.example/a.png")).is_err());
    assert!(check_picture(Some("https://x/a b.png")).is_err());
    assert!(check_picture(Some(&format!("/{}", "a".repeat(MAX_PICTURE_URL_LEN)))).is_err());
}

#[test]
fn a_valid_change_is_applied_and_trimmed() {
    let p = patch(json!({"project_name": "  Shop  ", "default_language": "de",
                         "default_time_zone": "Asia/Rangoon",
                         "signin_image_side": "left", "password_min_length": 20,
                         "check_breached_passwords": true,
                         "two_factor_offer_closed": true, "keep_camera_data": true,
                         "signin_image_url": "/media/a.jpg"}));
    let out = p.apply(&Settings::default()).unwrap_or_default();
    assert_eq!(out.project_name, "Shop");
    assert_eq!(
        (
            out.default_language.as_str(),
            out.signin_image_side.as_str()
        ),
        ("de", "left")
    );
    assert_eq!(
        (out.password_min_length, out.signin_image_url.as_deref()),
        (20, Some("/media/a.jpg"))
    );
    assert!(out.check_breached_passwords);
    assert!(
        !Settings::default().check_breached_passwords,
        "off unless asked for"
    );
    // The offer to require two-factor sign-in of administrators (issue #1513) is open until somebody answers it.
    assert!(out.two_factor_offer_closed);
    assert!(!Settings::default().two_factor_offer_closed);
    // The old name a browser reports is kept as the zone it links to (issue #109); no zone is set until one is chosen.
    assert_eq!(out.default_time_zone.as_deref(), Some("Asia/Yangon"));
    assert_eq!(Settings::default().default_time_zone, None);
    // A photo loses its camera data unless the project asks to keep them (issue #1515).
    assert!(out.keep_camera_data);
    assert!(!Settings::default().keep_camera_data);
    assert_eq!(p.fields().len(), 9);
    assert!(patch(json!({})).fields().is_empty());
}

#[test]
fn every_invalid_field_is_named() {
    let p = patch(json!({"project_name": "  ", "default_language": "xx_YY",
                         "default_time_zone": "Mars/Base",
                         "signin_image_url": "javascript:x", "signin_image_side": "top",
                         "password_min_length": 14}));
    let e = p.apply(&Settings::default());
    let fields = e.err().map(fields_of).unwrap_or_default();
    assert_eq!(
        fields,
        [
            "project_name",
            "default_language",
            "default_time_zone",
            "signin_image_url",
            "signin_image_side",
            "password_min_length"
        ]
    );
    let long =
        patch(json!({"project_name": "x".repeat(MAX_NAME_LEN + 1), "password_min_length": 500}));
    assert_eq!(
        long.apply(&Settings::default())
            .err()
            .map(fields_of)
            .unwrap_or_default(),
        ["project_name", "password_min_length"]
    );
}

#[test]
fn the_picture_can_go_back_to_the_artwork() {
    let current = Settings {
        signin_image_url: Some("/a.png".into()),
        ..Settings::default()
    };
    let out = patch(json!({"signin_image_url": null}))
        .apply(&current)
        .unwrap_or_default();
    assert_eq!(out.signin_image_url, None);
    // The default time zone goes back to none (each browser's own) the same way.
    let zoned = Settings {
        default_time_zone: Some("Europe/Berlin".into()),
        ..Settings::default()
    };
    let out = patch(json!({"default_time_zone": null}))
        .apply(&zoned)
        .unwrap_or_default();
    assert_eq!(out.default_time_zone, None);
}

#[test]
fn a_body_of_the_wrong_shape_is_reported_by_field() {
    let e = SettingsPatch::from_json(
        &json!({"project_name": 7, "password_min_length": "ten", "colour": "red",
                "check_breached_passwords": "yes", "two_factor_offer_closed": 1,
                "keep_camera_data": "no"}),
    );
    let mut fields = e.err().map(fields_of).unwrap_or_default();
    fields.sort();
    assert_eq!(
        fields,
        [
            "check_breached_passwords",
            "colour",
            "keep_camera_data",
            "password_min_length",
            "project_name",
            "two_factor_offer_closed"
        ]
    );
    assert!(SettingsPatch::from_json(&json!([1])).is_err());
    assert!(SettingsPatch::from_json(&json!({"password_min_length": -1})).is_err());
}

#[cfg(feature = "server")]
#[test]
fn tokens_are_long_and_unique() {
    let (a, b) = (random_token(), random_token());
    assert_eq!(a.len(), 64);
    assert_ne!(a, b);
}

#[test]
fn the_minimum_length_is_fifteen_to_one_hundred_twenty_eight() {
    // NIST SP 800-63B-4 section 3.1.1.2 (issue #66): the project may ask for more than 15, never less.
    assert_eq!(Settings::default().password_min_length, 15);
    for (n, ok) in [
        (11, false),
        (12, false),
        (14, false),
        (15, true),
        (128, true),
        (129, false),
    ] {
        let out = patch(json!({ "password_min_length": n })).apply(&Settings::default());
        assert_eq!(out.is_ok(), ok, "{n}");
    }
}
