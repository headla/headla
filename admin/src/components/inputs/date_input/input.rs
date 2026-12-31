//! DateInput: a text field that takes a typed date in the locale's order (and always the ISO
//! form), with a button that opens the calendar in the shared popover (WAI-ARIA Authoring Practices
//! "Date Picker Dialog"). The value goes in and out as ISO 8601 (`2026-11-26`); an empty value is
//! no date. With `quick`, Today and Clear buttons sit beside the box (issue #250). Typing a whole valid date sets the value at once; text that is not a date (or lies
//! outside `min` and `max`) is never repaired: it stays in the field as typed, the field is invalid with a message under it naming
//! the order that is read, and the text is passed on as typed (so a form knows it is wrong and does not save it).

use super::calendar::Calendar;
use super::clean::clean_date;
use super::grid::{allowed, clamp_day};
use super::locale::{browser_locale, format_date, parse_typed, placeholder, style_of, DateStyle};
use super::quick::QuickButtons;
use super::words::{clean_words, read_day};
use crate::components::icons;
use crate::components::inputs::frame::field_props;
use crate::components::{Check, Popover, TypedInput};
use crate::i18n::zone::today;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::time::Date;

/// A limit given as ISO text (empty: none).
pub fn limit(text: &str) -> Option<Date> {
    Date::parse_iso(text)
}

/// What is said when text is not a date (inside the limits, when there are any).
pub fn expected_date(min: &str, max: &str) -> String {
    let style = style_of(&browser_locale());
    let mut said = t!(
        "components-date-input-expected-date",
        style = isolate(&placeholder(style)),
        example = isolate(&format_date(today(), style))
    )
    .to_string();
    for (limit_text, key) in [(min, "from"), (max, "until")] {
        if let Some(d) = limit(limit_text) {
            let day = isolate(&format_date(d, style));
            said.push(' ');
            said.push_str(&match key {
                "from" => t!("components-date-input-expected-from", day = day),
                _ => t!("components-date-input-expected-until", day = day),
            });
        }
    }
    said
}

/// What typed text is for a date field: nothing, a date inside the limits (as ISO text), or neither.
/// With `words` the box writes its day with the month in words, and that text is read as the day it says, whatever the order of the locale and
/// whatever the box held before.
pub fn date_check(
    style: DateStyle,
    lo: Option<Date>,
    hi: Option<Date>,
    words: bool,
) -> Callback<String, Check> {
    Callback::new(move |text: String| check_text(&text, style, (lo, hi), words))
}

/// The check of one text, apart from the callback that holds its settings.
pub fn check_text(
    text: &str,
    style: DateStyle,
    limits: (Option<Date>, Option<Date>),
    words: bool,
) -> Check {
    if text.trim().is_empty() {
        return Check::Empty;
    }
    let day = words
        .then(|| read_day(text))
        .flatten()
        .or_else(|| parse_typed(text, style));
    match day.filter(|d| allowed(*d, limits.0, limits.1)) {
        Some(d) => Check::Valid(d.iso()),
        None => Check::Invalid,
    }
}

field_props! {
    /// What a DateInput is given.
    pub struct DateProps limits {
        pub value: String,
        pub onchange: EventHandler<String>,
        /// Today and Clear buttons beside the box (issue #250).
        #[props(default)]
        pub quick: bool,
        /// The grey hint an empty box shows ("No end date"); empty: the order of the locale ("dd/mm/yyyy").
        #[props(default)]
        pub placeholder: String,
        /// The box writes the day with its month in words ("Jan 4, 2027") as every list does, so "01/04/2027" is never read as two days (issue #1519).
        #[props(default)]
        pub words: bool,
    }
}

/// The button that opens the calendar; its name says which date is chosen.
#[derive(Props, Clone, PartialEq)]
pub struct ButtonProps {
    pub id: String,
    pub testid: String,
    pub name: String,
    pub open: Signal<bool>,
    pub disabled: bool,
    pub on_open: EventHandler<()>,
}

