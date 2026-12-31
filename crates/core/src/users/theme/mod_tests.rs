//! The choice of theme and the preferences a request or the database can hold.

use super::*;
use serde_json::json;

#[test]
fn the_choice_has_four_words_and_the_default_follows_the_system() {
    let ids: Vec<&str> = Choice::ALL.iter().map(|c| c.id()).collect();
    assert_eq!(ids, vec!["system", "light", "dark", "custom"]);
    assert_eq!(Choice::default(), Choice::System);
    for c in Choice::ALL {
        assert_eq!(Choice::from_id(c.id()), Some(c));
    }
    assert_eq!(Choice::from_id("sepia"), None);
    assert_eq!(Choice::from_id("Dark"), None);
}

#[test]
fn preferences_need_a_known_choice_and_a_custom_theme_for_custom() {
    let ok = Preferences::parse(&json!("dark"), &Value::Null);
    assert_eq!(
        ok,
        Ok(Preferences {
            choice: Choice::Dark,
            custom: None
        })
    );
    for bad in [json!("sepia"), json!(3), json!(null), json!("")] {
        assert!(Preferences::parse(&bad, &Value::Null).is_err(), "{bad}");
    }
    assert!(
        Preferences::parse(&json!("custom"), &Value::Null).is_err(),
        "custom with no colours"
    );
    let theme = CustomTheme::from_base(Base::Light).export();
    let custom = Preferences::parse(&json!("custom"), &theme);
    assert_eq!(custom.as_ref().map(|p| p.choice), Ok(Choice::Custom));
    assert_eq!(custom.map(|p| p.custom_json()), Ok(theme.clone()));
    // A theme can be kept while another choice is made.
    assert!(Preferences::parse(&json!("light"), &theme).is_ok_and(|p| p.custom.is_some()));
}

#[test]
fn a_custom_theme_that_fails_contrast_is_not_stored_whatever_the_choice() {
    let mut theme = CustomTheme::from_base(Base::Light).export();
    theme["colours"]["text"] = json!("#e0e0e0");
    for choice in ["custom", "light", "system"] {
        let refused = Preferences::parse(&json!(choice), &theme);
        assert!(refused.is_err(), "{choice}");
    }
}

// New: the tests above are about `parse`, which refuses; what is stored is never refused, only left out.
#[test]
fn a_stored_theme_that_no_longer_passes_is_left_out_and_the_choice_stays() {
    let good = CustomTheme::from_base(Base::Light);
    let mut weak = good.export();
    weak["colours"]["text"] = json!("#e0e0e0");
    let read = |choice: &str, custom: &Value| {
        let p = Preferences::stored(choice, custom);
        (p.choice, p.custom)
    };
    assert_eq!(read("dark", &weak), (Choice::Dark, None));
    assert_eq!(read("custom", &weak), (Choice::System, None));
    assert_eq!(read("custom", &Value::Null), (Choice::System, None));
    assert_eq!(read("sepia", &Value::Null), (Choice::System, None));
    let export = good.export();
    assert_eq!(read("custom", &export), (Choice::Custom, Some(good)));
}
