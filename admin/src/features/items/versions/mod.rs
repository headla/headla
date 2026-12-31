//! The versions of an item (issue #26) in the admin: its history with the comparison of a version and the item now and "Restore this version"
//! (`history`, `compare`), and the changes set for a time (`schedule`, `schedule_form`). The draft of an item is shown by the item page (`pages/item/draft`).

pub mod api;
mod compare;
mod history;
mod schedule;
mod schedule_form;
mod seen;
mod unread_fields;

pub use history::{labels_of, Versions};
pub use schedule::Schedules;
pub use schedule_form::{held_back, say_changed};
pub use seen::{Change, Seen};
pub use unread_fields::UnreadFields;

use super::known_rights::{may_change, when_known, Read};
use crate::app::state::{AppState, Rights};
use dioxus::prelude::*;

/// A list of the panel about an item of `collection`, read by `read` (given the collection) and again with each version of the data. The
/// server shows it only to a person who may change the item, so it is asked for only once the `rights` on the item are those of the
/// present version (issue #1554). A change of the abilities alone does not ask again: after a save they are read before the version
/// moves, and the rights on the item are still the old ones then.
fn use_list<L, F>(
    collection: &str,
    rights: Signal<Read<u64>>,
    read: impl Fn(String) -> F + Copy + 'static,
) -> Resource<Result<L, String>>
where
    L: Default + 'static,
    F: std::future::Future<Output = Result<L, String>> + 'static,
{
    let st = use_context::<AppState>();
    let collection = collection.to_string();
    use_resource(move || {
        let collection = collection.clone();
        async move {
            let on_collection = Rights::read(st.abilities.peek().as_ref(), &collection);
            let now = may_change(on_collection, rights(), (st.version)());
            if !when_known(now).await {
                return Ok(L::default());
            }
            read(collection).await
        }
    })
}
