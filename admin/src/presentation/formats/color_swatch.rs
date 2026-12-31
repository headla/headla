//! The `color-swatch` format (admin half, issue #249): a colour value as a swatch of that colour, the code in the tooltip and for a
//! screen reader, or written beside it; a value that is not a colour written `#rrggbb` is shown as it is.

use crate::presentation::controls;
use crate::presentation::shared::{colour_code, plain_cell, ColourSwatch};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;

/// The options of the `color-swatch` format.
#[derive(Default)]
struct Options {
    /// Write the colour code beside the swatch.
    show_code: bool,
}

headla_wire::json_read!(Options { show_code: default });

headla_core::registry_entry! {
    /// The view of the `color-swatch` format.
    ColorSwatch: "color-swatch"
}

impl FormatView for ColorSwatch {
    fn cell(&self, c: &Cell) -> Element {
        match colour_code(c.v) {
            Some(code) => {
                let show_code = read::<Options>(&c.f.format_options).show_code;
                rsx! { ColourSwatch { code, show_code } }
            }
            None => plain_cell(c),
        }
    }

    fn exact(&self, c: &Cell) -> Element {
        match colour_code(c.v) {
            Some(code) => rsx! { ColourSwatch { code, show_code: true } },
            None => plain_cell(c),
        }
    }

    fn gallery(&self) -> Gallery {
        // The sample colour of the Colour control, so the colour is written in one place.
        let g = Gallery::format("color-swatch", "string", serde_json::Value::Null);
        let value = controls::view("color").sample(&g.field).unwrap_or_default();
        Gallery { value, ..g }.options(serde_json::json!({"show_code": true}))
    }
}

#[cfg(test)]
mod tests {
    use crate::app::state::{FieldInfo, Schema};
    use crate::components::attributes;
    use crate::presentation::formats;
    use dioxus::prelude::*;

    /// A colour in a list, then whole: of a field with the format, and of one with the Colour control.
    fn cells() -> Element {
        let swatch = FieldInfo { kind: "string".into(), format: "color-swatch".into(), ..FieldInfo::default() };
        let control = FieldInfo { control: "color".into(), format: "plain".into(), ..swatch.clone() };
        let (schema, v) = (Schema::default(), serde_json::json!("#0e9f8e"));
        rsx! {
            {formats::cell(&schema, &swatch, &v)}
            {formats::exact(&schema, &swatch, &v)}
            {formats::exact(&schema, &control, &v)}
        }
    }

    // Closest test: `a_field_with_the_colour_control_shows_its_colour_in_any_format` (`shared/swatch.rs`), which draws nothing: two colours that
    // look alike are told apart by their code (issue #1936).
    #[test]
    fn a_colour_that_is_shown_whole_has_its_code_beside_it() {
        let classes = attributes(cells, "class");
        assert_eq!(classes, ["sr-only", "color-code", "color-code"]);
    }
}
