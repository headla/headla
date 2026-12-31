//! The head of the page of a collection: its name, its description and its icon, and what a person may start there.

use crate::app::state::CollectionInfo;
use crate::components::lucide::CollectionTile;
use crate::components::{Action, PageHead};
use dioxus::prelude::*;

#[component]
pub fn CollectionHead(info: CollectionInfo, action: Option<Action>) -> Element {
    rsx! {
        PageHead {
            title: info.title(),
            subtitle: info.description.clone(),
            lead: rsx! { CollectionTile { icon: info.icon.clone(), color: info.color.clone() } },
            action,
        }
    }
}
