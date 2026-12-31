//! The time picker of a time box (issue #250): two lists side by side under the headings Hour and Minute, with a colon between
//! them, the hours and the minutes in the steps the field allows (WAI-ARIA Authoring Practices "Listbox", selection follows focus).
//! Only the chosen option of each list is in the Tab sequence; Arrow Up and Down move by one, Home and End to the ends, and moving
//! chooses. Hours outside the limits are not offered, a minute outside them is dimmed, and a line under the lists says the limits.
//! A click or Enter on a minute closes the picker. Each list shows five rows and starts with two empty ones, so the chosen option of
//! each list stands on the middle row, level with the colon; a list with more rows than that scrolls, and its scroll bar says so.

use crate::components::focus;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::presentation::DEFAULT_STEP;
use headla_core::time::Time;

/// The rows a list shows at once (the middle one holds the chosen option).
const VISIBLE_ROWS: usize = 5;

/// The step in minutes the picker uses: the field's, when it divides an hour, else the default.
pub fn step_of(step: u32) -> u32 {
    if step == 0 || 60 % step != 0 {
        DEFAULT_STEP
    } else {
        step
    }
}

/// The minutes the picker offers: 0, then every `step` minutes.
pub fn minutes(step: u32) -> Vec<u32> {
    (0..60).step_by(step_of(step) as usize).collect()
}

/// Is `t` between the limits?
pub fn within(t: Time, lo: Option<Time>, hi: Option<Time>) -> bool {
    lo.is_none_or(|l| t >= l) && hi.is_none_or(|h| t <= h)
}

/// Can hour `h` be chosen: is a minute of it on the step between the limits (review of #400: 9 with 09:50 and quarter hours is not)?
pub fn hour_allowed(h: u32, step: u32, lo: Option<Time>, hi: Option<Time>) -> bool {
    first_minute(h, step, lo, hi).is_some()
}

/// The first time of hour `h` on the step that is between the limits.
fn first_minute(h: u32, step: u32, lo: Option<Time>, hi: Option<Time>) -> Option<Time> {
    minutes(step)
        .into_iter()
        .filter_map(|m| Time::new(h, m))
        .find(|t| within(*t, lo, hi))
}

/// The step a field sets itself (more than a minute, dividing an hour); None when the picker only uses its default.
fn set_step(step: u32) -> Option<u32> {
    (step > 1 && 60 % step == 0).then_some(step)
}

/// The limits and the step of a time in words ("Between 08:00 and 18:00, in 15-minute steps"); None without either.
pub fn limits_said(lo: Option<Time>, hi: Option<Time>, step: u32) -> Option<String> {
    let range = match (lo, hi) {
        (Some(l), Some(h)) => Some(t!(
            "components-date-input-allowed-between",
            from = isolate(&l.iso()),
            to = isolate(&h.iso())
        )),
        (Some(l), None) => Some(t!(
            "components-date-input-allowed-from",
            from = isolate(&l.iso())
        )),
        (None, Some(h)) => Some(t!(
            "components-date-input-allowed-until",
            to = isolate(&h.iso())
        )),
        (None, None) => None,
    };
    match (range, set_step(step)) {
        (Some(r), Some(s)) => Some(format!(
            "{r}, {}",
            t!("components-date-input-in-steps", step = s)
        )),
        (Some(r), None) => Some(r),
        (None, Some(s)) => Some(t!("components-date-input-steps-only", step = s)),
        (None, None) => None,
    }
}

/// What Now puts in a time (second review of issue #250): the time `now`, on the nearest step the field sets (never past the last
/// one of the day), and inside the limits (the nearest one that lies on a step). None when no step lies inside the limits, so Now
/// is disabled then (review of #400: 09:50 to 09:55 in quarter hours).
pub fn now_allowed(now: Time, step: u32, lo: Option<Time>, hi: Option<Time>) -> Option<Time> {
    let s = set_step(step).unwrap_or(1);
    let mins = |t: Time| t.h * 60 + t.mi;
    let last = 1440 - s;
    let mut m = ((mins(now) + s / 2) / s * s).min(last);
    if let Some(h) = hi {
        m = m.min(mins(h) / s * s);
    }
    if let Some(l) = lo {
        m = m.max(mins(l).div_ceil(s) * s).min(last);
    }
    let t = Time::new(m / 60, m % 60)?;
    within(t, lo, hi).then_some(t)
}

/// The option a key moves to in a list of `len` options from `at`, skipping those `ok` refuses; None for another key.
pub fn moved(len: usize, at: usize, key: &str, ok: impl Fn(usize) -> bool) -> Option<usize> {
    let order: Vec<usize> = match key {
        "ArrowDown" => (at + 1..len).collect(),
        "ArrowUp" => (0..at).rev().collect(),
        "Home" => (0..len).collect(),
        "End" => (0..len).rev().collect(),
        _ => return None,
    };
    Some(order.into_iter().find(|i| ok(*i)).unwrap_or(at))
}

/// The time an hour makes with the minute that was there (or the first minute of the hour that is allowed); None when no minute
/// of the hour is allowed (review of #400: never a time outside the limits).
pub fn with_hour(
    was: Option<Time>,
    h: u32,
    step: u32,
    lo: Option<Time>,
    hi: Option<Time>,
) -> Option<Time> {
    was.and_then(|w| Time::new(h, w.mi))
        .filter(|t| within(*t, lo, hi))
        .or_else(|| first_minute(h, step, lo, hi))
}

