//! ID types of collections (issue #286): how the key of an item is made. One module per type in this folder (`number`,
//! `uuid4`, `uuid7`, `text`), each with `pub static ENTRY` of a type that implements [`IdTypeSpec`]. The list is generated from the
//! folder (`headla-registry-build`), so a new ID type is a new file. A collection stores the id of its type.

use crate::registry::{Entry, Registry};
use std::sync::OnceLock;

/// The kind of key a type holds: an entry of the key kinds (`model/key_kinds`, issue #976).
pub use super::key_kinds::KeyKind;

/// What an ID type is: the kind of key it holds and how a new key is made.
pub trait IdTypeSpec: Entry {
    /// The kind of key the type holds.
    fn key_kind(&self) -> KeyKind;

    /// One line for the docs table of ID types: what the key is.
    fn key_description(&self) -> &'static str;

    /// One line for the docs table of ID types: what the key shows of an item.
    fn shows(&self) -> &'static str;

    /// Is the key ordered by its creation time (UUID version 7)?
    fn time_ordered(&self) -> bool {
        false
    }

    /// Do the keys of a collection sort in the order its items were made (a counter, or a time-ordered UUID)? A list read in
    /// key order is then in the order of making; a random key has no such order.
    fn creation_order(&self) -> bool {
        self.time_ordered() || self.key_kind().spec().counter()
    }

    /// Does the person give the key of each new item (a text key)? A new item without one is then refused.
    fn given_by_person(&self) -> bool {
        false
    }

    /// The name of the help text of the `id` field (`field-help-<name>` in the catalogue, `i18n::builtin::system_help`).
    fn key_help(&self) -> &'static str {
        "primary-key"
    }

    /// A new key for a new item; None when the database makes it (numbers) or the person gives it (text).
    #[cfg(feature = "server")]
    fn new_key(&self) -> Option<crate::items::Key> {
        None
    }
}

include!(concat!(env!("OUT_DIR"), "/id_types.rs"));

/// The built-in ID types, as a registry of their own.
pub fn builtin() -> Registry<dyn IdTypeSpec> {
    Registry::new(entries())
}

/// The built-in ID types as one shared value.
pub fn shared() -> &'static Registry<dyn IdTypeSpec> {
    static SHARED: OnceLock<Registry<dyn IdTypeSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The name of the help text of an `id` field of type `t` ([`IdTypeSpec::key_help`]); None for a type no key has.
pub fn key_help_of(t: &super::FieldType) -> Option<&'static str> {
    let holds = |id: &&&dyn IdTypeSpec| id.key_kind().spec().field_type() == *t;
    shared().all().iter().find(holds).map(|id| id.key_help())
}

/// Is `id` the id of a built-in ID type?
pub fn is_known(id: &str) -> bool {
    shared().get(id).is_some()
}

/// The ID type a new collection gets when the request names none: a random UUID, which shows nothing about its item.
pub const DEFAULT: &str = "uuid4";

/// The ID type a request asks for: `DEFAULT` when it names none, a refusal that lists the known types when it names another.
pub fn chosen(requested: &str, default: &str) -> crate::ApiResult<String> {
    let id = requested.trim();
    if id.is_empty() {
        return Ok(default.to_string());
    }
    if is_known(id) {
        return Ok(id.to_string());
    }
    let known: Vec<&str> = shared().ids().collect();
    Err(crate::ApiError::invalid_payload(format!(
        "The ID type must be one of: {}.",
        known.join(", ")
    )))
}

/// The ID type a collection of type `from` has after a change to `to`: new items get keys of the new type, keys that exist stay.
/// Only a change that keeps the kind of key is allowed (a random and a time-ordered UUID): the key column would have to change type.
pub fn switched(from: &str, to: &str) -> crate::ApiResult<String> {
    let to = chosen(to, from)?;
    if of(from).key_kind() != of(&to).key_kind() {
        return Err(crate::ApiError::invalid_payload(
            "Number, UUID and text keys can't be swapped: the keys that exist would have to change. Only a switch between uuid4 and uuid7 is allowed.",
        ));
    }
    Ok(to)
}

/// Can a collection of a single item have the ID type `id`? Not one whose keys a person types: nobody is asked for a key when the
/// one item is saved for the first time (issue #1015).
pub fn fits_single(id: &str) -> bool {
    !of(id).given_by_person()
}

