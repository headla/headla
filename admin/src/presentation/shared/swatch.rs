//! A colour value as a small swatch of that colour (issue #249): the colour code is the tooltip and the text a screen reader reads (or
//! written beside the swatch), so the colour is never the only sign (WCAG 2.2 SC 1.4.1). Only a value written `#rrggbb` becomes a
//! swatch, so nothing else ever reaches the `style` attribute.

use crate::app::state::FieldInfo;
use dioxus::prelude::*;
use headla_core::is_hex_color;
use serde_json::Value;

/// The colour code of a value, when it is one written `#rrggbb`.
pub fn colour_code(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| is_hex_color(s))
        .map(str::to_ascii_lowercase)
}

/// The colour code of a value of a field edited with the Colour control, whatever its format: a colour field shows its colour, not
/// its code, in every table (the format of the field may be plain or badge).
pub fn colour_of_field(f: &FieldInfo, v: &Value) -> Option<String> {
    (f.control == "color").then(|| colour_code(v)).flatten()
}

/// The swatch of `code` (a colour code checked by [`colour_code`]), with the code beside it when `show_code` is on.
#[component]
pub fn ColourSwatch(code: String, #[props(default)] show_code: bool) -> Element {
    rsx! {
        span { class: "color-chip-cell", title: "{code}", "data-colour-code": "{code}",
            span { class: "color-chip", "aria-hidden": "true", style: "background-color:{code}" }
            span { class: if show_code { "color-code" } else { "sr-only" }, "{code}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_colour_written_rrggbb_becomes_a_swatch() {
        assert_eq!(colour_code(&json!("#0E9F8E")), Some("#0e9f8e".into()));
        assert_eq!(colour_code(&json!(" #ff6347 ")), Some("#ff6347".into()));
        for bad in [
            json!("red"),
            json!("#fff"),
            json!("#ff634z"),
            json!("#ff6347;x:url(a)"),
            json!(7),
            json!(null),
        ] {
            assert_eq!(colour_code(&bad), None, "{bad}");
        }
    }

    #[test]
    fn a_field_with_the_colour_control_shows_its_colour_in_any_format() {
        let mut f = FieldInfo {
            kind: "string".into(),
            control: "color".into(),
            format: "badge".into(),
            ..FieldInfo::default()
        };
        assert_eq!(
            colour_of_field(&f, &json!("#0E9F8E")),
            Some("#0e9f8e".into())
        );
        assert_eq!(colour_of_field(&f, &json!("teal")), None);
        f.control = "text".into();
        assert_eq!(
            colour_of_field(&f, &json!("#0E9F8E")),
            None,
            "a text that looks like a colour stays text"
        );
    }
}
