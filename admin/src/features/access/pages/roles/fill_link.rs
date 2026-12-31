//! What stands under the control of a link row of the "Fill in" block (issue #1552): a hint while no item is chosen, the words and the
//! button to try again when the items could not be read, the button that asks for more items when the list is full, and a box for the
//! item's key when the list is as long as it goes (or could not be read), so an item that is not listed can still be chosen, as its key
//! could be typed before.

use super::fill_options::{self, Choices};
use crate::components::TextField;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The key to send when the person leaves the key box: only a key typed since the last time (`dirty`), never an empty one, so a key that
/// was sent once, or an item picked from the list since, is not sent again over the later choice.
pub fn key_to_send(typed: &str, dirty: bool) -> Option<String> {
    let key = typed.trim();
    (dirty && !key.is_empty()).then(|| key.to_string())
}

/// Which times of the limit a press of "Load more items" reads next, from the `reached` times read now.
pub fn next_reach(reached: u64) -> u64 {
    reached.saturating_mul(5).min(fill_options::MOST_REACH)
}

/// The notes under the link row of `field` (titled `title`). `limit` is the field's own limit of items; `reach` the times of it that is
/// asked for; `retry` counts the presses of "Try again"; `empty` is whether no item is chosen yet; `onkey` gets a key the person typed.
#[component]
pub fn LinkNote(
    field: String,
    title: String,
    choices: Option<Choices>,
    limit: u64,
    reach: Signal<u64>,
    retry: Signal<u32>,
    empty: bool,
    onkey: EventHandler<String>,
) -> Element {
    let (mut typed, mut dirty) = (use_signal(String::new), use_signal(|| false));
    let Some(c) = choices else {
        return rsx! {};
    };
    let full = c.fetched as u64 >= limit.saturating_mul(c.reached);
    let more = !c.failed && fill_options::may_have_more(c.fetched, limit, c.reached);
    let by_key = c.failed || (full && !more);
    rsx! {
        if empty && !c.failed {
            p { class: "rule-hint dimmed", "data-testid": "panel-fill-choose-{field}", {t!("access-fill-in-choose", field = isolate(&title))} }
        }
        if c.failed {
            p { class: "rule-hint rule-misfit", role: "alert", "data-testid": "panel-fill-load-failed-{field}", {t!("access-fill-in-load-failed")} }
            button {
                class: "btn btn-default sm fill-more", r#type: "button", "data-testid": "panel-fill-retry-{field}",
                onclick: move |_| retry.set(retry() + 1),
                {t!("access-fill-in-retry")}
            }
        }
        if more {
            button {
                class: "btn btn-default sm fill-more", r#type: "button", "data-testid": "panel-fill-more-{field}",
                onclick: move |_| reach.set(next_reach(c.reached)),
                {t!("access-fill-in-more", field = isolate(&title))}
            }
        }
        if by_key {
            TextField {
                label: t!("access-fill-in-key"), value: typed(), testid: "panel-fill-key-{field}",
                oninput: move |text: String| { typed.set(text); dirty.set(true); },
                onblur: move |_| {
                    if let Some(key) = key_to_send(&typed(), dirty()) {
                        dirty.set(false);
                        typed.set(String::new());
                        onkey.call(key);
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No closest test: nothing tests the key box; this asks when its text is sent (a key typed once is not sent again).
    #[test]
    fn a_key_is_sent_once_and_only_when_it_was_typed() {
        assert_eq!(key_to_send(" 900 ", true), Some("900".to_string()));
        assert_eq!(
            key_to_send("900", false),
            None,
            "already sent, or an item was picked since"
        );
        assert_eq!(key_to_send("  ", true), None);
    }

    #[test]
    fn more_items_ask_five_times_as_many_up_to_the_most() {
        assert_eq!(next_reach(1), 5);
        assert_eq!(next_reach(5), fill_options::MOST_REACH);
        assert_eq!(
            next_reach(fill_options::MOST_REACH),
            fill_options::MOST_REACH
        );
    }
}
