//! DateTimeInput: a date and a time side by side, with "at" between them and the note of the zone the time is read in (the one the
//! admin writes times in unless told, issue #109). With `quick` (issue #250) a Now button puts the day and the time now in that zone, and Clear empties
//! both. Now keeps to the field's step and is disabled on a day outside its limits (review of #400). The value is
//! `2026-11-26T09:30` (see `time.rs` for how it is joined and split).

use super::grid::allowed;
use super::input::DateInput;
use super::picker::now_allowed;
use super::quick::QuickButtons;
use super::time::{date_of, join, time_of, time_text, TimeInput};
use crate::components::inputs::frame::field_props;
use crate::i18n::zone::clock_now;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::time::{Date, Time};

field_props! {
    /// What a DateTimeInput is given.
    pub struct DateTimeProps limits {
        pub value: String,
        pub onchange: EventHandler<String>,
        /// The time zone the time is read in (the words shown under the field).
        #[props(default)]
        pub zone: String,
        /// The minutes between the times the picker offers (0: the default).
        #[props(default)]
        pub step: u32,
        /// Now and Clear buttons beside the two boxes (issue #250).
        #[props(default)]
        pub quick: bool,
        /// A note of the zone of its own, in place of the zone's name (the item form also says the person's own zone, issue #109).
        #[props(default)]
        pub zone_note: Option<Element>,
        /// An action after Now and Clear, in their row (the item form's Change time zone, review of issue #109).
        #[props(default)]
        pub zone_action: Option<Element>,
        /// The zone's short name in the time box, after the time ("UTC"), so the time is never read without it (the item form,
        /// review of #109).
        #[props(default)]
        pub zone_beside: bool,
    }
}

/// The zone in use as an editor knows it, and whether it is UTC: the zone given ("UTC", the name shown on clocks and in
/// calendars), else the zone the admin writes times in (the person's, the project's or the browser's, issue #109), in words with its
/// offset ("Berlin (UTC+01:00)", review of issue #250).
fn zone_said(given: &str) -> (String, bool) {
    if !given.is_empty() {
        return (given.to_string(), given == "UTC");
    }
    let name = crate::i18n::zone::zone_name();
    // UTC is a technical word for an editor: a time zone of UTC is said in words (issue #341).
    if name == "UTC" {
        return (t!("components-date-input-universal-time").to_string(), true);
    }
    (crate::i18n::zone::label(&name), false)
}

/// The short name of the zone written in the time box ("UTC", "UTC+06:30"), so the time is never read without its zone (review of
/// issue #109): the zone given when it is one, else the zone the admin writes times in.
fn zone_short(given: &str) -> String {
    if given.is_empty() {
        crate::i18n::zone::short_name()
    } else {
        given.to_string()
    }
}

/// A limit of the field: its day, and its time when it has one (`2026-11-26` or `2026-11-26T09:30`).
pub(super) type Limit = (Date, Option<Time>);

/// What Now puts in for the day `day` at `time`: the time on the nearest step that keeps to the limits (a limit's time counts
/// on its own day), or None when the day is outside the limits or no step fits (review 1 of #429).
pub(super) fn now_in(
    day: Date,
    time: Time,
    step: u32,
    lo: Option<Limit>,
    hi: Option<Limit>,
) -> Option<String> {
    let days = (lo.map(|l| l.0), hi.map(|h| h.0));
    if !allowed(day, days.0, days.1) {
        return None;
    }
    let on_day = |l: Option<Limit>| l.filter(|l| l.0 == day).and_then(|l| l.1);
    let at = now_allowed(time, step, on_day(lo), on_day(hi))?;
    Some(join(&day.iso(), &at.iso()))
}

/// The date and time now in the zone, as a value Now puts in (None when today is outside the limits).
pub(super) fn now_value(
    utc: bool,
    step: u32,
    lo: Option<Limit>,
    hi: Option<Limit>,
) -> Option<String> {
    let (day, time) = clock_now(utc);
    now_in(day, time, step, lo, hi)
}