/// 400 at `is_single` when the collection `name` of a single item has an ID type it can't have ([`fits_single`]). The message names
/// the collection: an import checks many at once (issue #1089). The files are never a single item: an upload makes one more (issue #1522).
pub fn check_single(name: &str, is_single: bool, id: &str) -> crate::ApiResult<()> {
    if is_single && super::system::collection_stays(name) {
        return Err(crate::ApiError::field(
            "is_single",
            format!(
                "\"{name}\" holds every file, so it can't have a single item.",
                name = crate::items::told(name)
            ),
        ));
    }
    if is_single && !fits_single(id) {
        return Err(crate::ApiError::field(
            "is_single",
            format!("\"{name}\" has a single item, so it can't use the ID type {id}: its item needs a generated ID.", name = crate::items::told(name)),
        ));
    }
    Ok(())
}

/// The entry of the ID type `id`; an unknown or empty id is a number (collections written before ID types).
pub fn of(id: &str) -> &'static dyn IdTypeSpec {
    shared().get(id).unwrap_or(&number::ENTRY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_type_has_one_entry_and_the_ids_are_the_stored_names() {
        assert!(shared().duplicate_ids().is_empty());
        let ids: Vec<&str> = shared().ids().collect();
        assert_eq!(ids, ["number", "uuid4", "uuid7", "text"]);
    }

    #[test]
    fn the_kinds_and_the_time_order_of_each_type() {
        use crate::model::key_kinds::{number, uuid};
        assert_eq!(of("number").key_kind(), number::kind());
        assert_eq!(of("uuid4").key_kind(), uuid::kind());
        assert_eq!(of("uuid7").key_kind(), uuid::kind());
        assert!(of("uuid7").time_ordered() && !of("uuid4").time_ordered());
        assert!(
            of("number").creation_order()
                && of("uuid7").creation_order()
                && !of("uuid4").creation_order()
        );
        // An empty or unknown id reads as a number, the type every collection had before ID types.
        assert_eq!(of("").id(), "number");
        assert!(!is_known("uuid9"));
        // A text key is given by the person and says nothing of the order items were made in (issue #509).
        assert_eq!(of("text").key_kind(), crate::model::key_kinds::text::kind());
        assert!(of("text").given_by_person() && !of("text").creation_order());
        assert_eq!(of("uuid4").key_help(), "primary-key");
        assert_eq!(of("text").key_help(), "primary-key-given");
        assert!(["number", "uuid4", "uuid7"]
            .iter()
            .all(|t| !of(t).given_by_person()));
    }

    #[test]
    fn a_request_gets_the_default_a_known_type_or_a_refusal_that_lists_every_type() {
        assert_eq!(chosen("", DEFAULT).ok().as_deref(), Some("uuid4"));
        assert_eq!(chosen(" ", "uuid7").ok().as_deref(), Some("uuid7"));
        assert_eq!(chosen("number", DEFAULT).ok().as_deref(), Some("number"));
        let refused = chosen("uuid9", DEFAULT)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert_eq!(
            refused,
            "The ID type must be one of: number, uuid4, uuid7, text."
        );
    }

    // The closest test is `the_kinds_and_the_time_order_of_each_type`, which reads what each type is; this is a rule about two settings.
    #[test]
    fn a_single_item_can_have_any_id_type_but_the_one_a_person_types() {
        for id in ["number", "uuid4", "uuid7", ""] {
            assert!(
                fits_single(id) && check_single("home", true, id).is_ok(),
                "{id}"
            );
        }
        assert!(!fits_single("text") && check_single("home", false, "text").is_ok());
        let refused = check_single("home", true, "text")
            .err()
            .map(|e| e.field_errors());
        let refused = refused.unwrap_or_default();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].field, "is_single");
        assert!(refused[0].message.contains("ID type text"));
        assert!(refused[0].message.contains("\"home\""));
        // The files are many, whatever their ID type (issue #1522).
        let files = |single| check_single("files", single, "number");
        assert!(files(false).is_ok());
        let refused = files(true).err().map(|e| e.field_errors());
        let refused = refused.unwrap_or_default();
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].field, "is_single");
        assert!(refused[0].message.contains("\"files\""));
    }

    #[test]
    fn a_uuid_collection_switches_between_random_and_time_ordered_but_never_to_numbers() {
        assert_eq!(switched("uuid4", "uuid7").ok().as_deref(), Some("uuid7"));
        assert_eq!(switched("uuid7", "uuid4").ok().as_deref(), Some("uuid4"));
        assert_eq!(switched("number", "").ok().as_deref(), Some("number"));
        assert_eq!(switched("", "number").ok().as_deref(), Some("number"));
        assert_eq!(switched("text", "").ok().as_deref(), Some("text"));
        for (from, to) in [
            ("number", "uuid4"),
            ("uuid7", "number"),
            ("", "uuid7"),
            ("uuid4", "uuid9"),
            ("text", "uuid4"),
            ("number", "text"),
            ("uuid7", "text"),
        ] {
            assert!(switched(from, to).is_err(), "{from} -> {to}");
        }
    }
}
