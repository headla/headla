//! Settings > Sign-in page: the picture beside the sign-in form and its side, with a live preview.

use super::draft::Draft;
use super::section::{closed, Setting};
use crate::app::state::AppState;
use crate::components::{SelectField, TextField};
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
fn Preview(picture: Option<String>, left: bool) -> Element {
    rsx! {
        div { class: if left { "appearance-preview picture-left" } else { "appearance-preview" },
            div { class: "preview-form",
                div { class: "preview-line wide" }
                div { class: "preview-line" }
                div { class: "preview-line" }
                div { class: "preview-button" }
            }
            match picture {
                Some(picture) => rsx! { img { class: "preview-picture", src: "{picture}", alt: t!("settings-settings-sign-in-picture-preview") } },
                None => rsx! { div { class: "preview-art", role: "img", "aria-label": t!("settings-settings-sign-in-picture-preview-headla") } },
            }
        }
    }
}

/// The picture address and the side, with the live preview beside them.
#[component]
pub fn SigninFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let st = use_context::<AppState>();
    let d = draft.read().clone();
    let sides = vec![
        ("right".to_string(), t!("settings-settings-right-of-form")),
        ("left".to_string(), t!("settings-settings-left-of-form")),
    ];
    let preview = Some(d.picture.trim().to_string()).filter(|p| !p.is_empty());
    rsx! {
        div { class: "appearance-row",
            div { class: "stack stack-grow",
                Setting { key_name: "signin_image_url",
                    TextField {
                        label: t!("settings-settings-sign-in-picture-url"),
                        value: d.picture,
                        placeholder: "https://example.com/art.jpg",
                        description: t!("settings-settings-http-s-address-or-path"),
                        testid: "signin-image-url",
                        oninput: move |v| draft.write().picture = v,
                    }
                }
                Setting { key_name: "signin_image_side",
                    SelectField {
                        label: t!("settings-settings-picture-side"), value: d.side.clone(), options: sides, testid: "signin-image-side",
                        description: t!("settings-help-side"), onchange: move |v| draft.write().side = v,
                    }
                }
                div { class: "row end",
                    button { class: "btn btn-default", r#type: "button", "data-testid": "signin-image-default", disabled: closed(&st, "signin_image_url"), onclick: move |_| draft.write().picture = String::new(), {t!("settings-settings-use-default-artwork")} }
                }
            }
            Preview { picture: preview, left: d.side == "left" }
        }
    }
}
