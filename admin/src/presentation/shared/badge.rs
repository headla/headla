//! A badge for a value with a colour of the palette: the words, an icon and the colour, so the
//! colour is never the only sign (WCAG 2.2 SC 1.4.1 Use of Color). The colours are names whose
//! text and background pairs are checked for contrast in both themes (SC 1.4.3).

use super::values::{badge_class, badge_icon};
use crate::components::lucide::Lucide;
use dioxus::prelude::*;

#[component]
pub fn ValueBadge(
    text: String,
    #[props(default = "grey".to_string())] colour: String,
    /// The raw value, for the page's own use (`data-code`).
    #[props(default)]
    code: String,
    #[props(default)] testid: String,
) -> Element {
    rsx! {
        span { class: badge_class(&colour), "data-code": "{code}", "data-colour": "{colour}", "data-testid": "{testid}",
            Lucide { name: badge_icon(&colour).to_string(), size: 12 }
            "{text}"
        }
    }
}
