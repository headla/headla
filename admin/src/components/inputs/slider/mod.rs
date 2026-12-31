//! Slider and RangeSlider (WAI-ARIA Authoring Practices "Slider" and "Slider (Multi-Thumb)"): each
//! thumb is a `role="slider"` in the Tab sequence with `aria-valuenow`, `aria-valuemin` and
//! `aria-valuemax`; the arrow keys change it by a step, Home and End go to the ends, Page Up and
//! Page Down move ten steps. A press anywhere on the track moves the nearest thumb there and drags it
//! with a mouse, a pen or a finger (`track.rs`). The two thumbs of a range keep their order.
//!
//! The row (issue #247): the track, a small number box for an exact value and a slot for a compact clear button, in columns of
//! one width, so the tracks and boxes of sliders above each other line up and nothing moves when a value is set or cleared. A
//! range has a number box for each end with "to" between. The lowest and highest values are written under the ends of the track.
//! A slider with no value shows a hollow grey knob, no fill, its lowest and highest values as the hint in its empty box and the
//! clear button greyed out (it keeps its place, so the row ends where the others do). A slider that cannot be cleared has no slot:
//! its number box ends at the row's right edge.

mod math;
mod track;

use crate::components::inputs::frame::use_field_id;
use crate::components::{icons, NumberInput};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use math::{as_text, from_text, moved, step_text};
pub use math::{nine, slider_rule};
use track::{Track, TrackSpec};

/// The number box beside the track: a typed number that is a value of the scale moves the thumb; emptying it clears the value when
/// the slider can be cleared. Any other text (a number between two steps too) never becomes a value: the box keeps it, marked, and it goes to
/// `onwrong`, when given, so that a form knows it and does not save (issue #270). `wrong` is that text, given back by the form.
#[component]
fn ExactValue(
    value: Option<f64>,
    range: (f64, f64, f64),
    label: String,
    testid: String,
    disabled: bool,
    onchange: EventHandler<f64>,
    onclear: Option<EventHandler<()>>,
    #[props(default)] wrong: String,
    #[props(default)] onwrong: Option<EventHandler<String>>,
) -> Element {
    let (min, max, step) = range;
    let rule = slider_rule(min, max, step);
    let held = if wrong.is_empty() {
        value.map(as_text).unwrap_or_default()
    } else {
        wrong
    };
    rsx! {
        NumberInput {
            value: held, min: rule.min.clone(), max: rule.max.clone(), grid: rule.grid.clone(), step: step_text(step), keep_wrong: onwrong.is_some(),
            steppers: false, disabled, aria_label: label, testid, placeholder: t!("components-slider-no-value", min = as_text(min), max = as_text(max)),
            onchange: move |text: String| match (from_text(&text, &rule), text.trim().is_empty()) {
                (Some(v), _) => onchange.call(v),
                (None, true) => {
                    if let Some(clear) = onclear {
                        clear.call(());
                    }
                }
                (None, false) => {
                    if let Some(tell) = onwrong {
                        tell.call(text);
                    }
                }
            },
        }
    }
}

/// The lowest and the highest value, under the two ends of the track (the thumbs say them to a screen reader).
#[component]
fn Scale(min: f64, max: f64, testid: String) -> Element {
    rsx! {
        div { class: "sl-scale", "aria-hidden": "true", "data-testid": "{testid}-scale",
            span { "{as_text(min)}" }
            span { "{as_text(max)}" }
        }
    }
}

/// The props of a slider: its own (`body`), then the name, the range and the step, the ids and the disabled state that every
/// slider has.
macro_rules! slider_props {
    ($(#[$m:meta])* pub struct $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Props, Clone, PartialEq)]
        pub struct $name {
            $($body)*
            pub label: String,
            #[props(default)]
            pub min: f64,
            #[props(default = 100.0)]
            pub max: f64,
            #[props(default = 1.0)]
            pub step: f64,
            #[props(default)]
            pub id: String,
            #[props(default)]
            pub testid: String,
            #[props(default)]
            pub disabled: bool,
        }
    };
}

slider_props! {
    /// What a Slider is given.
    pub struct SliderProps {
        pub value: f64,
        pub onchange: EventHandler<f64>,
        /// No value yet: the knob is hollow and grey (resting at `value`) and the number box is empty.
        #[props(default)]
        pub unset: bool,
        /// Given when the value may be cleared: a compact clear button follows the number box (greyed out while there is no value).
        #[props(default)]
        pub onclear: Option<EventHandler<()>>,
        /// The text in the number box that is not a number on the scale, as `onwrong` gave it; empty when there is none.
        #[props(default)]
        pub wrong: String,
        /// Given when the owner of the value is to know such text (a form that then does not save); without it the box alone marks it.
        #[props(default)]
        pub onwrong: Option<EventHandler<String>>,
    }
}

slider_props! {
    /// What a RangeSlider is given.
    pub struct RangeProps {
        pub low: f64,
        pub high: f64,
        pub onchange: EventHandler<(f64, f64)>,
    }
}

#[component]
pub fn Slider(props: SliderProps) -> Element {
    let SliderProps {
        value,
        onchange,
        unset,
        onclear,
        wrong,
        onwrong,
        label,
        min,
        max,
        step,
        id,
        testid,
        disabled,
    } = props;
    let id = use_field_id(id, "slider");
    let class = if onclear.is_some() {
        "slider-line"
    } else {
        "slider-line bare"
    };
    let nothing = unset && wrong.is_empty();
    rsx! {
        div { class,
            Track { track: TrackSpec { id, labels: vec![label.clone()], values: vec![value], min, max, step, disabled, unset, testid: testid.clone(),
                onchange: EventHandler::new(move |v: Vec<f64>| onchange.call(v[0])) } }
            ExactValue { value: (!unset).then_some(value), range: (min, max, step), label, testid: "{testid}-number", disabled, onchange, onclear, wrong, onwrong }
            if let Some(clear) = onclear {
                button { class: "btn btn-default icon-btn sl-clear", r#type: "button", disabled: nothing || disabled, "aria-label": t!("common-clear"),
                    "data-testid": "{testid}-clear", onclick: move |_| clear.call(()), {icons::icon("x", 16)} }
            }
            Scale { min, max, testid }
        }
    }
}

#[component]
pub fn RangeSlider(props: RangeProps) -> Element {
    let RangeProps {
        low,
        high,
        onchange,
        label,
        min,
        max,
        step,
        id,
        testid,
        disabled,
    } = props;
    let id = use_field_id(id, "range-slider");
    let labels = vec![
        t!("components-slider-lowest", label = isolate(&label)),
        t!("components-slider-highest", label = isolate(&label)),
    ];
    let both = move |v: Vec<f64>| onchange.call((v[0], v[1]));
    let end = move |i: usize| EventHandler::new(move |v: f64| both(moved(&[low, high], i, v)));
    let range = (min, max, step);
    rsx! {
        div { class: "slider-line range",
            Track { track: TrackSpec { id, labels: labels.clone(), values: vec![low, high], min, max, step, disabled, unset: false, testid: testid.clone(),
                onchange: EventHandler::new(both) } }
            ExactValue { value: Some(low), range, label: labels[0].clone(), testid: "{testid}-number-0", disabled, onchange: end(0), onclear: None }
            span { class: "sl-to", "aria-hidden": "true", {t!("components-slider-to")} }
            ExactValue { value: Some(high), range, label: labels[1].clone(), testid: "{testid}-number-1", disabled, onchange: end(1), onclear: None }
            Scale { min, max, testid }
        }
    }
}
