//! What a choice puts on the page and in the copy for the first paint.

use super::*;

fn prefs(choice: Choice, custom: Option<CustomTheme>) -> Preferences {
    Preferences { choice, custom }
}

#[test]
fn each_choice_has_its_attributes() {
    assert_eq!(parts(&prefs(Choice::System, None)).0, "system");
    assert_eq!(parts(&prefs(Choice::Light, None)).1, "light");
    assert_eq!(parts(&prefs(Choice::Dark, None)).1, "dark");
    // The theme a person made rides on their base, so the stylesheet picks the right tokens and `color-scheme`.
    let custom = CustomTheme::from_base(Base::Dark);
    let (choice, theme, vars) = parts(&prefs(Choice::Custom, Some(custom)));
    assert_eq!((choice, theme), ("custom", "dark"));
    assert!(vars.iter().any(|(n, _)| n == "--primary"));
    // A custom choice with no theme falls back to following the system, and a kept theme is not applied under another choice.
    assert_eq!(parts(&prefs(Choice::Custom, None)).1, "system");
    assert!(parts(&prefs(
        Choice::Light,
        Some(CustomTheme::from_base(Base::Dark))
    ))
    .2
    .is_empty());
}

#[test]
fn the_copy_for_the_first_paint_is_what_the_script_reads() {
    let text = copy_of(&prefs(
        Choice::Custom,
        Some(CustomTheme::from_base(Base::Light)),
    ));
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    assert_eq!(
        (v["choice"].as_str(), v["base"].as_str()),
        (Some("custom"), Some("light"))
    );
    for pair in v["vars"].as_array().into_iter().flatten() {
        let (name, value) = (
            pair[0].as_str().unwrap_or(""),
            pair[1].as_str().unwrap_or(""),
        );
        assert!(
            headla_core::users::theme::colour::is_token_name(name)
                && headla_core::users::theme::colour::is_token_value(value),
            "{name}: {value}"
        );
    }
    let plain: Value =
        serde_json::from_str(&copy_of(&prefs(Choice::Dark, None))).unwrap_or_default();
    assert_eq!(plain, json!({"choice": "dark", "base": "dark", "vars": []}));
}

fn wire(theme: &str, custom: Value) -> headla_wire::users::Preferences {
    headla_wire::users::Preferences {
        theme: theme.into(),
        custom_theme: custom,
        ..headla_wire::users::Preferences::default()
    }
}

#[test]
fn the_preferences_of_the_profile_are_read_and_a_bad_answer_follows_the_system() {
    let theme = CustomTheme::from_base(Base::Dark).export();
    let p = from_wire(&wire("custom", theme));
    assert_eq!(p.choice, Choice::Custom);
    assert_eq!(from_wire(&wire("dark", Value::Null)).choice, Choice::Dark);
    for bad in [
        wire("", Value::Null),
        wire("sepia", Value::Null),
        wire("custom", Value::Null),
        wire("custom", json!({"base": "dark"})),
    ] {
        assert_eq!(from_wire(&bad), Preferences::default(), "{bad:?}");
    }
}
