//! Deleting the selected items of the list: the question names them as the collection does ("Delete 3 articles?") and so does the
//! message once they are gone (issue #316).

use crate::app::state::{AppState, CollectionInfo};
use crate::features::items::api as items_api;
use crate::i18n::t;
use dioxus::prelude::*;

/// The title of the question before the selected items are deleted: it says how many, in the words of the collection.
pub fn delete_title(info: &CollectionInfo, n: usize) -> String {
    t!(
        "items-content-delete-count",
        count = n,
        noun = info.one(),
        nouns = info.many()
    )
}

/// Delete the selected items, then say how many went.
pub fn delete_selected(
    st: AppState,
    info: CollectionInfo,
    ids: Vec<String>,
    clear: impl FnOnce() + 'static,
) {
    spawn(async move {
        let (mut done, mut failed) = (0, None);
        for id in ids.iter().filter_map(|i| headla_core::Key::read(i)) {
            match items_api::remove(st, &info.name, id).await {
                Ok(_) => done += 1,
                Err(e) => failed = Some(e),
            }
        }
        clear();
        if done > 0 {
            st.notify(
                t!(
                    "items-content-deleted",
                    count = done,
                    noun = info.one(),
                    nouns = info.many()
                ),
                false,
            );
            st.bump();
        }
        if let Some(e) = failed {
            st.notify(e, true);
        }
    });
}
