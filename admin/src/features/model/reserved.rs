//! What the admin says about a collection of the project whose key became a name of Headla (issue #1470): the API refuses its items under that
//! key, so the collection has to be renamed. Its content page says it with a way to the data model, and its page of the data model says it
//! above the card that renames it.

use super::pages::model::SCHEMA;
use super::Route as ModelRoute;
use crate::app::state::{AppState, Rights};
use crate::components::{Link, WarningAlert};
use crate::i18n::{isolate, t};
use crate::router::Route;
use dioxus::prelude::*;

/// The warning for the collection with the key `collection`; `here`: the card that renames it is on this page.
#[component]
pub fn ReservedKey(collection: String, #[props(default)] here: bool) -> Element {
    let st = use_context::<AppState>();
    let change = Rights::of(&st, SCHEMA).change;
    let text = if here && change {
        t!("model-reserved-text-here", key = isolate(&collection))
    } else {
        t!("model-reserved-text", key = isolate(&collection))
    };
    rsx! {
        div { style: "margin-bottom:1rem",
            WarningAlert { title: t!("model-reserved-title"), testid: "reserved-key",
                "{text}"
                if change && !here {
                    div { style: "margin-top:0.75rem",
                        Link { to: Route::Model(ModelRoute::Collection(collection)), class: "btn btn-default", testid: "reserved-key-open",
                            {t!("model-reserved-open")} }
                    }
                }
            }
        }
    }
}
