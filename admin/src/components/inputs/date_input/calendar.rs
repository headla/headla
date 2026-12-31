//! The calendar of the date inputs (WAI-ARIA Authoring Practices "Date Picker Dialog"): buttons for
//! the previous and next year and month, a heading that says which month is shown, and a grid of
//! days. Only the focused day is in the Tab sequence; the arrow keys move by day and week, Home and
//! End to the ends of the week, Page Up and Page Down by month (Shift: by year); Enter and Space
//! choose the day. Days outside the limits are dimmed and cannot be chosen.

use super::grid::{allowed, clamp_day, key_target, weeks};
use super::locale::{month_name, weekday_name, DateStyle};
use crate::i18n::t;
use crate::i18n::zone::today;
use crate::platform::focus::focus_selector;
use dioxus::prelude::*;
use headla_core::time::Date;

/// What to say about one day to a screen reader: "26 November 2026".
fn day_label(d: Date, locale: &str) -> String {
    format!("{} {} {}", d.d, month_name(locale, d.m), d.y)
}

#[component]
fn Head(id: String, focus: Signal<Date>, locale: String) -> Element {
    let mut focus = focus;
    let now = focus();
    let step = move |months: i32| {
        move |_| {
            let next = focus.peek().add_months(months);
            focus.set(next);
        }
    };
    rsx! {
        div { class: "cal-head",
            button { class: "cal-nav", r#type: "button", "aria-label": t!("components-date-input-previous-year"), onclick: step(-12), "«" }
            button { class: "cal-nav", r#type: "button", "aria-label": t!("components-date-input-previous-month"), onclick: step(-1), "‹" }
            div { id: "{id}-title", class: "cal-title", "aria-live": "polite", "{month_name(&locale, now.m)} {now.y}" }
            button { class: "cal-nav", r#type: "button", "aria-label": t!("components-date-input-next-month"), onclick: step(1), "›" }
            button { class: "cal-nav", r#type: "button", "aria-label": t!("components-date-input-next-year"), onclick: step(12), "»" }
        }
    }
}

/// The names of the weekdays, the first one the first day of the week.
#[component]
fn Weekdays(week_start: u32, locale: String) -> Element {
    rsx! {
        thead {
            tr {
                for k in 0..7u32 {
                    th { key: "{k}", scope: "col", abbr: "{weekday_name(&locale, (week_start + k) % 7, \"long\")}",
                        "{weekday_name(&locale, (week_start + k) % 7, \"short\")}"
                    }
                }
            }
        }
    }
}

/// One day of the grid.
#[derive(Props, Clone, PartialEq)]
struct DayProps {
    day: Date,
    view: Date,
    now: Date,
    range: (Option<Date>, Option<Date>),
    off: bool,
    locale: String,
    on_pick: EventHandler<Date>,
}

/// The classes of a day cell.
fn day_class(p: &DayProps) -> String {
    let (d, (from, to)) = (p.day, p.range);
    let inside = matches!((from, to), (Some(a), Some(b)) if d > a && d < b);
    format!(
        "cal-day{}{}{}{}{}",
        if d.m != p.view.m { " outside" } else { "" },
        if d == p.now { " today" } else { "" },
        if from == Some(d) || to == Some(d) {
            " chosen"
        } else {
            ""
        },
        if inside { " in-range" } else { "" },
        if p.off { " off" } else { "" }
    )
}

#[component]
fn DayCell(cell: DayProps) -> Element {
    let (d, off, on_pick) = (cell.day, cell.off, cell.on_pick);
    let chosen = cell.range.0 == Some(d) || cell.range.1 == Some(d);
    let focused = d == cell.view;
    rsx! {
        td { role: "gridcell", "aria-selected": if chosen { "true" } else { "false" },
            button {
                class: day_class(&cell), r#type: "button", tabindex: if focused { "0" } else { "-1" },
                "aria-label": "{day_label(d, &cell.locale)}", "aria-disabled": if off { "true" } else { "false" },
                "aria-current": if d == cell.now { Some("date") } else { None },
                "data-date": "{d.iso()}", "data-day-focus": if focused { Some("true") } else { None },
                onclick: move |_| {
                    if !off {
                        on_pick.call(d);
                    }
                },
                "{d.d}"
            }
        }
    }
}

/// What a Calendar is given.
#[derive(Props, Clone, PartialEq)]
pub struct CalendarProps {
    pub id: String,
    pub focus: Signal<Date>,
    pub style: DateStyle,
    pub locale: String,
    /// The chosen day, or the first day of a range.
    #[props(default)]
    pub selected: Option<Date>,
    /// The last day of a range.
    #[props(default)]
    pub range_end: Option<Date>,
    #[props(default)]
    pub min: Option<Date>,
    #[props(default)]
    pub max: Option<Date>,
    pub on_pick: EventHandler<Date>,
}

/// The key handler of the grid: it moves the focused day and asks for the browser focus to follow.
fn grid_keys(p: &CalendarProps, moved: Signal<u32>) -> EventHandler<KeyboardEvent> {
    let (mut focus, mut moved, style, min, max) = (p.focus, moved, p.style, p.min, p.max);
    EventHandler::new(move |e: KeyboardEvent| {
        let current = *focus.peek();
        if let Some(to) = key_target(
            current,
            &crate::i18n::arrow_for_reader(&e.key().to_string()),
            e.modifiers().shift(),
            style.week_start,
        ) {
            e.prevent_default();
            focus.set(clamp_day(to, min, max));
            moved.set(moved() + 1);
        }
    })
}

#[component]
pub fn Calendar(props: CalendarProps) -> Element {
    let (view, now) = ((props.focus)(), today());
    // After a key moves the focused day, the browser's focus follows it (not after a click on the
    // month buttons, which keep it).
    let moved = use_signal(|| 0u32);
    let focus = props.focus;
    use_effect(move || {
        if moved() > 0 {
            focus_selector(&format!("[data-date='{}']", focus.peek().iso()));
        }
    });
    let range = (props.selected, props.range_end);
    rsx! {
        Head { id: props.id.clone(), focus: props.focus, locale: props.locale.clone() }
        table { class: "cal-grid", role: "grid", "aria-labelledby": "{props.id}-title", onkeydown: grid_keys(&props, moved),
            Weekdays { week_start: props.style.week_start, locale: props.locale.clone() }
            tbody {
                for (w, row) in weeks(view, props.style.week_start).into_iter().enumerate() {
                    tr { key: "{w}",
                        for d in row {
                            DayCell { key: "{d.iso()}", cell: DayProps { day: d, view, now, range, off: !allowed(d, props.min, props.max),
                                locale: props.locale.clone(), on_pick: props.on_pick } }
                        }
                    }
                }
            }
        }
    }
}
