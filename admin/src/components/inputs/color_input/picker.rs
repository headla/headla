//! ColorPicker: any colour, picked in an area (saturation across, brightness up) and on a hue strip. Both are
//! `role="slider"` in the Tab sequence with a label and a spoken value; the arrow keys move them (ten steps with
//! Shift), a mouse or a finger drags them (the pointer is captured, so a drag that leaves the area keeps going, and
//! `touch-action: none` keeps a finger from scrolling the page). The marker is ringed in white and black, so it
//! shows on any colour. The value given out is lower-case `#rrggbb`.

use super::hsv::{area_key, area_spoken, hue_key, in_area, on_hue, shown, to_rgb, Hsv};
use super::parse::to_hex;
use crate::i18n::t;
use crate::platform::dom::capture_pointer;
use crate::platform::focus::focus;
use crate::platform::measure::fraction_within;
use crate::util::unique_id;
use dioxus::prelude::*;

/// The hue strip: every hue from 0° to 360°.
const HUES: &str = "linear-gradient(90deg,#ff0000 0%,#ffff00 16.67%,#00ff00 33.33%,#00ffff 50%,#0000ff 66.67%,#ff00ff 83.33%,#ff0000 100%)";

/// The area over its hue: white to the left, black at the bottom.
const SHADES: &str =
    "linear-gradient(0deg,#000000,transparent),linear-gradient(90deg,#ffffff,transparent)";

/// The ring of a marker: white inside a thin black line, seen on light and on dark colours alike.
const RING: &str = "border:2px solid #ffffff;box-shadow:0 0 0 1px #000000,inset 0 0 0 1px #000000";

/// Which part a pointer drags.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Area,
    Hue,
}

/// Keep the picker's own place and give out the colour when it changed.
fn put(mut held: Signal<Hsv>, onchange: EventHandler<String>, from: Hsv, next: Hsv) {
    held.set(next);
    let hex = to_hex(to_rgb(next));
    if hex != to_hex(to_rgb(from)) {
        onchange.call(hex);
    }
}

/// The colour at the pointer of `e` in the part `which` (`id` is the element of that part).
fn at_pointer(e: &PointerEvent, which: Part, id: &str, from: Hsv) -> Option<Hsv> {
    let p = e.client_coordinates();
    let (x, y) = fraction_within(id, p.x, p.y)?;
    Some(match which {
        Part::Area => in_area(from, x, y),
        Part::Hue => on_hue(from, x),
    })
}

/// One part of the picker (the area or the hue strip) with what its pointer and key handlers need.
#[derive(Clone, PartialEq)]
struct Drag {
    which: Part,
    id: String,
    /// Where the picker stood when it was drawn, and its own place then.
    from: Hsv,
    seen: Hsv,
    held: Signal<Hsv>,
    dragging: Signal<Option<Part>>,
    onchange: EventHandler<String>,
    onstart: EventHandler<()>,
    disabled: bool,
}

impl Drag {
    /// Where a move starts: the picker's own place when a key or a move changed it since it was drawn (the next draw
    /// may not have come yet), else where it stood when it was drawn.
    fn base(&self) -> Hsv {
        let now = *self.held.peek();
        if now == self.seen {
            self.from
        } else {
            now
        }
    }

    fn down(&self, e: &PointerEvent) {
        if self.disabled {
            return;
        }
        e.prevent_default();
        capture_pointer(&self.id, e.pointer_id());
        let mut dragging = self.dragging;
        dragging.set(Some(self.which));
        focus(&self.id);
        self.onstart.call(());
        self.moved(e);
    }

    fn moved(&self, e: &PointerEvent) {
        if *self.dragging.peek() == Some(self.which) {
            let from = self.base();
            if let Some(next) = at_pointer(e, self.which, &self.id, from) {
                put(self.held, self.onchange, from, next);
            }
        }
    }