#[component]
pub fn CalendarButton(props: ButtonProps) -> Element {
    let (mut open, on_open) = (props.open, props.on_open);
    rsx! {
        button {
            id: "{props.id}", class: "field-btn icon-tip", r#type: "button", disabled: props.disabled,
            "aria-label": "{props.name}", "aria-haspopup": "dialog", "aria-expanded": if open() { "true" } else { "false" },
            "data-testid": "{props.testid}-open",
            onclick: move |_| {
                on_open.call(());
                open.set(!open());
            },
            {icons::icon("calendar", 16)}
        }
    }
}

/// The name of the calendar button: it says which date is chosen.
fn button_name(day: Option<Date>, style: DateStyle) -> String {
    match day {
        Some(d) => t!(
            "components-date-input-choose-date-selected",
            style = isolate(&format_date(d, style))
        ),
        None => t!("components-date-input-choose-date").to_string(),
    }
}

#[component]
pub fn DateInput(props: DateProps) -> Element {
    let id = super::time::use_own_id(&props.id, "date");
    let (locale, open) = (browser_locale(), use_signal(|| false));
    let style = style_of(&locale);
    let (lo, hi) = (limit(&props.min), limit(&props.max));
    let day = Date::parse_iso(&props.value);
    let mut focus = use_signal(today);
    let (box_id, button) = (format!("{id}-box"), format!("{id}-btn"));
    let (onchange, mut open_sig) = (props.onchange, open);
    let choose = {
        let button = button.clone();
        EventHandler::new(move |d: Date| {
            onchange.call(d.iso());
            open_sig.set(false);
            crate::components::focus(&button);
        })
    };
    let name = button_name(day, style);
    let in_words = day
        .filter(|_| props.words)
        .and_then(|d| crate::i18n::dates::calendar_day(&d.iso(), &crate::i18n::env()));
    let shown = in_words.unwrap_or_else(|| day.map(|d| format_date(d, style)).unwrap_or_default());
    let clean: fn(String) -> String = if props.words {
        |t| clean_words(&t)
    } else {
        |t| clean_date(&t)
    };
    let field = rsx! {
        TypedInput {
            shown, check: date_check(style, lo, hi, props.words), onchange,
            value: props.value.clone(), id: id.clone(), box_id: box_id.clone(), testid: props.testid.clone(),
            expected: expected_date(&props.min, &props.max), keep_wrong: true, clean: Some(Callback::new(clean)),
            aria_label: props.aria_label.clone(), placeholder: if props.placeholder.is_empty() { t!("components-date-input-pick-date").to_string() } else { props.placeholder.clone() }, inputmode: "numeric",
            disabled: props.disabled, readonly: props.readonly, invalid: props.invalid,
            CalendarButton { id: button.clone(), testid: props.testid.clone(), name, open, disabled: props.disabled || props.readonly,
                on_open: move |()| focus.set(clamp_day(day.unwrap_or_else(today), lo, hi)) }
            Popover { id: button, anchor: box_id, open, label: t!("components-date-input-choose-date"), align_start: true, first: "[data-day-focus]",
                testid: "{props.testid}-calendar",
                Calendar { id, focus, style, locale, selected: day, min: lo, max: hi, on_pick: choose }
                div { class: "cal-foot",
                    button { class: "btn btn-subtle btn-sm", r#type: "button",
                        onclick: move |_| choose.call(clamp_day(today(), lo, hi)), {t!("common-today")} }
                }
            }
        }
    };
    if !props.quick || props.disabled || props.readonly {
        return field;
    }
    rsx! {
        div { class: "date-row",
            {field}
            QuickButtons { field: props.aria_label.clone(), testid: props.testid.clone(), day: true, can_now: allowed(today(), lo, hi),
                can_clear: !props.value.is_empty(), on_now: move |()| onchange.call(today().iso()), on_clear: move |()| onchange.call(String::new()) }
        }
    }
}
