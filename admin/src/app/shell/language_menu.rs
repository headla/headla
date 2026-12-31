//! The language button of the header (issue #21): a menu of the languages of the admin, each in its own language. The choice is shown at
//! once and saved with the account, so it follows the person to every browser.

use crate::app::state::AppState;
use crate::components::{icons, Popover, PopoverButton};
use crate::i18n::{languages, t};
use dioxus::prelude::*;

/// The header's language menu.
#[component]
pub fn LanguageMenu() -> Element {
    let st = use_context::<AppState>();
    let mut open = use_signal(|| false);
    let now = st.language.read().clone();
    let label = t!("shell-language-menu");
    rsx! {
        PopoverButton { id: "language-menu", open, menu: true, label: label.clone(),
            testid: "language-menu", class: "btn btn-default icon-btn lang-btn",
            {icons::icon("languages", 18)}
        }
        Popover { id: "language-menu", open, menu: true, label: label.clone(), testid: "language-menu-list",
            for language in languages::all() {
                button {
                    key: "{language.tag}",
                    class: "menu-item menu-item-row",
                    r#type: "button",
                    role: "menuitem",
                    tabindex: "-1",
                    lang: "{language.tag}",
                    "aria-current": if language.tag == now { "true" } else { "false" },
                    "data-testid": "language-{language.tag}",
                    onclick: {
                        let tag = language.tag.clone();
                        move |_| { open.set(false); st.choose_language(Some(tag.clone())); }
                    },
                    span { "{language.name}" }
                    if language.tag == now { span { class: "menu-item-check", {icons::icon("check", 16)} } }
                }
            }
        }
    }
}
