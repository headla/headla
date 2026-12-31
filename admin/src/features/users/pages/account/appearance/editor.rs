//! The editor of a custom theme: start from the light or the dark theme and change eight colours. The whole admin follows the theme
//! while it is edited, as long as it is readable (nothing is saved until Save), every colour pair is checked against the WCAG 2.2 minimum as the colours
//! change, a failing pair is marked on the colours it is made of with the ratio it has and the one it needs, and a theme that fails
//! cannot be saved. It can be reset to its base, exported as a small JSON file and imported again.

use super::colours::ColourRow;
use super::rows::rows;
use super::sample::ThemeSample;
use crate::app::state::AppState;
use crate::components::{ErrorAlert, Opt, SegmentedControl};
use crate::i18n::t;
use crate::platform::download;
use crate::theme;
use dioxus::prelude::*;
use headla_core::users::theme::{Base, Choice, CustomTheme};

fn base_word(base: Base) -> &'static str {
    match base {
        Base::Light => "light",
        Base::Dark => "dark",
    }
}

/// Read an imported file: a theme with the eight colours, or what is wrong with it.
pub fn imported(text: &str) -> Result<CustomTheme, String> {
    let v: serde_json::Value = serde_json::from_str(text)
        .map_err(|_| t!("users-account-file-is-not-theme-it").to_string())?;
    CustomTheme::parse(&v).map_err(|e| e.to_string())
}

/// Save the theme as the person's own and choose it.
fn save(
    st: AppState,
    draft: ReadSignal<CustomTheme>,
    mut error: Signal<String>,
    on_close: EventHandler<()>,
) {
    spawn(async move {
        let theme = draft.peek().clone();
        match st.save_theme(Choice::Custom, Some(Some(&theme))).await {
            Ok(()) => {
                st.notify(t!("users-account-theme-saved"), false);
                on_close.call(());
            }
            Err(e) => {
                error.set(e);
                // The refusal put the saved theme back on the page: draw the draft again.
                if theme.failures().is_empty() {
                    theme::preview(&theme);
                }
            }
        }
    });
}

/// Take a file the person chose as the theme being edited.
fn import(
    mut draft: Signal<CustomTheme>,
    mut version: Signal<u32>,
    mut error: Signal<String>,
    e: Event<FormData>,
) {
    spawn(async move {
        let Some(file) = e.files().into_iter().next() else {
            return;
        };
        let read = file
            .read_string()
            .await
            .map_err(|_| t!("users-account-file-could-not-be-read").to_string());
        match read.and_then(|text| imported(&text)) {
            Ok(theme) => {
                draft.set(theme);
                version += 1;
                error.set(String::new());
            }
            Err(message) => error.set(message),
        }
    });
}

#[component]
pub fn ThemeEditor(initial: CustomTheme, on_close: EventHandler<()>) -> Element {
    let st = use_context::<AppState>();
    let mut draft = use_signal(|| initial.clone());
    let mut version = use_signal(|| 0u32);
    let error = use_signal(String::new);
    // The page follows the draft; when the editor goes away the saved theme comes back.
    // A theme that fails contrast is not drawn on the page (the editor would become unreadable): the last one that passed stays, and
    // the marks under the colours say what is wrong.
    use_effect(move || {
        let now = draft();
        if now.failures().is_empty() {
            theme::preview(&now);
        }
    });
    use_drop(move || theme::apply(&st.preferences()));
    let current = draft();
    let failing = current.failures().len();
    let base = base_word(current.base);
    rsx! {
        div { class: "card theme-editor", "data-testid": "theme-editor",
            h3 { class: "card-title", {t!("users-account-make-your-own-theme")} }
            p { class: "dimmed small", style: "margin:0.25rem 0 0",
                {t!("users-account-start-from-light-or-dark")}
            }
            div { class: "field", style: "margin-top:0.75rem",
                SegmentedControl { label: t!("users-account-start-from"), value: base.to_string(), testid: "theme-base",
                    options: vec![Opt::new("light", t!("common-light")), Opt::new("dark", t!("common-dark"))],
                    onchange: move |w: String| {
                        let to = if w == "dark" { Base::Dark } else { Base::Light };
                        draft.set(CustomTheme::from_base(to));
                        version += 1;
                    } }
            }
            div { class: "colour-rows",
                for row in rows(&current) {
                    ColourRow { key: "{row.name}-{version}", row: row.clone(),
                        onchange: move |(name, value): (String, String)| { draft.write().colours.insert(name, value); } }
                }
            }
            ThemeSample {}
            if failing == 0 {
                div { class: "alert accent", role: "status", "data-testid": "theme-passes", {t!("users-account-every-colour-pair-is-readable")} }
            } else {
                div { class: "alert orange", role: "status", "data-testid": "theme-failing",
                    {t!("users-account-colour-pairs-are-too-close", failing = failing)}
                }
            }
            if !error().is_empty() { ErrorAlert { text: error() } }
            div { class: "row", style: "margin-top:0.75rem; flex-wrap:wrap",
                button { class: "btn btn-filled", r#type: "button", "data-testid": "theme-save", disabled: failing > 0,
                    onclick: move |_| save(st, draft.into(), error, on_close), {t!("users-account-save-my-theme")} }
                button { class: "btn btn-default", r#type: "button", "data-testid": "theme-reset",
                    onclick: move |_| { let back = draft.peek().reset(); draft.set(back); version += 1; }, {t!("users-account-reset-to", base = base)} }
                button { class: "btn btn-default", r#type: "button", "data-testid": "theme-export",
                    onclick: move |_| download::download_json("headla-theme.json", &draft.peek().export().to_string()), {t!("users-account-export")} }
                label { class: "btn btn-default", "data-testid": "theme-import-label",
                    {t!("users-account-import")}
                    input { r#type: "file", accept: ".json,application/json", class: "sr-only", "data-testid": "theme-import",
                        onchange: move |e| import(draft, version, error, e) }
                }
                button { class: "btn btn-subtle", r#type: "button", "data-testid": "theme-cancel", onclick: move |_| on_close.call(()), {t!("common-cancel")} }
            }
        }
    }
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
