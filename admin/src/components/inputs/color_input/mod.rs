//! ColorInput: swatches to pick from and a field for a colour typed as hex (`#0e9f8e`) or
//! `rgb(14, 159, 142)`. The value is lower-case `#rrggbb` (or empty for none). The swatches are a
//! radio group, so the arrow keys move between them; the field takes any form of colour that
//! [`parse_color`] reads (hex, `rgb(...)`, a CSS colour name such as `tomato`). Anything else stays in the field as it was typed,
//! with a message under it naming the forms that are read, and is passed on as typed so that the form does not save it.
//! [`ColorPicker`] picks any colour in an area and on a hue strip. A page that gives a `picker` gets the colour square in the box
//! as a button that opens it in a popover under the box (Enter or Space opens it, focus goes to the area, Escape closes it and
//! gives the focus back, and so does Done), so the field is one row high until the picker is asked for. The square looks like
//! a button (a segment at the start of the box with a chevron); on a phone the popover is a sheet along the bottom.

mod hsv;
mod names;
mod parse;
mod picker;

use crate::components::icons::icon;
use crate::components::inputs::frame::field_props;
use crate::components::listbox::Opt;
use crate::components::overlays::{Popover, PopoverButton};
use crate::components::radio::{Look, RadioGroup};
use crate::components::{Check, TypedInput};
use crate::i18n::{key, t, text};
use crate::platform::focus::focus;
use crate::util::unique_id;
use dioxus::prelude::*;
pub use hsv::{pick_step, read_recent};
pub use parse::{parse_color, to_hex, to_rgb_text};
pub use picker::ColorPicker;

/// The swatches offered unless the page gives its own: name and colour.
pub const SWATCHES: [(&str, &str); 8] = [
    (key!("components-color-input-cornflower"), "#2f6fe0"),
    (key!("common-blue"), "#1c6ea4"),
    (key!("common-violet"), "#6741d9"),
    (key!("common-red"), "#c92a2a"),
    (key!("common-orange"), "#b34700"),
    (key!("common-green"), "#2b8a3e"),
    (key!("common-gray"), "#495057"),
    (key!("components-color-input-black"), "#212529"),
];

/// What is said when text is not a colour.
pub fn expected_color() -> String {
    t!("components-color-input-expected").to_string()
}

/// What typed text is for a colour field: nothing, a colour (as `#rrggbb`), or neither.
fn color_check() -> Callback<String, Check> {
    Callback::new(|text: String| {
        if text.trim().is_empty() {
            return Check::Empty;
        }
        parse_color(&text).map_or(Check::Invalid, |c| Check::Valid(to_hex(c)))
    })
}

field_props! {
    /// What a ColorInput is given.
    pub struct ColorProps {
        pub value: String,
        pub onchange: EventHandler<String>,
        /// The row of preset swatches under the field (on by default; off where the colours are not a choice from a few).
        #[props(default = true)]
        pub swatches: bool,
        /// What the colour square in the box opens in a popover (a [`ColorPicker`] and rows of colours); none keeps the square a
        /// plain preview.
        #[props(default)]
        pub picker: Option<Element>,
    }
}

/// The colour square in the box: a plain preview, or the button that opens the picker when `opens` is set.
#[component]
fn Square(
    value: String,
    opens: bool,
    trigger: String,
    open: Signal<bool>,
    testid: String,
) -> Element {
    let rgb = parse_color(&value);
    let preview = rgb.map(to_hex).unwrap_or_default();
    let said = rgb.map(to_rgb_text).unwrap_or_default();
    let fill = if preview.is_empty() {
        "background:var(--gray-1)".to_string()
    } else {
        format!("background:{preview}")
    };
    if !opens {
        return rsx! { span { key: "{preview}", class: "color-preview", style: "{fill}", "aria-hidden": "true", title: "{said}" } };
    }
    rsx! {
        PopoverButton { id: "{trigger}", open, label: t!("components-color-input-pick"), class: "color-open", testid: "{testid}", title: "{said}",
            span { key: "{preview}", class: "color-preview", style: "{fill}", "aria-hidden": "true" }
            span { class: "color-open-chevron", "aria-hidden": "true", {icon("chevron-down", 14)} }
        }
    }
}

