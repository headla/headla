//! The loading indicator: the Headla mark, its beams pulsing (opacity) and its ring turning slowly. It is used for the
//! first load and for long waits. The motion is in `styles/components/loader.css` and is off under
//! `prefers-reduced-motion`. The drawing is the one of the logo files (`components/icons/logo.rs`).

use crate::components::icons;
use crate::i18n::t;
use dioxus::prelude::*;

/// The loading indicator: the mark (`icons::loader_mark`) in a status region.
#[component]
pub fn Loader(
    /// A sample on the components page: it stays on screen, so a wait for "nothing is loading" ignores it.
    #[props(default)]
    demo: bool,
) -> Element {
    rsx! {
        div {
            class: "loader",
            role: "status",
            "aria-label": t!("common-loading"),
            "data-testid": if demo { "loader-demo" } else { "loader" },
            "data-demo": if demo { "true" } else { "false" },
            "data-ambient": if demo { "true" } else { "false" },
            {icons::loader_mark()}
        }
    }
}

#[cfg(test)]
#[path = "loader_tests.rs"]
mod tests;