    fn key(&self, e: &KeyboardEvent) {
        let (key, shift) = (e.key().to_string(), e.modifiers().shift());
        let from = self.base();
        let next = match self.which {
            Part::Area => area_key(from, &key, shift),
            Part::Hue => hue_key(from, &key, shift),
        };
        if let (Some(next), false) = (next, self.disabled) {
            e.prevent_default();
            self.onstart.call(());
            put(self.held, self.onchange, from, next);
        }
    }
}

/// One slider of the picker: the box that takes the pointer and the keys of `drag`, with its label and spoken value.
/// `now` is the number for `aria-valuenow` (none for the area, which has two values, so it speaks `text` alone).
#[component]
fn Slider(
    drag: Drag,
    class: &'static str,
    testid: String,
    label: String,
    text: String,
    now: Option<String>,
    max: &'static str,
    style: String,
    children: Element,
) -> Element {
    let (d1, d2, d3) = (drag.clone(), drag.clone(), drag.clone());
    let (mut up, mut cancel) = (drag.dragging, drag.dragging);
    let tab = if drag.disabled { "-1" } else { "0" };
    rsx! {
        div {
            id: "{drag.id}", class: "{class}", role: "slider", tabindex: tab, "data-testid": "{testid}", style: "{style}",
            "aria-label": "{label}", "aria-valuetext": "{text}",
            "aria-valuemin": if now.is_some() { Some("0") } else { None }, "aria-valuemax": if now.is_some() { Some(max) } else { None },
            "aria-valuenow": now,
            "aria-disabled": if drag.disabled { "true" } else { "false" },
            onpointerdown: move |e: PointerEvent| d1.down(&e),
            onpointermove: move |e: PointerEvent| d2.moved(&e),
            onpointerup: move |_| up.set(None),
            onpointercancel: move |_| cancel.set(None),
            onkeydown: move |e: KeyboardEvent| d3.key(&e),
            {children}
        }
    }
}

#[component]
pub fn ColorPicker(
    value: String,
    onchange: EventHandler<String>,
    /// Called when a new pick starts: a pointer goes down, or a key moves the marker (each key step is its own pick).
    #[props(default)]
    onstart: EventHandler<()>,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
) -> Element {
    let id = use_hook(|| unique_id("picker"));
    let start = value.clone();
    let held = use_signal(move || shown(&start, Hsv::default()));
    let dragging = use_signal(|| None::<Part>);
    let seen = held();
    let c = shown(&value, seen);
    let drag = |which: Part, id: String| Drag {
        which,
        id,
        from: c,
        seen,
        held,
        dragging,
        onchange,
        onstart,
        disabled,
    };
    let (area, hue) = (
        drag(Part::Area, format!("{id}-area")),
        drag(Part::Hue, format!("{id}-hue")),
    );
    let (h, (s, v)) = (c.h.round(), area_spoken(c));
    let pure = to_hex(to_rgb(Hsv {
        h: c.h,
        s: 100.0,
        v: 100.0,
    }));
    let hex = to_hex(to_rgb(c));
    let (top, along) = (100.0 - c.v, c.h / 3.6);
    rsx! {
        div { class: if disabled { "color-picker disabled" } else { "color-picker" }, dir: "ltr", "data-testid": "{testid}",
            Slider {
                drag: area, class: "cp-area", testid: "{testid}-area", style: "background:{SHADES},{pure}", max: "100",
                label: t!("components-color-picker-area"), now: None,
                text: t!("components-color-picker-area-value", saturation = s, brightness = v),
                span { class: "cp-marker", "aria-hidden": "true", style: "left:{c.s}%;top:{top}%;background:{hex};{RING}" }
            }
            Slider {
                drag: hue, class: "cp-hue", testid: "{testid}-hue", style: "", max: "360",
                label: t!("components-color-picker-hue"), now: Some(format!("{h}")),
                text: t!("components-color-picker-hue-value", degrees = h),
                div { class: "cp-hue-bar", "aria-hidden": "true", style: "background:{HUES}" }
                span { class: "cp-marker", "aria-hidden": "true", style: "left:{along}%;background:{pure};{RING}" }
            }
        }
    }
}
