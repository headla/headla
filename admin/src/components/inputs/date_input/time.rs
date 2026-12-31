//! TimeInput: a clock time typed as `09:30`, or chosen in the picker its clock button opens (issue #250), with Now and Clear
//! buttons beside it when asked. The values of a date and time (`datetime.rs`) are joined and split here too.
//! Times go in and out as `HH:MM`, date and time together as `2026-11-26T09:30`, with no time zone
//! in the value: the input says in which zone the time is read (the browser's unless told). Arrow
//! Up and Arrow Down change the time by a minute, Page Up and Page Down by an hour. A time is read as `14:45`, `9:30`, `930`, `9pm`
//! or `9:30 pm`; text that is none of these stays as typed with a message under it, and goes on as typed: in a date and time a part
//! that is not valid makes the whole value one with a `\u{1f}` between the two texts, which is never a date and time (so a form refuses it).

use super::clean::clean_time;
use super::clock::parse_clock;
use super::picker::{limits_said, now_allowed, TimePicker};
use super::quick::QuickButtons;
use crate::components::{icons, inputs::frame::field_props, Check, Popover, TypedInput};
use crate::i18n::zone::clock_now;
use crate::i18n::{isolate, t};
use crate::util::unique_id;
use dioxus::prelude::*;
use headla_core::time::Time;

/// The time in `value` (`HH:MM`, or the time part of a date and time).
pub fn time_of(value: &str) -> Option<Time> {
    Time::parse(value.split_once('T').map_or(value, |(_, t)| t))
}

/// What stands between the two texts of a date and time of which one is not valid.
pub const WRONG: char = '\u{1f}';

/// The date in a `2026-11-26T09:30` value (the text typed, when that was not a date).
pub fn date_of(value: &str) -> String {
    if let Some((d, _)) = value.split_once(WRONG) {
        return d.to_string();
    }
    value.split_once('T').map_or("", |(d, _)| d).to_string()
}

/// The text the time field shows for a value: the time, or the text typed when that was not a time.
pub fn time_text(value: &str) -> String {
    match value.split_once(WRONG) {
        Some((_, t)) => t.to_string(),
        None => time_of(value).map(Time::iso).unwrap_or_default(),
    }
}

/// The date and time `date` and `time` make: no date means no value. When one of the two is text that is not a date or a time,
/// the value is the two texts around [`WRONG`], and no valid date and time.
pub fn join(date: &str, time: &str) -> String {
    let sound = (date.is_empty() || headla_core::time::Date::parse_iso(date).is_some())
        && (time.is_empty() || Time::parse(time).is_some());
    match (date.is_empty(), time.is_empty()) {
        _ if !sound => format!("{date}{WRONG}{time}"),
        (true, _) => String::new(),
        (false, true) => format!("{date}T00:00"),
        (false, false) => format!("{date}T{time}"),
    }
}

/// What is said when text is not a time.
pub fn expected_time() -> String {
    t!("components-date-input-expected-time").to_string()
}

/// The time a key moves to: Arrow Up and Down by a minute, Page Up and Down by an hour.
pub fn key_time(t: Time, key: &str) -> Option<Time> {
    Some(match key {
        "ArrowUp" => t.add_minutes(1),
        "ArrowDown" => t.add_minutes(-1),
        "PageUp" => t.add_minutes(60),
        "PageDown" => t.add_minutes(-60),
        _ => return None,
    })
}

/// What typed text is for a time field.
fn time_check() -> Callback<String, Check> {
    Callback::new(|text: String| {
        if text.trim().is_empty() {
            return Check::Empty;
        }
        parse_clock(&text).map_or(Check::Invalid, |t| Check::Valid(t.iso()))
    })
}

field_props! {
    /// What a TimeInput is given.
    pub struct TimeProps limits {
        pub value: String,
        pub onchange: EventHandler<String>,
        /// The minutes between the times the picker offers (0: the default).
        #[props(default)]
        pub step: u32,
        /// Now and Clear buttons beside the box (issue #250).
        #[props(default)]
        pub quick: bool,
        /// The short name of the zone the time is in ("UTC"), written in the box after the time (review 3 of issue #109).
        #[props(default)]
        pub zone: String,
    }
}

