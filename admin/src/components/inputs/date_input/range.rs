//! DateRangeInput: a first and a last day typed in the locale's order, plus a calendar popover
//! where two clicks choose the range, and quick ranges (today, last 7 days, this month…) for
//! filters. The two values go in and out as ISO 8601; an empty one is open-ended.

use super::calendar::Calendar;
use super::clean::clean_date;
use super::grid::{clamp_day, quick_ranges};
use super::input::{date_check, limit, CalendarButton};
use super::locale::{browser_locale, format_date, style_of, DateStyle};
use super::range_exit::exits;
use crate::components::{Popover, TypedInput};
use crate::i18n::t;
use crate::i18n::zone::today;
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;
use headla_core::time::Date;

/// What a DateRangeInput is given.
#[derive(Props, Clone, PartialEq)]
pub struct RangeProps {
    pub from: String,
    pub to: String,
    pub onchange: EventHandler<(String, String)>,
    #[props(default)]
    pub id: String,
    #[props(default)]
    pub testid: String,
    #[props(default)]
    pub aria_label: String,
    #[props(default)]
    pub min: String,
    #[props(default)]
    pub max: String,
    /// Offer today, last 7 days, this month… in the popover.
    #[props(default = true)]
    pub quick: bool,
    #[props(default)]
    pub disabled: bool,
    #[props(default)]
    pub invalid: bool,
}

/// One typed day of the range (no box of its own).
#[derive(Props, Clone, PartialEq)]
struct OneDay {
    value: String,
    label: String,
    /// What the empty field says ("Start date"): a word, not the pattern of the digits twice (issue #341).
    hint: String,
    testid: String,
    style: DateStyle,
    limits: (Option<Date>, Option<Date>),
    invalid: bool,
    disabled: bool,
    onchange: EventHandler<String>,
}

#[component]
fn RangeDay(day: OneDay) -> Element {
    let shown = Date::parse_iso(&day.value)
        .map(|d| format_date(d, day.style))
        .unwrap_or_default();
    rsx! {
        TypedInput {
            shown, check: date_check(day.style, day.limits.0, day.limits.1, false), onchange: day.onchange, value: day.value.clone(),
            testid: day.testid.clone(), aria_label: day.label.clone(), placeholder: day.hint.clone(),
            inputmode: "numeric", disabled: day.disabled, invalid: day.invalid, bare: true, clean: Some(Callback::new(|t: String| clean_date(&t))),
        }
    }
}

/// The quick ranges, as a list of buttons.
#[component]
fn Quick(
    testid: String,
    limits: (Option<Date>, Option<Date>),
    on_pick: EventHandler<(Date, Date)>,
) -> Element {
    let (lo, hi) = limits;
    rsx! {
        ul { class: "quick-ranges", "aria-label": t!("components-date-input-quick-ranges"),
            for (label, a, b) in quick_ranges(today()) {
                li { key: "{label}",
                    button { class: "quick", r#type: "button", "data-testid": "{testid}-quick-{label}",
                        onclick: move |_| on_pick.call((clamp_day(a, lo, hi), clamp_day(b, lo, hi))), "{label}" }
                }
            }
        }
    }
}

/// What the popover of a range is given.
#[derive(Props, Clone, PartialEq)]
struct RangePanel {
    id: String,
    testid: String,
    quick: bool,
    limits: (Option<Date>, Option<Date>),
    anchor: Signal<Option<Date>>,
    focus: Signal<Date>,
    days: (Option<Date>, Option<Date>),
    style: DateStyle,
    locale: String,
    finish: EventHandler<(Date, Date)>,
    pick: EventHandler<Date>,
    clear: EventHandler<()>,
}

