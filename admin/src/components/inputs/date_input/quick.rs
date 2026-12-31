//! The buttons beside a date, a time or a date and time (issue #250): Now (Today for a date) puts the current moment in, Clear
//! empties the field. Their names say which field they act on ("Set Starts to now"), so a form with several dates stays clear for a
//! screen reader; the words seen are part of that name.

use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// What the buttons are given.
#[derive(Props, Clone, PartialEq)]
pub struct QuickProps {
    /// The name of the field, for the names of the buttons (empty: the button's own word).
    pub field: String,
    pub testid: String,
    /// Today instead of Now (a date with no time).
    #[props(default)]
    pub day: bool,
    /// Now can be pressed (today is inside the limits).
    #[props(default = true)]
    pub can_now: bool,
    /// There is something to clear.
    pub can_clear: bool,
    pub on_now: EventHandler<()>,
    pub on_clear: EventHandler<()>,
    /// One more action of the field at the end of the row (the item form's Change time zone, review of issue #109).
    #[props(default)]
    pub extra: Option<Element>,
}

/// The name of a button: its word, or a sentence with the field's name.
fn named(field: &str, word: String, with_field: String) -> String {
    if field.is_empty() {
        word
    } else {
        with_field
    }
}

#[component]
pub fn QuickButtons(props: QuickProps) -> Element {
    let p = props;
    let field = p.field.clone();
    let (now_word, now_name) = if p.day {
        (
            t!("common-today").to_string(),
            named(
                &field,
                t!("common-today").to_string(),
                t!("components-date-input-today-for", field = isolate(&field)),
            ),
        )
    } else {
        (
            t!("components-date-input-now").to_string(),
            named(
                &field,
                t!("components-date-input-now").to_string(),
                t!("components-date-input-now-for", field = isolate(&field)),
            ),
        )
    };
    let clear_name = named(
        &field,
        t!("common-clear").to_string(),
        t!("components-date-input-clear-for", field = isolate(&field)),
    );
    let (on_now, on_clear) = (p.on_now, p.on_clear);
    rsx! {
        div { class: "date-quick",
            button { class: "btn btn-default", r#type: "button", disabled: !p.can_now, "aria-label": "{now_name}",
                "data-testid": "{p.testid}-now", onclick: move |_| on_now.call(()), "{now_word}" }
            button { class: "btn btn-default", r#type: "button", disabled: !p.can_clear, "aria-label": "{clear_name}",
                "data-testid": "{p.testid}-clear", onclick: move |_| on_clear.call(()), {t!("common-clear")} }
            if let Some(extra) = p.extra.clone() { {extra} }
        }
    }
}