/// The button in the time box that opens the picker; its name says which time is chosen.
#[component]
fn ClockButton(
    id: String,
    testid: String,
    chosen: Option<Time>,
    open: Signal<bool>,
    disabled: bool,
) -> Element {
    let mut open = open;
    let name = match chosen {
        Some(c) => t!(
            "components-date-input-choose-time-selected",
            time = isolate(&c.iso())
        ),
        None => t!("components-date-input-choose-time").to_string(),
    };
    rsx! {
        button {
            id: "{id}", class: "field-btn icon-tip", r#type: "button", disabled, "aria-label": "{name}", "aria-haspopup": "dialog",
            "aria-expanded": if open() { "true" } else { "false" },
            "data-testid": "{testid}-open", onclick: move |_| open.set(!open()),
            {icons::icon("clock", 16)}
        }
    }
}

/// The id an input was given, else a new one with `prefix`, kept for the life of the input.
pub(super) fn use_own_id(given: &str, prefix: &'static str) -> String {
    let given = given.to_string();
    use_hook(move || {
        if given.is_empty() {
            unique_id(prefix)
        } else {
            given
        }
    })
}

/// What choosing in the picker does: the time goes on, and a finished choice closes the picker and gives the focus back to its button.
fn picked(
    onchange: EventHandler<String>,
    open: Signal<bool>,
    button: String,
) -> EventHandler<(Time, bool)> {
    let mut open = open;
    EventHandler::new(move |(t, done): (Time, bool)| {
        onchange.call(t.iso());
        if done {
            open.set(false);
            crate::components::focus(&button);
        }
    })
}

#[component]
pub fn TimeInput(props: TimeProps) -> Element {
    let id = use_own_id(&props.id, "time");
    let open = use_signal(|| false);
    let now = Time::parse(&props.value);
    let (lo, hi) = (Time::parse(&props.min), Time::parse(&props.max));
    let (onchange, step) = (props.onchange, props.step);
    let on_key = move |e: KeyboardEvent| {
        if let Some(t) = key_time(now.unwrap_or(Time { h: 0, mi: 0 }), &e.key().to_string()) {
            e.prevent_default();
            onchange.call(t.iso());
        }
    };
    let (box_id, button) = (format!("{id}-box"), format!("{id}-btn"));
    let on_pick = picked(onchange, open, button.clone());
    let label = if props.aria_label.is_empty() {
        t!("common-time").to_string()
    } else {
        props.aria_label.clone()
    };
    let locked = props.disabled || props.readonly;
    let field = rsx! {
        TypedInput {
            shown: now.map(Time::iso).unwrap_or_default(), check: time_check(), onchange, value: props.value.clone(), id: id.clone(),
            box_id: box_id.clone(), class: "time-box", testid: props.testid.clone(), placeholder: t!("components-date-input-time-hint").to_string(), inputmode: "numeric",
            expected: expected_time(), keep_wrong: true, clean: Some(Callback::new(|t: String| clean_time(&t))),
            aria_label: label.clone(), disabled: props.disabled, readonly: props.readonly, invalid: props.invalid, on_key,
            if !props.zone.is_empty() {
                span { class: "field-unit", "aria-hidden": "true", "data-testid": "{props.testid}-zone-short", "{props.zone}" }
            }
            ClockButton { id: button.clone(), testid: props.testid.clone(), chosen: now, open, disabled: locked }
            Popover { id: button, anchor: box_id, open, label: t!("components-date-input-choose-time"), align_start: true,
                first: "[data-time-focus]", testid: "{props.testid}-picker",
                TimePicker { id: "{id}-pick", value: now, step: props.step, min: lo, max: hi, on_pick }
            }
        }
    };
    if !props.quick || locked {
        return field;
    }
    rsx! {
        div { class: "date-row",
            {field}
            // Now is disabled when no step lies inside the limits (review of #400).
            QuickButtons { field: label, testid: props.testid.clone(), can_clear: !props.value.is_empty(),
                can_now: now_allowed(clock_now(false).1, step, lo, hi).is_some(),
                on_now: move |()| if let Some(t) = now_allowed(clock_now(false).1, step, lo, hi) { onchange.call(t.iso()) },
                on_clear: move |()| onchange.call(String::new()) }
            // The hours and the step the field allows, under the box: they say why Now gives the time it gives (review of issue #250).
            if let Some(said) = limits_said(lo, hi, step) {
                div { class: "description date-note", "data-testid": "{props.testid}-limits", "{said}" }
            }
        }
    }
}

#[cfg(test)]
#[path = "time_tests.rs"]
mod tests;
