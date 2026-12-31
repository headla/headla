//! A custom theme: it starts as a built-in theme and passes every pair, a pair below its minimum is reported with the colours that
//! decide it, a theme with anything but the eight `#rrggbb` colours is refused (CSS injection included), and it exports and imports.

use super::super::tokens::builtin;
use super::*;
use serde_json::json;

fn set(theme: &CustomTheme, name: &str, value: &str) -> CustomTheme {
    let mut t = theme.clone();
    t.colours.insert(name.to_string(), value.to_string());
    t
}

#[test]
fn a_custom_theme_starts_as_the_light_or_the_dark_theme_and_passes_every_pair() {
    for base in [Base::Light, Base::Dark] {
        let theme = CustomTheme::from_base(base);
        assert_eq!(theme.failures(), vec![], "{base:?}");
        assert!(theme.check().is_ok());
        assert_eq!(theme.colours.len(), NAMES.len());
    }
}

#[test]
fn the_tokens_are_the_base_with_the_overrides_and_nothing_a_person_typed() {
    let theme = set(&CustomTheme::from_base(Base::Light), "accent", "#7b2cbf");
    let t = theme.tokens();
    assert_eq!(t.get("--primary").map(String::as_str), Some("#7b2cbf"));
    assert_eq!(
        t.get("--radius-md"),
        builtin(false).get("--radius-md"),
        "tokens that are not colours stay the base's"
    );
    // The words of a disabled box follow the theme's own text and surface, as dimmed text does (issue #1155).
    let night = set(&set(&theme, "text", "#ffffff"), "surface", "#101010").tokens();
    assert_eq!(night.get("--ink-disabled"), night.get("--gray-6"));
    assert_ne!(
        night.get("--ink-disabled"),
        builtin(false).get("--ink-disabled")
    );
    for (name, value) in theme.overrides() {
        let ok = value.starts_with('#') && value.len() == 7
            || value.starts_with("rgba(") && value.ends_with(')');
        assert!(ok && name.starts_with("--"), "{name}: {value}");
        assert!(
            value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " #(),.".contains(c)),
            "{value}"
        );
    }
}

#[test]
fn text_that_is_too_close_to_the_surface_fails_and_names_the_colours_to_change() {
    let theme = set(&CustomTheme::from_base(Base::Light), "text", "#c8c8c8");
    let bad = theme.failures();
    assert!(!bad.is_empty());
    let body = bad.iter().find(|(f, _)| f.what == "body text on a card");
    let (f, who) = body.cloned().unwrap_or_default_failure();
    assert_eq!(
        (f.needed, who.contains(&"text"), who.contains(&"surface")),
        (4.5, true, true),
        "{f:?}"
    );
    assert!(f.ratio < 4.5);
    let refused = theme.check();
    let message = refused.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(
        message.contains("needs 4.5:1") && message.contains("fail"),
        "{message}"
    );
}

trait OrDefaultFailure {
    fn unwrap_or_default_failure(self) -> (Failure, Vec<&'static str>);
}

impl OrDefaultFailure for Option<(Failure, Vec<&'static str>)> {
    fn unwrap_or_default_failure(self) -> (Failure, Vec<&'static str>) {
        self.unwrap_or_else(|| {
            let f = Failure {
                foreground: String::new(),
                background: String::new(),
                ratio: 0.0,
                needed: 0.0,
                what: "none".into(),
            };
            (f, vec![])
        })
    }
}

#[test]
fn a_light_accent_gets_dark_text_on_buttons_and_still_passes() {
    let theme = set(&CustomTheme::from_base(Base::Dark), "accent", "#ffd166");
    assert_eq!(
        theme.overrides().get("--on-primary").map(String::as_str),
        Some("#000000")
    );
    assert_eq!(theme.failures(), vec![]);
}

#[test]
fn a_danger_colour_that_is_light_gets_a_darker_button_that_white_text_can_be_read_on() {
    let t = set(&CustomTheme::from_base(Base::Dark), "danger", "#ff6b6b").overrides();
    let filled = t
        .get("--red-filled")
        .and_then(|v| super::super::colour::parse_hex(v));
    assert!(filled.is_some_and(|c| super::super::colour::ratio((255.0, 255.0, 255.0), c) >= 4.5));
}

fn valid() -> serde_json::Value {
    CustomTheme::from_base(Base::Dark).export()
}

#[test]
fn a_theme_exports_and_imports_and_resets() {
    let theme = set(&CustomTheme::from_base(Base::Dark), "accent", "#FFD166");
    let json = theme.export();
    assert_eq!(json["version"], 1);
    let back = CustomTheme::parse(&json).expect("an exported theme imports");
    assert_eq!(
        back.colours.get("accent").map(String::as_str),
        Some("#ffd166"),
        "lower case"
    );
    assert_eq!(back.reset(), CustomTheme::from_base(Base::Dark));
}

#[test]
fn anything_but_the_eight_colours_in_hex_is_refused() {
    let hostile = [
        "#fff;} body{display:none}",
        "red",
        "url(https://example.org/x)",
        "expression(alert(1))",
        "#12345",
        "#1234567",
        "rgb(1, 2, 3)",
        "#ggg000",
        "var(--primary)",
        "#000000\"; background: url(x)",
        "",
        "</style><script>alert(1)</script>",
    ];
    for value in hostile {
        let mut v = valid();
        v["colours"]["accent"] = json!(value);
        assert!(CustomTheme::parse(&v).is_err(), "{value:?}");
    }
    let mut not_text = valid();
    not_text["colours"]["accent"] = json!(7);
    let mut extra = valid();
    extra["colours"]["--primary"] = json!("#000000");
    let mut css_key = valid();
    css_key["colours"]["accent; x"] = json!("#000000");
    let mut missing = valid();
    missing["colours"]
        .as_object_mut()
        .map(|o| o.remove("danger"));
    let mut extra_top = valid();
    extra_top["css"] = json!("body{}");
    let mut base = valid();
    base["base"] = json!("sepia");
    let mut version = valid();
    version["version"] = json!(2);
    for v in [
        not_text,
        extra,
        css_key,
        missing,
        extra_top,
        base,
        version,
        json!("x"),
        json!([]),
        json!(null),
    ] {
        assert!(CustomTheme::parse(&v).is_err(), "{v}");
    }
}

proptest::proptest! {
    #[test]
    fn a_value_is_taken_only_when_it_is_seven_characters_of_hex(s in ".{0,24}") {
        let mut v = valid();
        v["colours"]["text"] = json!(s);
        if let Ok(theme) = CustomTheme::parse(&v) {
            let stored = theme.colours.get("text").cloned().unwrap_or_default();
            proptest::prop_assert!(stored.len() == 7 && stored.starts_with('#'));
            proptest::prop_assert!(stored[1..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        }
    }
}