/// The popover of the picker: its title (the field's name) and a close button, what the page gives, then the hex box (on a phone
/// only: on a wide window the box of the field is the one to type in) and Done, which closes the popover and gives the focus back to
/// the colour square. On a phone it is a sheet along the bottom over a dimmed page.
#[component]
fn Panel(
    trigger: String,
    open: Signal<bool>,
    name: String,
    anchor: String,
    value: String,
    testid: String,
    onchange: EventHandler<String>,
    children: Element,
) -> Element {
    let mut open = open;
    let (back, close) = (trigger.clone(), trigger.clone());
    let hex_id = format!("{trigger}-hex");
    rsx! {
        Popover { id: "{trigger}", open, label: "{name}", align_start: true, anchor, match_width: true, first: ".cp-area",
            testid: "{testid}-panel",
            div { class: "color-panel",
                div { class: "color-panel-head",
                    h2 { class: "color-panel-title", "data-testid": "{testid}-panel-title", "{name}" }
                    button { class: "btn btn-default icon-btn color-close", r#type: "button", "aria-label": t!("common-close"),
                        "data-testid": "{testid}-close",
                        onclick: move |_| { open.set(false); focus(&close); },
                        {icon("x", 18)}
                    }
                }
                {children}
                div { class: "color-panel-foot",
                    TypedInput {
                        shown: value.clone(), check: color_check(), onchange, value: value.clone(), id: hex_id, class: "color-panel-hex",
                        testid: "{testid}-panel-text", expected: expected_color(), keep_wrong: true,
                        aria_label: t!("components-color-input-colour-as-hex-or-rgb"), placeholder: "#2f6fe0",
                    }
                    button { class: "btn btn-filled color-done", r#type: "button", "data-testid": "{testid}-done",
                        onclick: move |_| { open.set(false); focus(&back); },
                        {t!("common-done")}
                    }
                }
            }
        }
    }
}

#[component]
pub fn ColorInput(props: ColorProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("color")
        } else {
            given
        }
    });
    let swatches: Vec<Opt> = SWATCHES
        .iter()
        .map(|(n, c)| Opt::new(*c, text(n, &[])).dot(c))
        .collect();
    let chosen = swatches
        .iter()
        .find(|s| s.value == props.value)
        .map(|s| s.value.clone())
        .unwrap_or_default();
    let open = use_signal(|| false);
    let (box_id, trigger) = (format!("{id}-box"), format!("{id}-open"));
    let name = if props.aria_label.is_empty() {
        t!("components-color-input-colour").to_string()
    } else {
        props.aria_label.clone()
    };
    rsx! {
        div { class: "color-input", role: "group", "aria-label": "{name}", "data-testid": "{props.testid}",
            TypedInput {
                shown: props.value.clone(), check: color_check(), onchange: props.onchange, value: props.value.clone(), id,
                testid: "{props.testid}-text", ltr: true, expected: expected_color(), keep_wrong: true, aria_label: t!("components-color-input-colour-as-hex-or-rgb"), placeholder: "#2f6fe0",
                disabled: props.disabled, readonly: props.readonly, invalid: props.invalid, box_id: box_id.clone(),
                Square { value: props.value.clone(), opens: props.picker.is_some() && !props.readonly && !props.disabled, trigger: trigger.clone(), open,
                    testid: "{props.testid}-open" }
            }
            if let Some(panel) = props.picker.clone() {
                Panel { trigger: trigger.clone(), open, name: name.clone(), anchor: box_id, value: props.value.clone(), testid: "{props.testid}",
                    onchange: props.onchange, {panel} }
            }
            if !props.readonly && props.swatches {
                RadioGroup { label: t!("components-color-input-swatches"), look: Look::Swatch, options: swatches, value: chosen, disabled: props.disabled,
                    testid: "{props.testid}-swatch", onchange: props.onchange }
            }
        }
    }
}
