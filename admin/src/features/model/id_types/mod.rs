//! The ID types of the admin (issue #286): for each ID type of the server (one module in `core/src/model/id_types`) one module
//! in this folder with `pub static ENTRY` of a type that implements [`IdTypeView`]: its name and one line that says what the key
//! shows of an item. The list is generated from the folder (`build.rs`), so a new ID type is a new file here and no edit to the
//! New collection form or the data model page. `every_id_type_has_an_admin_view` (`crates/arch/tests/registries.rs`) fails for
//! an ID type of the server with no file here.

use crate::components::Opt;
use crate::i18n::t;
use headla_core::model::id_types::fits_single;
use headla_core::{Entry, Registry};
use std::sync::OnceLock;

/// What the admin shows of one ID type.
pub trait IdTypeView: Entry {
    /// Its name: the choice of the New collection form, the chip of the `id` field on the data model page.
    fn name(&self) -> String;

    /// One line under the choice: what the key shows of an item, and when to pick it.
    fn help(&self) -> String;
}

include!(concat!(env!("OUT_DIR"), "/id_types.rs"));

/// The ID type a new collection gets unless the person picks another: a random UUID.
pub const DEFAULT: &str = "uuid4";

/// The ID types of the admin, as a registry of their own.
pub fn builtin() -> Registry<dyn IdTypeView> {
    Registry::new(entries())
}

/// The ID types of the admin as one shared value.
pub fn shared() -> &'static Registry<dyn IdTypeView> {
    static SHARED: OnceLock<Registry<dyn IdTypeView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The choices of the New collection form, the default first, each with its line of help. For a collection of a `single` item, the ID
/// type a person types is off and its line says why: the server refuses the two together (issue #1015).
pub fn options(single: bool) -> Vec<Opt> {
    shared()
        .all()
        .iter()
        .map(|v| {
            let choice = Opt::new(v.id(), v.name());
            if single && !fits_single(v.id()) {
                choice
                    .described(t!("model-model-id-type-not-single"))
                    .disabled()
            } else {
                choice.described(v.help())
            }
        })
        .collect()
}

/// Why a collection with the ID type `id` can't hold a single item; empty when it can.
pub fn not_single(id: &str) -> String {
    if fits_single(id) {
        String::new()
    } else {
        t!("model-model-single-item-not-for", name = name(id))
    }
}

/// The name of the ID type `id`; an empty or unknown id is a number, the type of every collection made before ID types.
pub fn name(id: &str) -> String {
    shared()
        .get(id)
        .or_else(|| shared().get("number"))
        .map(|v| v.name())
        .unwrap_or_default()
}

/// The ID types a collection of type `current` can switch to, itself included, as (id, name): those with the same kind of key
/// (the two kinds of UUID). The server refuses a switch between numbers and UUIDs, because the keys that exist would change.
pub fn switch_options(current: &str) -> Vec<(String, String)> {
    let kind = headla_core::model::id_types::of(current).key_kind();
    shared()
        .all()
        .iter()
        .filter(|v| headla_core::model::id_types::of(v.id()).key_kind() == kind)
        .map(|v| (v.id().to_string(), v.name()))
        .collect()
}

/// The hint of the New collection form: the two ID types that can later be swapped for each other, by name (the two kinds of
/// code). Empty when the registry has no such pair.
pub fn swap_hint() -> String {
    let names: Vec<String> = shared()
        .all()
        .iter()
        .filter(|v| can_switch(v.id()))
        .map(|v| v.name())
        .collect();
    match names.as_slice() {
        [a, b] => t!("model-model-id-type-hint", a = a.clone(), b = b.clone()),
        _ => String::new(),
    }
}

/// Can a collection of type `current` switch to another ID type?
pub fn can_switch(current: &str) -> bool {
    switch_options(current).len() > 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_admin_has_a_view_for_each_id_type_of_the_server_and_no_other() {
        let mut admin: Vec<&str> = shared().ids().collect();
        let mut server: Vec<&str> = headla_core::model::id_types::shared().ids().collect();
        admin.sort_unstable();
        server.sort_unstable();
        assert_eq!(admin, server);
    }

    #[test]
    fn the_form_lists_the_default_first_and_an_old_collection_reads_as_a_number() {
        let ids: Vec<String> = options(false).into_iter().map(|o| o.value).collect();
        assert_eq!(ids, ["uuid4", "uuid7", "number", "text"]);
        assert_eq!(ids[0], DEFAULT);
        assert_eq!(name(""), name("number"));
    }

    // The closest test is the one above, on the order of the choices; this one is on which of them can be picked (issue #1015).
    #[test]
    fn a_single_item_and_the_id_a_person_types_are_never_offered_together() {
        let off = |single: bool| -> Vec<String> {
            let list = options(single).into_iter();
            list.filter(|o| o.disabled).map(|o| o.value).collect()
        };
        assert!(off(false).is_empty());
        assert_eq!(off(true), ["text"]);
        let help = |single: bool| options(single).pop().map(|o| o.description);
        assert_eq!(
            help(true).as_deref(),
            Some("A single item can't have an ID you type.")
        );
        assert_ne!(help(false), help(true));
        assert_eq!(
            not_single("text").replace(['\u{2068}', '\u{2069}'], ""),
            "Not for the ID type \"Text you type\"."
        );
        for id in ["uuid4", "uuid7", "number"] {
            assert!(not_single(id).is_empty(), "{id}");
        }
    }

    #[test]
    fn a_collection_can_switch_only_to_an_id_type_with_the_same_kind_of_key() {
        let ids = |current: &str| -> Vec<String> {
            switch_options(current)
                .into_iter()
                .map(|(v, _)| v)
                .collect()
        };
        assert_eq!(ids("uuid4"), ["uuid4", "uuid7"]);
        assert_eq!(ids("uuid7"), ["uuid4", "uuid7"]);
        assert_eq!(ids("number"), ["number"]);
        assert_eq!(
            ids(""),
            ["number"],
            "a collection made before ID types has numbers"
        );
        assert_eq!(
            ids("text"),
            ["text"],
            "text keys stay text keys (issue #509)"
        );
        assert!(can_switch("uuid7") && !can_switch("number") && !can_switch("text"));
        // The hint names the two that can be swapped, in the words of the choices (review of #509).
        assert_eq!(
            swap_hint().replace(['\u{2068}', '\u{2069}'], ""),
            "Random code and Time-ordered code can be swapped later."
        );
    }
}
