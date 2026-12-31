//! Who owns an item (issues #245, #432): the fields that can hold the signed-in person, the picker of the owner that offers them, and
//! what the side panel needs about a saved owner. Pure logic, so it is unit-tested.

use super::scope::Scope;
use crate::app::state::FieldInfo;
use crate::i18n::{isolate, t};
use crate::presentation::controls;
use headla_core::title_case;

/// A choice of the picker of the owner: its path (`owner_user`, or `author.user_id` through a link), the words that name it, and
/// whether the picker offers it (`false` for a saved owner kept as a choice of its own).
#[derive(Clone, PartialEq, Debug)]
pub struct OwnerChoice {
    pub path: String,
    pub label: String,
    pub offered: bool,
}

/// Can a field hold the id of the signed-in person? A field the server fills with the person (user-created, user-updated), a link
/// to the users (many-to-one or one-to-one), a field edited with the `user` control, or a uuid that is not the item's own id. Plain
/// text (a title, a name), a number, a flag, a fixed choice or a link to another collection cannot: a rule on it never matches.
pub fn can_hold_person(f: &FieldInfo) -> bool {
    let filled = f
        .kinds
        .iter()
        .any(|k| k == "user-created" || k == "user-updated");
    let link_to_users = f.points_at_one() && f.related.as_deref() == Some("users");
    let marked = controls::view(&f.control).holds_person();
    let id = f.kind == "uuid" && !f.primary;
    filled || link_to_users || ((marked || id) && f.choices.is_empty())
}

/// The words of a key: an id field (`user_id`) is named after what it points at ("User").
fn key_words(key: &str) -> String {
    title_case(
        key.strip_suffix("_id")
            .filter(|k| !k.is_empty())
            .unwrap_or(key),
    )
}

/// The words that name a field: its label, else its key written as words.
pub(super) fn words_of(f: &FieldInfo) -> String {
    match f.label.trim() {
        "" => key_words(&f.field),
        label => label.to_string(),
    }
}

/// "Author's User": the words of a link and of a field of the item it points at.
pub(super) fn through(link: &str, field: &str) -> String {
    t!(
        "access-panel-owner-path",
        link = isolate(link),
        field = isolate(field)
    )
}

/// The fields the picker offers as the owner: the fields of the collection that can hold a person, then, for each link to one item
/// of another collection, the fields of that collection that can (`author.user_id`, one link deep). `related` lists the fields of a
/// collection.
pub fn owner_choices(
    fields: &[FieldInfo],
    related: &dyn Fn(&str) -> Vec<FieldInfo>,
) -> Vec<OwnerChoice> {
    let choice = |path: String, label: String| OwnerChoice {
        path,
        label,
        offered: true,
    };
    let mut out: Vec<OwnerChoice> = fields
        .iter()
        .filter(|f| can_hold_person(f))
        .map(|f| choice(f.field.clone(), words_of(f)))
        .collect();
    for link in fields.iter().filter(|f| f.points_at_one()) {
        let Some(target) = link.related.as_deref().filter(|c| *c != "users") else {
            continue;
        };
        for f in related(target).iter().filter(|f| can_hold_person(f)) {
            let path = format!("{}.{}", link.field, f.field);
            out.push(choice(path, through(&words_of(link), &words_of(f))));
        }
    }
    out
}

/// The words of a path through links (`author.profile.account_id`): each step is named by the field it reaches when the schema
/// knows it, else by its key. Also the last field, when the schema knows it.
pub fn path_words(
    path: &str,
    fields: &[FieldInfo],
    related: &dyn Fn(&str) -> Vec<FieldInfo>,
) -> (String, Option<FieldInfo>) {
    let mut known = fields.to_vec();
    let mut words: Option<String> = None;
    let mut last = None;
    for key in path.split('.') {
        last = known.iter().find(|f| f.field == key).cloned();
        let step = last.as_ref().map_or_else(|| key_words(key), words_of);
        known = last
            .as_ref()
            .and_then(|f| f.related.clone())
            .map_or_else(Vec::new, |c| related(&c));
        words = Some(words.map_or(step.clone(), |w| through(&w, &step)));
    }
    (words.unwrap_or_default(), last)
}

/// A saved owner the picker does not offer (`author.profile.account_id`), as a choice of its own. When the schema knows the last
/// field and it cannot hold a person (`title`, saved by an older picker), the words say so: a rule on it never matches the person.
fn kept_choice(
    path: &str,
    fields: &[FieldInfo],
    related: &dyn Fn(&str) -> Vec<FieldInfo>,
) -> OwnerChoice {
    let (words, last) = path_words(path, fields, related);
    let label = match last {
        Some(f) if !can_hold_person(&f) => t!("access-panel-owner-unfit", field = isolate(&words)),
        _ => words,
    };
    OwnerChoice {
        path: path.to_string(),
        label,
        offered: false,
    }
}

/// The paths of the choices the picker offers, without the saved owners kept as choices of their own: whether a collection has an
/// owner at all, and the guess of one, are judged on these only.
pub fn offered_paths(owners: &[OwnerChoice]) -> Vec<String> {
    owners
        .iter()
        .filter(|c| c.offered)
        .map(|c| c.path.clone())
        .collect()
}

/// What the side panel needs about owners: the choices of the picker, and the words of the owner of `items` for the sentence. A saved
/// owner the picker does not offer (a path two links deep, or a field it no longer offers) is kept as a choice of its own, so a valid
/// rule is never cleared. `fields` is None while the schema is loading.
pub fn owners_for(
    fields: Option<&[FieldInfo]>,
    related: &dyn Fn(&str) -> Vec<FieldInfo>,
    items: &Scope,
    save: &Scope,
) -> (Vec<OwnerChoice>, String) {
    let fields = fields.unwrap_or_default();
    let mut choices = owner_choices(fields, related);
    for scope in [items, save] {
        if let Scope::Own(path) = scope {
            if !path.is_empty() && !choices.iter().any(|c| &c.path == path) {
                choices.push(kept_choice(path, fields, related));
            }
        }
    }
    let words = match items {
        Scope::Own(path) => choices
            .iter()
            .find(|c| &c.path == path)
            .map(|c| c.label.clone())
            .unwrap_or_default(),
        _ => String::new(),
    };
    (choices, words)
}

/// The field that most likely holds the owner of an item, among the fields that can hold a person: one named like an owner, else
/// none. No guess is made by position, since a rule on any other field never matches the person.
pub fn guess_owner(owners: &[String]) -> String {
    ["owner", "user_created", "created_by", "user", "author"]
        .iter()
        .find_map(|name| owners.iter().find(|f| f == name))
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
