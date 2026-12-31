//! A moment in a list cell (review 2 of issue #109): the day and the clock with its zone, each kept whole. On a wide window the
//! moment is one line; in a narrow phone card it may break once, between the day and the clock, so it stays beside its label in
//! the card's value column instead of dropping under the label.

use dioxus::prelude::*;

/// The moment `first` ("Dec 20, 2026 at") and `second` ("12:40 UTC"); a value that is no moment ("Never") is `first` alone.
#[component]
pub fn MomentText(first: String, #[props(default)] second: String) -> Element {
    rsx! {
        span { class: "num moment",
            span { class: "moment-half", "{first}" }
            if !second.is_empty() {
                " "
                // No direction of its own: in a right-to-left line the zone stands left of the clock, at the end of the line (issue #1361).
                span { class: "moment-half", "{second}" }
            }
        }
    }
}
