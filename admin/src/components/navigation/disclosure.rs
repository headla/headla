//! A disclosure (issue #281): a button that opens and closes what is under it, for what only some people want to read ("Advanced"). It is a button
//! with `aria-expanded` and `aria-controls`, reached with Tab and worked with Enter or Space; what is under it is `hidden` while it is closed.

use crate::components::icons;
use crate::util::unique_id;
use dioxus::prelude::*;

#[component]
pub fn Disclosure(
    label: String,
    #[props(default)] testid: String,
    #[props(default)] open: bool,
    /// Stay open while true, however the person closed it: what is inside needs to be seen (a field with an error).
    #[props(default)]
    keep_open: bool,
    children: Element,
) -> Element {
    let mut shown = use_signal(|| open);
    let id = use_hook(|| unique_id("disclosure"));
    let body = format!("{id}-body");
    // Once what is inside needs to be seen it stays open, also after the need has gone (a person typing the error away must not lose the
    // field under their hands).
    use_effect(use_reactive!(|keep_open| {
        if keep_open {
            shown.set(true);
        }
    }));
    let shown_now = is_open(shown(), keep_open);
    rsx! {
        div { class: "disclosure",
            button {
                class: "btn btn-subtle btn-sm disclosure-button", r#type: "button", "data-testid": "{testid}",
                "aria-expanded": if shown_now { "true" } else { "false" }, "aria-controls": "{body}",
                // While the fold is kept open a click changes nothing, so it cannot close behind the person once the error is typed away.
                "aria-disabled": if keep_open { "true" } else { "false" },
                onclick: move |_| shown.set(after_click(shown(), keep_open)),
                span { class: if shown_now { "disclosure-mark open" } else { "disclosure-mark" }, {icons::icon("chevron-down", 14)} }
                "{label}"
            }
            div { id: "{body}", class: "disclosure-body", hidden: !shown_now, {children} }
        }
    }
}

/// Is the fold open? A kept fold is, whatever the person did before.
fn is_open(shown: bool, keep_open: bool) -> bool {
    shown || keep_open
}

/// The state after a click: a kept fold does not change, any other turns over.
fn after_click(shown: bool, keep_open: bool) -> bool {
    if keep_open {
        true
    } else {
        !shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `groups::tests`; it cannot be extended, because it tests the groups of the side menu, not a fold.
    #[test]
    fn a_kept_fold_stays_open_and_a_click_does_not_close_it() {
        assert!(is_open(false, true), "kept open although closed before");
        assert!(
            after_click(false, true) && after_click(true, true),
            "a click changes nothing while kept"
        );
        assert!(
            is_open(after_click(true, true), false),
            "stays open after the need has gone"
        );
    }

    #[test]
    fn a_fold_that_is_not_kept_turns_over_on_a_click() {
        assert!(!is_open(false, false));
        assert!(after_click(false, false));
        assert!(!after_click(true, false));
    }
}
