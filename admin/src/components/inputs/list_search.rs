//! The search box of a list that is read whole (roles, users, tokens, collections): it sits at the start of the table's toolbar, and
//! [`words_match`] says whether a row's texts hold the words typed (issue #341: no toolbar holds only "Columns").

use crate::components::icons;
use dioxus::prelude::*;

/// Does one of `texts` hold what was typed, in any case? Nothing typed matches every row.
pub fn words_match(typed: &str, texts: &[&str]) -> bool {
    let wanted = typed.trim().to_lowercase();
    wanted.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(&wanted))
}

/// A search box with its icon; `label` is both its placeholder and its accessible name. `on_input` hears every change after
/// `value` has it (a paged list goes back to its first page there, so the matches are not left on a later page).
#[component]
pub fn ListSearch(
    value: Signal<String>,
    label: String,
    testid: String,
    #[props(default)] on_input: Option<EventHandler<String>>,
) -> Element {
    let mut value = value;
    rsx! {
        div { class: "input-icon list-search",
            {icons::icon("search", 16)}
            input {
                class: "input", r#type: "search", placeholder: "{label}", "aria-label": "{label}", "data-testid": "{testid}",
                value: "{value}",
                oninput: move |e| {
                    let typed = e.value();
                    value.set(typed.clone());
                    if let Some(heard) = on_input {
                        heard.call(typed);
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_any_text_in_any_case_and_nothing_typed_matches_all() {
        assert!(words_match("", &["Admin"]));
        assert!(words_match("  ", &[]));
        assert!(words_match("adm", &["Admin User", "admin@example.com"]));
        assert!(words_match("EXAMPLE", &["Admin User", "admin@example.com"]));
        assert!(!words_match("editor", &["Admin User", "admin@example.com"]));
    }
}
