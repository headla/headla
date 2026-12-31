//! The track of a slider and its thumbs, driven by pointer events (mouse, pen and touch alike; issue #247). A press anywhere on
//! the track (44 px tall, though the rail is drawn thin) moves the nearest thumb there and takes the pointer, so every move and the
//! release reach the track even when the pointer leaves it. While a thumb is dragged it is drawn under the pointer and its value
//! snaps to the step; when it is let go it settles on the value. `touch-action: none` keeps a touch drag from scrolling the page.
//! The knob stays on the rail: its middle runs from half a knob in from one end to half a knob in from the other (`KNOB`).

use super::math::{arrow_key, follow, fraction, key_value, moved, nearest, value_at};
use crate::components::focus;
use crate::platform::{language::is_rtl, measure::fraction_across, pointer::capture};
use dioxus::prelude::*;

/// The width of the knob in pixels (`--knob` in the stylesheet): the rail runs to the label's edges, the knob's middle half of it in.
const KNOB: f64 = 24.0;

/// The track with its thumbs, for one value or two.
#[derive(Props, Clone, PartialEq)]
pub(super) struct TrackSpec {
    pub id: String,
    pub labels: Vec<String>,
    pub values: Vec<f64>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub disabled: bool,
    /// No value yet: the knob is drawn hollow and grey, with no fill.
    pub unset: bool,
    pub testid: String,
    pub onchange: EventHandler<Vec<f64>>,
}

/// One thumb, and where it is drawn (a fraction of the track).
#[derive(Props, Clone, PartialEq)]
struct OneThumb {
    track: TrackSpec,
    index: usize,
    at: f64,
}

#[component]
fn Thumb(thumb: OneThumb) -> Element {
    let OneThumb {
        track: t,
        index: i,
        at,
    } = thumb;
    let v = t.values[i];
    let (values, onchange, disabled, (min, max, step)) = (
        t.values.clone(),
        t.onchange,
        t.disabled,
        (t.min, t.max, t.step),
    );
    rsx! {
        div {
            id: "{t.id}-{i}", class: "sl-thumb", role: "slider", tabindex: if disabled { "-1" } else { "0" },
            style: "--at:{at}", "aria-label": "{t.labels[i]}", "aria-valuenow": "{v}",
            "aria-valuemin": "{min}", "aria-valuemax": "{max}", "aria-orientation": "horizontal",
            "aria-disabled": if disabled { "true" } else { "false" }, "data-testid": "{t.testid}-thumb-{i}",
            onkeydown: move |e: KeyboardEvent| {
                if disabled {
                    return;
                }
                if let Some(next) = key_value(values[i], arrow_key(&e.key().to_string(), is_rtl()), min, max, step) {
                    e.prevent_default();
                    onchange.call(moved(&values, i, next));
                }
            },
        }
    }
}

/// Where the pointer at `x` is across the track of `id`, from 0 at the start edge to 1 at the end edge: in a right-to-left language the
/// start edge is on the right, so the fraction runs the other way (the thumbs are placed from the start edge too).
fn across(id: &str, x: f64) -> Option<f64> {
    let f = fraction_across(id, x, KNOB / 2.0)?;
    Some(if is_rtl() { 1.0 - f } else { f })
}

/// Move thumb `which` to the pointer at `x`: its new values go out (when they changed), and the place it is drawn comes back.
fn drag_to(t: &TrackSpec, x: f64, which: usize) -> Option<f64> {
    let f = across(&format!("{}-track", t.id), x)?;
    let (at, next) = follow(&t.values, which, f, t.min, t.max, t.step);
    if next != t.values {
        t.onchange.call(next);
    }
    Some(at)
}

/// A press on the track: the nearest thumb jumps to it, takes the keyboard focus and is dragged from there.
fn press(t: &TrackSpec, e: &PointerEvent) -> Option<(usize, f64)> {
    let main = matches!(
        e.trigger_button(),
        None | Some(dioxus::html::input_data::MouseButton::Primary)
    );
    if t.disabled || !e.is_primary() || !main {
        return None;
    }
    e.prevent_default();
    let x = e.client_coordinates().x;
    let track = format!("{}-track", t.id);
    let f = across(&track, x)?;
    let which = nearest(&t.values, value_at(f, t.min, t.max, t.step));
    capture(&track, e.pointer_id());
    focus(&format!("{}-{which}", t.id));
    drag_to(t, x, which).map(|at| (which, at))
}

#[component]
pub(super) fn Track(track: TrackSpec) -> Element {
    let mut live = use_signal(|| None::<(usize, f64)>);
    let (min, max) = (track.min, track.max);
    let at = move |i: usize, v: f64| match live() {
        Some((w, f)) if w == i => f,
        _ => fraction(v, min, max),
    };
    let last = track.values.len().saturating_sub(1);
    let from = if last > 0 {
        at(0, track.values[0])
    } else {
        0.0
    };
    let to = track.values.last().map_or(0.0, |v| at(last, *v));
    let (down, drag) = (track.clone(), track.clone());
    let class = match (track.disabled, track.unset) {
        (true, _) => "slider disabled",
        (false, true) => "slider unset",
        (false, false) => "slider",
    };
    let fill = if last > 0 {
        ("sl-fill", format!("--from:{from};--to:{to}"))
    } else {
        ("sl-fill single", format!("--to:{to}"))
    };
    rsx! {
        div { class, dir: "ltr", "data-testid": "{track.testid}",
            div {
                id: "{track.id}-track", class: "sl-track", "data-dragging": live().is_some(),
                onpointerdown: move |e: PointerEvent| live.set(press(&down, &e)),
                onpointermove: move |e: PointerEvent| {
                    if let Some((which, _)) = live() {
                        if let Some(f) = drag_to(&drag, e.client_coordinates().x, which) {
                            live.set(Some((which, f)));
                        }
                    }
                },
                onpointerup: move |_| live.set(None),
                onpointercancel: move |_| live.set(None),
                onlostpointercapture: move |_| live.set(None),
                div { class: "sl-rail",
                    if !track.unset {
                        div { class: fill.0, style: fill.1 }
                    }
                }
                for (i, v) in track.values.iter().enumerate() {
                    Thumb { key: "{i}", thumb: OneThumb { track: track.clone(), index: i, at: at(i, *v) } }
                }
            }
        }
    }
}
