//! The colours a badge or a dropdown value may have. They are names, not hex codes: each name is a
//! colour pair of the admin whose text is checked for contrast in both themes (WCAG 2.2 SC 1.4.3), and
//! a value always shows its words and an icon too, never the colour alone (SC 1.4.1 Use of Color).

use super::spec::{OptionKind, OptionSpec};
use crate::items::told;
use crate::model::Field;
use serde_json::Value;
use std::collections::BTreeMap;

/// The colours, in the order the editor lists them. `grey` is the default.
pub const PALETTE: [&str; 6] = ["grey", "green", "blue", "orange", "red", "violet"];

/// The most choices that have a colour of their own.
pub const MAX_COLORS: usize = 200;

/// `#rrggbb`.
pub fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// A map from a value to a colour of the palette; every colour must be one of [`PALETTE`], and when
/// `values` is not empty every key must be one of them (a colour for a choice that does not exist
/// is a mistake).
pub fn check_colors(colors: &BTreeMap<String, String>, values: &[String]) -> Result<(), String> {
    if colors.len() > MAX_COLORS {
        return Err(format!("At most {MAX_COLORS} colours."));
    }
    for (value, colour) in colors {
        if !PALETTE.contains(&colour.as_str()) {
            return Err(format!(
                "\"{}\" is not a colour; use one of: {}.",
                told(colour),
                PALETTE.join(", ")
            ));
        }
        if !values.is_empty() && !values.contains(value) {
            return Err(format!("\"{}\" is not one of the choices.", told(value)));
        }
    }
    Ok(())
}

impl Field {
    /// Takes the colours of values that are not among the choices out of the options of the control and of the format: a
    /// change of the choices that removes or renames one leaves its colour behind (issue #1783).
    pub fn drop_lost_colors(&mut self) {
        let (control, format) = (self.effective_control(), self.effective_format());
        keep_colors(control.options(), &mut self.control_options, &self.choices);
        keep_colors(format.options(), &mut self.format_options, &self.choices);
    }
}

/// `options` with colours for the values of `choices` only, in every option that `specs` describes as colours.
fn keep_colors(specs: &[OptionSpec], options: &mut Value, choices: &[String]) {
    for spec in specs.iter().filter(|s| s.kind == OptionKind::Colors) {
        if let Some(colors) = options.get_mut(spec.key).and_then(Value::as_object_mut) {
            colors.retain(|value, _| choices.contains(value));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::FieldType;
    use crate::presentation::support::{choices, with};
    use serde_json::{json, Value};

    /// The closest test, `colours_are_palette_names_for_choices_that_exist` of the badge, checks options and changes none.
    #[test]
    fn colours_stay_for_the_choices_of_the_field_only() {
        let colors = json!({"colors": {"a": "red", "b": "green"}, "min": 1});
        let mut f = with(FieldType::Json, Some("dropdown-multiple"), colors.clone());
        f.format = Some("badge".into());
        f.format_options = json!({"colors": {"a": "blue"}});
        let mut some = choices(f.clone(), &["b", "c"]);
        some.drop_lost_colors();
        let kept = json!({"colors": {"b": "green"}, "min": 1});
        assert_eq!(some.control_options, kept);
        assert_eq!(some.format_options, json!({"colors": {}}));
        // Options that hold no colours stay as they are.
        let mut plain = with(FieldType::String, Some("text"), Value::Null);
        plain.drop_lost_colors();
        assert_eq!(plain.control_options, Value::Null);
    }
}