#[component]
fn RangeBody(panel: RangePanel) -> Element {
    let RangePanel {
        id,
        testid,
        quick,
        limits,
        anchor,
        focus,
        days,
        style,
        locale,
        finish,
        pick,
        clear,
    } = panel;
    let choosing = anchor().is_some();
    rsx! {
        div { class: "range-pop",
            if quick { Quick { testid, limits, on_pick: finish } }
            div { class: "cal",
                Calendar { id, focus, style, locale, selected: anchor().or(days.0), range_end: if choosing { None } else { days.1 },
                    min: limits.0, max: limits.1, on_pick: pick }
                div { class: "cal-foot",
                    button { class: "btn btn-subtle btn-sm", r#type: "button", onclick: move |_| clear.call(()), {t!("common-clear")} }
                }
            }
        }
    }
}

/// What picking in the calendar does: the first click starts a range, the second ends it.
fn picking(
    anchor: Signal<Option<Date>>,
    onchange: EventHandler<(String, String)>,
    finish: EventHandler<(Date, Date)>,
) -> EventHandler<Date> {
    let mut anchor = anchor;
    EventHandler::new(move |d: Date| {
        let first: Option<Date> = *anchor.peek();
        match first {
            None => {
                anchor.set(Some(d));
                onchange.call((d.iso(), String::new()));
            }
            Some(a) => finish.call((a.min(d), a.max(d))),
        }
    })
}

/// A first and a last day, either of them open.
type Limits = (Option<Date>, Option<Date>);

impl RangePanel {
    fn new(
        props: &RangeProps,
        (id, locale, style): (String, String, DateStyle),
        (limits, days): (Limits, Limits),
        (anchor, focus): (Signal<Option<Date>>, Signal<Date>),
        (finish, pick, clear): (
            EventHandler<(Date, Date)>,
            EventHandler<Date>,
            EventHandler<()>,
        ),
    ) -> RangePanel {
        RangePanel {
            id,
            testid: props.testid.clone(),
            quick: props.quick,
            limits,
            anchor,
            focus,
            days,
            style,
            locale,
            finish,
            pick,
            clear,
        }
    }
}

/// The two typed days with the dash between them.
#[derive(Props, Clone, PartialEq)]
struct Typed {
    range: RangeProps,
    style: DateStyle,
    limits: (Option<Date>, Option<Date>),
    invalid: bool,
}

#[component]
fn TypedDays(typed: Typed) -> Element {
    let Typed {
        range: r,
        style,
        limits,
        invalid,
    } = typed;
    let (onchange, disabled) = (r.onchange, r.disabled);
    let one = |value: &str, label: &str, suffix: &str, change: EventHandler<String>| OneDay {
        value: value.to_string(),
        label: label.to_string(),
        // "From any day to any day" while empty: the words before the boxes already say which day is which (review 2 of #109).
        hint: t!("components-date-input-any-day"),
        testid: format!("{}-{suffix}", r.testid),
        style,
        limits,
        invalid,
        disabled,
        onchange: change,
    };
    let (to, from) = (r.to.clone(), r.from.clone());
    let first = one(
        &r.from,
        &t!("components-date-input-from"),
        "from",
        EventHandler::new(move |v: String| onchange.call((v, to.clone()))),
    );
    let last = one(
        &r.to,
        &t!("components-date-input-to"),
        "to",
        EventHandler::new(move |v: String| onchange.call((from.clone(), v))),
    );
    // Words, not a dash, say which day is which ("From … to …", issue #341); each field keeps its own name for a screen reader.
    rsx! {
        span { class: "range-sep range-from", "aria-hidden": "true", {t!("components-date-input-from")} }
        RangeDay { day: first }
        span { class: "range-sep", "aria-hidden": "true", {t!("components-date-input-to-between")} }
        RangeDay { day: last }
    }
}

#[component]
pub fn DateRangeInput(props: RangeProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("range")
        } else {
            given
        }
    });
    let locale = browser_locale();
    let style = style_of(&locale);
    let limits = (limit(&props.min), limit(&props.max));
    let days = (Date::parse_iso(&props.from), Date::parse_iso(&props.to));
    let (open, mut anchor, mut focus) = (
        use_signal(|| false),
        use_signal(|| None::<Date>),
        use_signal(today),
    );
    let (box_id, button) = (format!("{id}-box"), format!("{id}-btn"));
    let (finish, clear) = exits(props.onchange, (open, anchor), button.clone());
    let invalid = props.invalid || matches!(days, (Some(a), Some(b)) if a > b);
    let name = if props.aria_label.is_empty() {
        t!("components-date-input-date-range").to_string()
    } else {
        props.aria_label.clone()
    };
    let on_open = move |()| {
        focus.set(clamp_day(days.0.unwrap_or_else(today), limits.0, limits.1));
        anchor.set(None);
    };
    let pick = picking(anchor, props.onchange, finish);
    let panel = RangePanel::new(
        &props,
        (id, locale, style),
        (limits, days),
        (anchor, focus),
        (finish, pick, clear),
    );
    rsx! {
        div { id: "{box_id}", class: box_class("field-box range-box", invalid, props.disabled, false), role: "group",
            "aria-label": "{name}", "data-testid": "{props.testid}",
            TypedDays { typed: Typed { range: props.clone(), style, limits, invalid } }
            CalendarButton { id: button.clone(), testid: props.testid.clone(), name: t!("components-date-input-choose-dates"), open, disabled: props.disabled, on_open }
            Popover { id: button, anchor: box_id.clone(), open, label: t!("components-date-input-choose-dates"), align_start: true, first: "[data-day-focus]",
                testid: "{props.testid}-calendar", RangeBody { panel } }
        }
    }
}
