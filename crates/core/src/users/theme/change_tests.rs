//! What a change of the theme preferences names, leaves and refuses.
// New: the closest tests, in `mod_tests.rs`, are about a choice and a custom theme given together; these are about a change that
// names only one of the two.

use super::super::Base;
use super::*;
use serde_json::json;

fn with_colours(choice: Choice) -> Preferences {
    Preferences {
        choice,
        custom: Some(CustomTheme::from_base(Base::Light)),
    }
}

fn change(body: Value) -> ThemeChange {
    ThemeChange::parse(&body).unwrap()
}

#[test]
fn a_change_names_only_what_the_body_names_and_keeps_the_rest() {
    let dark = CustomTheme::from_base(Base::Dark);
    let choice = json!({"theme": "dark"});
    let colours = json!({"custom_theme": dark.export()});
    let removed = json!({"custom_theme": null});
    let light = with_colours(Choice::Light);
    for (body, want) in [
        (&choice, with_colours(Choice::Dark)),
        (
            &colours,
            Preferences {
                custom: Some(dark),
                ..light.clone()
            },
        ),
        (
            &removed,
            Preferences {
                custom: None,
                ..light.clone()
            },
        ),
    ] {
        assert!(ThemeChange::named_in(body), "{body}");
        assert_eq!(change(body.clone()).apply(&light), Ok(want), "{body}");
        assert_eq!(&change(body.clone()).named(), body, "the log");
    }
    let other = json!({"language": "ar"});
    assert!(!ThemeChange::named_in(&other));
    assert_eq!(change(other.clone()), ThemeChange::default());
    assert_eq!(change(other).named(), json!({}));
}

#[test]
fn custom_needs_colours_after_the_change() {
    let custom = change(json!({"theme": "custom"}));
    assert_eq!(
        custom.apply(&with_colours(Choice::Light)),
        Ok(with_colours(Choice::Custom))
    );
    let removed = change(json!({"custom_theme": null}));
    for refused in [
        custom.apply(&Preferences::default()),
        removed.apply(&with_colours(Choice::Custom)),
    ] {
        assert_eq!(refused.unwrap_err().field_errors()[0].field, "custom_theme");
    }
}

#[test]
fn a_bad_value_is_refused_even_when_it_is_named_alone() {
    let mut weak = CustomTheme::from_base(Base::Light).export();
    weak["colours"]["text"] = json!("#e0e0e0");
    for bad in [
        json!({"theme": null}),
        json!({"theme": "sepia"}),
        json!({"custom_theme": weak}),
        json!({"custom_theme": "red"}),
    ] {
        assert!(ThemeChange::parse(&bad).is_err(), "{bad}");
    }
}
