//! Your appearance (issue #124): follow the system, or choose light, dark or your own theme. The choice is shown at once and saved with
//! the account, so it follows the person to every browser. "My theme" opens the editor of a custom theme.

mod colours;
mod editor;
mod reading;
mod rows;
mod sample;

use crate::app::state::AppState;
use crate::components::{Opt, RadioGroup};
use crate::i18n::t;
use dioxus::prelude::*;
use editor::ThemeEditor;
use headla_core::users::theme::{Base, Choice, CustomTheme};

/// The choices as radio options.
fn options() -> Vec<Opt> {
    vec![
        Opt::new("system", t!("common-use-system-setting")),
        Opt::new("light", t!("common-light")),
        Opt::new("dark", t!("common-dark")),
        Opt::new("custom", t!("common-my-theme")),
    ]
}

/// The theme the editor starts from: the one the person has, else the one the page is drawn in now (so opening the editor does
/// not change the page).
fn start(saved: Option<CustomTheme>) -> CustomTheme {
    let base = if crate::platform::theme::is_dark() {
        Base::Dark
    } else {
        Base::Light
    };
    saved.unwrap_or_else(|| CustomTheme::from_base(base))
}

#[component]
pub fn AppearanceCard() -> Element {
    let st = use_context::<AppState>();
    let mut editing = use_signal(|| false);
    let prefs = st.preferences();
    let chosen = prefs.choice;
    rsx! {
        div { class: "stack", "data-testid": "appearance-section",
            div { class: "card",
                h3 { class: "card-title", {t!("common-appearance")} }
                // The help text of every card of the page has one size (issue #341).
                p { class: "dimmed", style: "margin-top:0",
                    {t!("users-account-theme-follows-you-to-every")}
                }
                RadioGroup { label: t!("common-theme"), value: chosen.id().to_string(), options: options(), testid: "theme-choice",
                    onchange: move |w: String| {
                        let Some(choice) = Choice::from_id(&w) else { return };
                        if choice == Choice::Custom && st.preferences().custom.is_none() {
                            editing.set(true);
                            return;
                        }
                        st.choose_theme(choice);
                    } }
                div { class: "row", style: "margin-top:0.75rem",
                    button { class: "btn btn-default", r#type: "button", "data-testid": "theme-customise-button",
                        onclick: move |_| editing.set(true),
                        if prefs.custom.is_some() { {t!("users-account-edit-my-theme")} } else { {t!("users-account-make-my-own-theme")} }
                    }
                }
                reading::ReadingChoices {}
            }
            if editing() {
                ThemeEditor { initial: start(prefs.custom.clone()), on_close: move |_| editing.set(false) }
            }
        }
    }
}
