//! Making a many-to-one field a one-to-one (issue #125), from the dialog of an existing field: what it means, what to call the
//! field that shows the item on the other side, and the button. The server checks the data first: if items share a target it
//! lists them in the answer, which the dialog shows, and changes nothing.

use super::field_editor::FieldDraft;
use crate::app::state::AppState;
use crate::components::{ErrorAlert, TextField};
use crate::features::model::api as model_api;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::model_change::Conversion;

/// What the conversion means for the items of `collection`.
fn meaning(collection: &str) -> String {
    t!(
        "model-model-make-this-link-one-to",
        collection = isolate(collection)
    )
}

/// The conversion in the dialog of the many-to-one field being edited.
#[component]
pub fn ConvertToOneToOne(draft: Signal<Option<FieldDraft>>, collection: String) -> Element {
    let st = use_context::<AppState>();
    // The answer is shown here, next to the button, not at the top of a long dialog.
    let mut error = use_signal(String::new);
    let Some(d) = draft() else { return rsx! {} };
    let mut draft = draft;
    let field = d.name.clone();
    let alias = d.alias.clone();
    rsx! {
        div { class: "stack", "data-testid": "convert-o2o-section",
            h3 { {t!("model-model-one-to-one")} }
            p { class: "dimmed small", style: "margin:0",
                {meaning(&collection)}
            }
            TextField {
                label: t!("common-show-on-other-collection-as"),
                value: alias,
                placeholder: "profile",
                description: t!("common-optional-field-of-other-collection"),
                testid: "convert-alias",
                oninput: move |alias: String| {
                    if let Some(x) = draft.write().as_mut() {
                        x.alias = alias;
                    }
                },
            }
            div { class: "row",
                button {
                    class: "btn btn-default", r#type: "button", "data-testid": "convert-o2o",
                    onclick: {
                        let (collection, field) = (collection.clone(), field.clone());
                        move |_| {
                            let alias = draft().map(|x| x.alias).unwrap_or_default();
                            let body = Conversion {
                                collection: collection.clone(),
                                field: field.clone(),
                                alias: Some(alias.trim().to_string()).filter(|a| !a.is_empty()),
                            };
                            spawn(async move {
                                match model_api::convert_to_one_to_one(st, &body).await {
                                    Ok(_) => {
                                        draft.set(None);
                                        st.notify(t!("model-model-now-one-to-one"), false);
                                        st.reload_schema().await;
                                    }
                                    Err(e) => error.set(e),
                                }
                            });
                        }
                    },
                    {t!("model-model-make-one-to-one")}
                }
            }
            if !error().is_empty() { ErrorAlert { text: error() } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No closest test: the card has no unit test of its own; the self-test step of one-to-one fields covers it in English only.
    #[test]
    fn the_collection_is_set_apart_in_the_sentence_that_explains_the_conversion() {
        crate::i18n::set_language("ar");
        let said = meaning("profiles");
        crate::i18n::set_language("en");
        assert!(said.contains("\u{2068}profiles\u{2069}"), "{said}");
        assert!(
            !said
                .replace("\u{2068}profiles\u{2069}", "")
                .contains("profiles"),
            "{said}"
        );
    }
}
