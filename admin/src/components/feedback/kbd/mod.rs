//! Kbd: a key name drawn as a key (`<kbd>`), for hints such as "Press Esc to close": bold fixed-width letters on a light ground with
//! a deeper lower edge (the common key look, issue #407).

use dioxus::prelude::*;

#[component]
pub fn Kbd(#[props(default)] testid: String, children: Element) -> Element {
    rsx! { kbd { class: "kbd", "data-testid": "{testid}", {children} } }
}
