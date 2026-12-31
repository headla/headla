//! The size of the text and the font (issue #269): two choices of the appearance card, shown at once and saved with the account.

use crate::app::state::AppState;
use crate::components::{Opt, RadioGroup};
use crate::i18n::{key_prefix, t, text};
use dioxus::prelude::*;
use headla_core::users::reading::{FONTS, TEXT_SIZES};

/// One radio option per word of `ids`, in their order, labelled by the message `{prefix}{id}` (a word added to the core needs only its
/// messages: `crates/arch/tests/reading_styles.rs` checks that every word has them).
fn options<'a>(prefix: &str, ids: impl Iterator<Item = &'a str>) -> Vec<Opt> {
    ids.map(|id| Opt::new(id, text(&format!("{prefix}{id}"), &[])))
        .collect()
}

/// The sizes as radio options, in the order of `TEXT_SIZES`.
fn sizes() -> Vec<Opt> {
    options(
        key_prefix!("users-account-text-size-"),
        TEXT_SIZES.iter().map(|(id, _)| *id),
    )
}

/// The fonts as radio options, in the order of `FONTS`.
fn fonts() -> Vec<Opt> {
    options(key_prefix!("users-account-font-"), FONTS.iter().copied())
}

#[component]
pub fn ReadingChoices() -> Element {
    let st = use_context::<AppState>();
    let chosen = st.reading();
    rsx! {
        div { class: "stack reading-section", "data-testid": "reading-section",
            h3 { class: "reading-title", {t!("users-account-reading")} }
            p { class: "dimmed", style: "margin:0", {t!("users-account-reading-help")} }
            div { class: "reading-group",
                div { class: "reading-heading", "aria-hidden": "true", {t!("users-account-text-size")} }
                RadioGroup { label: t!("users-account-text-size"), value: chosen.text_size, options: sizes(), testid: "text-size-choice",
                    onchange: move |w: String| st.choose_reading(Some(&w), None) }
            }
            div { class: "reading-group",
                div { class: "reading-heading", "aria-hidden": "true", {t!("users-account-font")} }
                RadioGroup { label: t!("users-account-font"), value: chosen.font, options: fonts(), testid: "font-choice",
                    onchange: move |w: String| st.choose_reading(None, Some(&w)) }
            }
        }
    }
}
