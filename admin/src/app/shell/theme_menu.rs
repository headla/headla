//! The theme button of the header: a menu to follow the system, or choose light, dark or the person's own theme. The choice is shown
//! at once and saved with the account, so it follows the person to every browser.

use crate::app::state::AppState;
use crate::components::{icons, Popover, PopoverButton};
use crate::features::users;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::users::theme::Choice;

/// The words of a choice in the menu and the icon of the button.
fn words(choice: Choice) -> (String, &'static str) {
    match choice {
        Choice::System => (t!("common-use-system-setting"), "monitor"),
        Choice::Light => (t!("common-light"), "sun"),
        Choice::Dark => (t!("common-dark"), "moon"),
        Choice::Custom => (t!("common-my-theme"), "palette"),
    }
}

/// The header's theme menu.
#[component]
pub fn ThemeMenu() -> Element {
    let st = use_context::<AppState>();
    let mut open = use_signal(|| false);
    let prefs = st.preferences();
    let now = prefs.choice;
    let (name, icon) = words(now);
    let label = t!("shell-theme-menu-theme", name = name);
    let choices: Vec<Choice> = Choice::ALL
        .into_iter()
        .filter(|c| *c != Choice::Custom || prefs.custom.is_some())
        .collect();
    rsx! {
        PopoverButton { id: "theme-menu", open, menu: true, label: label.clone(),
            testid: "theme-menu", class: "btn btn-default icon-btn",
            {icons::icon(icon, 18)}
        }
        Popover { id: "theme-menu", open, menu: true, label: t!("common-theme"), testid: "theme-menu-list",
            for choice in choices {
                button {
                    key: "{choice.id()}",
                    class: "menu-item menu-item-row",
                    r#type: "button",
                    role: "menuitem",
                    tabindex: "-1",
                    "aria-current": if choice == now { "true" } else { "false" },
                    "data-testid": "theme-{choice.id()}",
                    onclick: move |_| { open.set(false); st.choose_theme(choice); },
                    span { class: "menu-item-icon", {icons::icon(words(choice).1, 16)} }
                    span { "{words(choice).0}" }
                    if choice == now { span { class: "menu-item-check", {icons::icon("check", 16)} } }
                }
            }
            button {
                class: "menu-item menu-item-row", r#type: "button", role: "menuitem", tabindex: "-1", "data-testid": "theme-customise",
                onclick: move |_| { open.set(false); st.navigate(Route::Users(users::Route::Account)); },
                span { class: "menu-item-icon", {icons::icon("palette", 16)} }
                span { {t!("shell-theme-menu-make-my-own-theme")} }
            }
        }
    }
}