/// The day a picked time goes on: the date there, or today in the zone the field is read in (review of #400: not the browser's
/// day, which is another day than UTC's near midnight).
pub(super) fn day_for_time(date: &str, utc: bool) -> String {
    if date.is_empty() {
        clock_now(utc).0.iso()
    } else {
        date.to_string()
    }
}

/// A limit read from its text: the day, and the time after the `T` when there is one; None when there is no sound day.
pub(super) fn limit_of(text: &str) -> Option<Limit> {
    let day = Date::parse_iso(text.split_once('T').map_or(text, |(d, _)| d))?;
    Some((day, text.contains('T').then(|| time_of(text)).flatten()))
}

#[component]
pub fn DateTimeInput(props: DateTimeProps) -> Element {
    let id = super::time::use_own_id(&props.id, "datetime");
    let (zone, utc) = zone_said(&props.zone);
    let (date, time) = (date_of(&props.value), time_text(&props.value));
    let (for_date, for_time, onchange) = (time.clone(), date.clone(), props.onchange);
    let name = |what: &str| {
        if props.aria_label.is_empty() {
            what.to_string()
        } else {
            format!("{}, {}", props.aria_label, what.to_lowercase())
        }
    };
    let quick = props.quick && !props.disabled && !props.readonly;
    let (step, lo, hi) = (props.step, limit_of(&props.min), limit_of(&props.max));
    rsx! {
        div { class: format!("datetime-input{}{}", if quick { " with-quick" } else { "" }, if props.zone_beside { " with-zone" } else { "" }),
            id: "{id}", "data-testid": "{props.testid}",
            "data-value": "{props.value}", role: "group", "aria-label": name(&t!("components-date-input-date-and-time")),
            DateInput { value: date, aria_label: name(&t!("components-date-input-date")), testid: "{props.testid}-date", min: props.min.clone(), max: props.max.clone(),
                disabled: props.disabled, readonly: props.readonly, invalid: props.invalid,
                onchange: move |d: String| {
                    // Picking a day keeps the time that is there; a new date and time starts at the time now.
                    let sound = headla_core::time::Date::parse_iso(&d).is_some();
                    let at = if for_date.is_empty() && sound { clock_now(utc).1.iso() } else { for_date.clone() };
                    onchange.call(join(&d, &at));
                } }
            // "at" between the day and the time, as the lists write a time (issue #341).
            span { class: "datetime-at", "aria-hidden": "true", {t!("components-date-input-at")} }
            TimeInput { value: time, aria_label: name(&t!("components-date-input-time")), testid: "{props.testid}-time", step: props.step,
                zone: if props.zone_beside { zone_short(&props.zone) } else { String::new() },
                disabled: props.disabled, readonly: props.readonly, invalid: props.invalid,
                onchange: move |t: String| {
                    onchange.call(join(&day_for_time(&for_time, utc), &t));
                } }
            if quick {
                QuickButtons { field: props.aria_label.clone(), testid: props.testid.clone(), can_clear: !props.value.is_empty(),
                    can_now: now_value(utc, step, lo, hi).is_some(),
                    on_now: move |()| if let Some(v) = now_value(utc, step, lo, hi) { onchange.call(v) },
                    on_clear: move |()| onchange.call(String::new()), extra: props.zone_action.clone() }
            }
            // The note of the zone in use goes under the boxes, so two fields side by side start their boxes on one line; on a phone
            // Now and Clear start a row of their own under it, at the left edge of the field (reviews of #250 and #431).
            div { class: "description zone-note",
                if let Some(note) = props.zone_note.clone() { {note} } else {
                    span { "data-testid": "{props.testid}-zone", {t!("components-date-input-time-zone", zone = isolate(&zone))} }
                }
            }
        }
    }
}
