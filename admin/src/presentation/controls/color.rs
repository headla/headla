//! The `color` control (admin half): a colour: typed, or picked in an area and on a hue strip, with the presets of the
//! field and the colours this person used last as quick choices. The picker opens in a popover from the colour square in
//! the box, so the field is one row high until it is asked for.

use crate::app::state::prefs;
use crate::app::state::{AppState, FieldInfo};
use crate::components::parse_color;
use crate::components::{expected_color, pick_step, read_recent, ColorInput, ColorPicker};
use crate::i18n::{isolate, t};
use crate::presentation::shared::{labeled, Ctl};
use crate::util::options::read;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;
use serde_json::{json, Value};

/// The options of the `color` control.
#[derive(Default)]
struct Options {
    /// The colours the picker offers first.
    presets: Vec<String>,
}

headla_wire::json_read!(Options { presets: default });

/// Where the colours this person used last are kept in the browser.
fn recent_key() -> String {
    match try_consume_context::<AppState>() {
        Some(st) => prefs::key(st, "recent-colours"),
        None => "headla.recent-colours.anonymous".into(),
    }
}

/// Put `hex` in front of the colours used last, read fresh from the browser (`replacing` is the colour the same
/// gesture added a step ago). Gives the colour this step added, which the next step of the gesture may replace.
fn keep(key: &str, hex: &str, replacing: Option<String>) -> Option<String> {
    let stored = prefs::load::<String>(key).unwrap_or_default();
    let (next, added) = pick_step(&stored, replacing.as_deref(), hex)?;
    prefs::save(key, &next);
    added
}

/// A row of colours to click: the presets of the field, or the colours used last.
#[component]
fn Choices(colours: Vec<String>, value: String, label: String, testid: String, onchange: EventHandler<String>) -> Element {
    rsx! {
        div { class: "color-choices",
            span { class: "color-choices-label", "{label}" }
            div { class: "color-presets", role: "group", "aria-label": "{label}", "data-testid": "{testid}",
                for p in colours {
                    button {
                        key: "{p}", class: "swatch", r#type: "button", style: "background: {p}", "aria-label": "{p}", title: "{p}",
                        "aria-pressed": if p.eq_ignore_ascii_case(&value) { "true" } else { "false" },
                        "data-testid": "{testid}-{p}",
                        onclick: { let p = p.clone(); move |_| onchange.call(p.clone()) },
                    }
                }
            }
        }
    }
}

/// A colour: typed, or picked, with the presets of the field and the colours used last as buttons. A colour picked in
/// the picker or chosen from a row goes to the front of the colours used last at once.
#[component]
pub fn ColorControl(
    options: Value,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    label: String,
) -> Element {
    let presets = read::<Options>(&options).presets;
    let key = use_hook(recent_key);
    let recent = use_hook(|| read_recent(&prefs::load::<String>(&key).unwrap_or_default()));
    // The colour the current gesture of the picker put in front: the next step of the same gesture replaces it (a drag
    // leaves one colour). A new gesture (pointer down, each key step) clears it. The stored list is read fresh at each
    // pick, so two colour fields never erase each other.
    let mut drag_colour = use_signal(|| None::<String>);
    let (k1, k2) = (key.clone(), key.clone());
    let picked = use_callback(move |hex: String| {
        keep(&k1, &hex, None);
        drag_colour.set(None);
        onchange.call(hex);
    });
    let dragged = use_callback(move |hex: String| {
        let added = keep(&k2, &hex, drag_colour.peek().clone());
        drag_colour.set(added);
        onchange.call(hex);
    });
    let started = use_callback(move |()| drag_colour.set(None));
    let panel = (!disabled).then(|| {
        rsx! {
            ColorPicker { value: value.clone(), onchange: dragged, onstart: started, testid: "{testid}-picker" }
            if !presets.is_empty() {
                Choices { colours: presets, value: value.clone(), label: t!("controls-color-colours-to-choose-from"), testid: "{testid}-preset", onchange: picked }
            }
            if !recent.is_empty() {
                Choices { colours: recent, value: value.clone(), label: t!("controls-color-recently-used"), testid: "{testid}-recent", onchange: picked }
            }
        }
    });
    rsx! {
        ColorInput { value: value.clone(), aria_label: "{label}", testid: "{testid}", readonly: disabled, onchange: picked, swatches: false, picker: panel }
    }
}

headla_core::registry_entry! {
    /// The view of the `color` control.
    Color: "color"
}

impl ControlView for Color {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { ColorControl { options: f.control_options, value, onchange, testid, disabled, label } })
    }

    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        let wrong = !text.trim().is_empty() && parse_color(text).is_none();
        wrong.then(|| t!("shared-typed-wrong", label = isolate(&f.title()), expected = expected_color()))
    }

    fn sample(&self, f: &FieldInfo) -> Option<Value> {
        matches!(f.kind.as_str(), "string" | "uuid").then(|| json!("#0e9f8e"))
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("color", "string", serde_json::json!("#0e9f8e")).options(serde_json::json!({"presets": ["#0e9f8e", "#d6336c"]}))
    }
}
