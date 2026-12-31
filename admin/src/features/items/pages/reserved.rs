//! The content page of a collection that has to be renamed (issue #1470): its items cannot be read under the key it has, so the page says that in
//! place of the list and of the item form.

use super::collection_head::CollectionHead;
use crate::app::state::AppState;
use crate::components::NotFound;
use crate::features::model::ReservedKey;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

#[component]
pub fn ReservedPage(collection: String) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read();
    let Some(info) = schema.as_ref().and_then(|s| s.collection(&collection)) else {
        return rsx! { NotFound { title: t!("not-found-collection-title"), text: t!("common-there-is-no-collection-called", collection = isolate(&collection)) } };
    };
    rsx! {
        CollectionHead { info: info.clone() }
        ReservedKey { collection }
    }
}