/// The option Enter or Space chooses in a list: the focused one, only when it can be chosen (review of #400: a click focuses a
/// disabled option too, and a new hour can leave the focus on a minute that is no longer allowed).
pub fn enter_picks(items: &[(u32, bool)], i: usize) -> Option<u32> {
    items.get(i).filter(|(_, ok)| *ok).map(|(n, _)| *n)
}

/// One list of the picker: its options as (number, can be chosen).
#[derive(Props, Clone, PartialEq)]
struct ColumnProps {
    id: String,
    /// The id of the heading that names the list.
    head: String,
    items: Vec<(u32, bool)>,
    selected: Option<u32>,
    first: bool,
    on_pick: EventHandler<(u32, bool)>,
}

#[component]
fn Column(props: ColumnProps) -> Element {
    let p = props;
    // The chosen option goes to the row the colon is level with, so the chosen hour and minute share one row (issue #250).
    let (list, chosen) = (p.id.clone(), p.selected);
    use_effect(use_reactive((&chosen,), move |(chosen,)| {
        if let Some(n) = chosen {
            crate::platform::scroll::centre_option(&list, &format!("{list}-{n}"));
        }
    }));
    let scrolls = if p.items.len() > VISIBLE_ROWS {
        " scrolls"
    } else {
        ""
    };
    // A list that scrolls shows half of the row past its edge: that is the cue that more rows follow, meant as it is.
    let at = p
        .items
        .iter()
        .position(|(n, ok)| Some(*n) == p.selected && *ok);
    let tab = at
        .or_else(|| p.items.iter().position(|(_, ok)| *ok))
        .unwrap_or(0);
    let items = p.items.clone();
    let (id, on_pick) = (p.id.clone(), p.on_pick);
    let on_key = Callback::new(move |(i, e): (usize, KeyboardEvent)| {
        let key = e.key().to_string();
        if e.key() == Key::Enter || key == " " {
            e.prevent_default();
            if let Some(n) = enter_picks(&items, i) {
                on_pick.call((n, true));
            }
        } else if let Some(to) = moved(items.len(), i, &key, |j| items[j].1) {
            e.prevent_default();
            focus(&format!("{id}-{}", items[to].0));
            on_pick.call((items[to].0, false));
        }
    });
    rsx! {
        div { class: "time-col{scrolls}", role: "listbox", "aria-labelledby": "{p.head}", id: "{p.id}", "data-testid": "{p.id}", "data-layout-ok": (p.items.len() > VISIBLE_ROWS).then_some("cut-off: the half row past the edge says that the list scrolls"),
            for (i, (n, ok)) in p.items.iter().copied().enumerate() {
                div { key: "{n}", id: "{p.id}-{n}", role: "option", class: if Some(n) == p.selected { "time-opt chosen" } else { "time-opt" },
                    tabindex: if i == tab { "0" } else { "-1" }, "aria-selected": if Some(n) == p.selected { "true" } else { "false" },
                    "aria-disabled": if ok { "false" } else { "true" }, "data-time-focus": (p.first && i == tab).then_some("true"),
                    onclick: move |_| if ok { on_pick.call((n, true)) },
                    onkeydown: move |e| on_key.call((i, e)),
                    "{n:02}"
                }
            }
        }
    }
}

/// What a TimePicker is given.
#[derive(Props, Clone, PartialEq)]
pub struct PickerProps {
    pub id: String,
    pub value: Option<Time>,
    pub step: u32,
    pub min: Option<Time>,
    pub max: Option<Time>,
    /// The time chosen, and whether the choice is done (a minute was clicked or Enter was pressed).
    pub on_pick: EventHandler<(Time, bool)>,
}

#[component]
pub fn TimePicker(props: PickerProps) -> Element {
    let p = props;
    let (value, step, lo, hi, on_pick) = (p.value, p.step, p.min, p.max, p.on_pick);
    // Only the hours that can be chosen are offered (review of issue #250: a struck-out hour read as an error).
    let hours: Vec<(u32, bool)> = (0..24)
        .filter(|h| hour_allowed(*h, step, lo, hi))
        .map(|h| (h, true))
        .collect();
    // With no time yet, the minutes shown are those of the first hour offered.
    let hour = value.map_or(hours.first().map_or(0, |h| h.0), |v| v.h);
    let mins: Vec<(u32, bool)> = minutes(step)
        .into_iter()
        .map(|m| (m, Time::new(hour, m).is_some_and(|t| within(t, lo, hi))))
        .collect();
    let (hours_head, minutes_head) = (
        format!("{}-hours-head", p.id),
        format!("{}-minutes-head", p.id),
    );
    rsx! {
        div { class: "time-pick",
            div { class: "time-head", id: "{hours_head}", {t!("components-date-input-hour")} }
            div {}
            div { class: "time-head", id: "{minutes_head}", {t!("components-date-input-minute")} }
            Column { id: "{p.id}-hours", head: hours_head.clone(), items: hours, selected: value.map(|v| v.h), first: true,
                on_pick: move |(h, _): (u32, bool)| if let Some(t) = with_hour(value, h, step, lo, hi) { on_pick.call((t, false)) } }
            div { class: "time-colon", "aria-hidden": "true", ":" }
            Column { id: "{p.id}-minutes", head: minutes_head.clone(), items: mins, selected: value.map(|v| v.mi), first: false,
                on_pick: move |(m, done): (u32, bool)| on_pick.call((Time { h: hour, mi: m }, done)) }
            if let Some(said) = limits_said(lo, hi, step) {
                div { class: "time-limits", "data-testid": "{p.id}-limits", "{said}" }
            }
        }
    }
}
