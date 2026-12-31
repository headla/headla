//! Names Headla gives things itself, in the reader's language: the built-in roles, the help of the fields it makes and the
//! filter operators. A name is translated only while it is still the English one Headla wrote for that very role or field: a
//! role a person renamed, or help a person typed, is theirs and is shown as it was saved, whatever it equals (issue #1240).
//! A translation that a reader sends back unchanged is saved as its English source, so it keeps following the language of
//! every reader (review of #239).

use super::{text, ENGLISH};
use crate::access::{Role, ANON_ROLE, AUTHENTICATED_ROLE};
use crate::files;
use crate::model::recipes::m2m::is_link_order;
use crate::model::{id_types, Collection, Field};

/// The part of the message keys of a built-in role (`anon`, `authenticated`, `administrator`); None for any other role.
fn role_part(role: &Role) -> Option<&'static str> {
    if role.id == ANON_ROLE {
        Some("anon")
    } else if role.id == AUTHENTICATED_ROLE {
        Some("authenticated")
    } else if role.is_administrator() {
        Some("administrator")
    } else {
        None
    }
}

/// `saved` in language `tag` when it is still the English message `key`; else `saved` as it is.
fn while_unchanged(tag: &str, key: &str, saved: &str) -> String {
    match (super::message(ENGLISH, key), text(tag, key, &[])) {
        (Some(english), Some(own)) if english == saved => own,
        _ => saved.to_string(),
    }
}

/// The English source of `given` when it is message `key` in some language; else `given` as it is.
fn source_of(key: &str, given: &str) -> String {
    let english = super::message(ENGLISH, key);
    let translated = super::tags()
        .into_iter()
        .any(|tag| super::message(tag, key) == Some(given));
    match english {
        Some(english) if translated => english.to_string(),
        _ => given.to_string(),
    }
}

/// Which words of a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleText {
    Name,
    Description,
}

/// The words `given` for the name or the description of `role` as they are saved: a translation of a built-in role's
/// words is its English source; anything else is the person's own.
pub fn role_source(role: &Role, which: RoleText, given: &str) -> String {
    let part = match which {
        RoleText::Name => "name",
        RoleText::Description => "description",
    };
    role_part(role).map_or_else(
        || given.to_string(),
        |role| source_of(&format!("role-{role}-{part}"), given),
    )
}

/// The name and the description of a role as language `tag` writes them.
pub fn role_words(tag: &str, role: &Role) -> (String, String) {
    match role_part(role) {
        Some(part) => (
            while_unchanged(tag, &format!("role-{part}-name"), &role.name),
            while_unchanged(tag, &format!("role-{part}-description"), &role.description),
        ),
        None => (role.name.clone(), role.description.clone()),
    }
}

/// The first part of the key of every help text Headla writes for a field it makes: each `field-help-*` message of the
/// English catalogue is one, so the catalogue is the one list of that help.
const FIELD_HELP: &str = "field-help-";

/// The keys of the help Headla writes for the fields it makes, in order.
fn help_keys() -> impl Iterator<Item = &'static str> {
    super::keys(ENGLISH)
        .into_iter()
        .filter(|key| key.starts_with(FIELD_HELP))
}

/// The help Headla writes for a field it makes, as it is saved: the English message `field-help-<name>`. Empty when English
/// lacks it (a test holds every field Headla makes to a message in every language).
pub fn system_help(name: &str) -> String {
    super::message(ENGLISH, &format!("{FIELD_HELP}{name}"))
        .unwrap_or_default()
        .to_string()
}

/// The key of the help Headla writes for the field `f` of `collection`, for a field Headla makes: the primary key (its help
/// says who gives the key), the order of a junction's links and the fields of `files`. None for a field a person makes, also one
/// with such a name that is not made the way Headla makes it (issue #1313). A rename does not lose the help: the key, the
/// order of the links and the fields of `files` cannot be renamed, and a junction is told by its links, not by its name. An order
/// that was renamed while that was allowed (until issue #1840) keeps its help as it was saved. `collection` is the whole
/// collection, not what one caller sees of it (`headla_access::SeenField::help_key`).
pub fn help_key(collection: &Collection, f: &Field) -> Option<String> {
    let name = if f.is_pk() {
        id_types::key_help_of(&f.field_type)
    } else if is_link_order(collection, f) {
        Some("link-order")
    } else if collection.collection == files::COLLECTION {
        files::definition::help_name(f)
    } else {
        None
    };
    name.map(|name| format!("{FIELD_HELP}{name}"))
}

/// The help Headla writes for the field `f` of `collection`, as it is saved: the English text of its [`help_key`]; empty for a
/// field a person makes.
pub fn made_help(collection: &Collection, f: &Field) -> String {
    help_key(collection, f)
        .and_then(|key| super::message(ENGLISH, &key))
        .unwrap_or_default()
        .to_string()
}

/// The help text `saved` of a field as language `tag` writes it, where `key` is the [`help_key`] of that field: the help Headla
/// wrote for it, translated; any other help, and every help of a field with no key, as it is.
pub fn field_help(tag: &str, key: Option<&str>, saved: &str) -> String {
    key.map_or_else(|| saved.to_string(), |key| while_unchanged(tag, key, saved))
}

/// The help text `given` for a field as it is saved, where `made` is the [`made_help`] of that field (empty for a field a
/// person made): a translation of `made` is its English source; anything else, a person's own help above all, is kept as sent
/// (review of #239).
pub fn field_help_source(made: &str, given: &str) -> String {
    help_keys()
        .find(|key| !made.is_empty() && super::message(ENGLISH, key) == Some(made))
        .map_or_else(|| given.to_string(), |key| source_of(key, given))
}

/// The help text `given` for the field `f` of `collection` as it is saved: [`field_help_source`] with the help Headla writes
/// for that very field.
pub fn saved_help(collection: &Collection, f: &Field, given: &str) -> String {
    field_help_source(&made_help(collection, f), given)
}

/// The name of the filter operator `id` (`_eq`) in language `tag`: its message, else the label of the registry, else the id.
pub fn operator_label(tag: &str, id: &str) -> String {
    let key = format!("operator-{}", id.trim_start_matches('_').replace('_', "-"));
    text(tag, &key, &[])
        .or_else(|| {
            crate::items::operators::shared()
                .get(id)
                .map(|o| o.meta().label.to_string())
        })
        .unwrap_or_else(|| id.to_string())
}

#[cfg(test)]
#[path = "builtin_tests.rs"]
mod tests;
