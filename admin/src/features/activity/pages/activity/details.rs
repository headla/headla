//! What the right panel shows of an activity entry: a link to the thing that
//! changed, and the changed fields before and after. Pure logic.

use super::system::{is_system, one_of};
use crate::app::state::CollectionInfo;
use crate::components::data_table::Change;
use crate::components::label_of;
use crate::features::{access, auth, automations, jobs, model, users};
use crate::i18n::t;
use crate::i18n::{dates, env, isolate};
use crate::router::Route;
use headla_wire::activity::Entry;
use headla_wire::activity::Fields;
use serde_json::Value;

/// The page of what an entry is about, unless it was deleted or has none.
pub fn link_of(collection: &str, item: &str, action: &str) -> Option<Route> {
    if action == "delete" || item.is_empty() {
        return None;
    }
    match collection {
        "users" => Some(Route::Users(users::Route::User(item.to_string()))),
        "roles" => Some(Route::Access(access::Route::Roles(Some(item.to_string())))),
        "access_policies" => Some(Route::Access(access::Route::Policies(Some(
            item.to_string(),
        )))),
        "collections" => Some(Route::Model(model::Route::Collection(item.to_string()))),
        "api_tokens" => Some(Route::Auth(auth::Route::Tokens)),
        "jobs" => Some(Route::Jobs(jobs::Route::Queue)),
        "webhooks" => Some(Route::Automations(automations::Route::Webhook(
            item.to_string(),
        ))),
        c if is_system(c) => None,
        c => item.parse().ok().map(|id| Route::item_of(c, id)),
    }
}

/// Fields Headla fills in itself.
const BOOKKEEPING: [&str; 4] = [
    "date_created",
    "date_updated",
    "user_created",
    "user_updated",
];

/// A value as the panel shows it: a timestamp in the reader's format, text as
/// is, nothing as a dash, the rest as JSON.
pub fn show(v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::String(s) if s.is_empty() => "(empty)".into(),
        Value::Array(a) if a.is_empty() => "(empty)".into(),
        Value::String(s) => dates::time(s, &env()).map_or_else(|| s.clone(), |when| isolate(&when)),
        other => other.to_string(),
    }
}

/// The browser and system of an entry ("Firefox on Linux"), a dash when none was recorded.
fn client_of(a: &Entry) -> String {
    match a.user_agent.as_deref().map(str::trim) {
        Some(agent) if !agent.is_empty() => headla_core::device_name(agent),
        _ => "—".into(),
    }
}

/// A value of field `key`: a choice by its label ("Draft", not the stored "draft"), a switch as Yes or No, a list of plain values one after the
/// other (issue #1740), anything else as `show` says.
fn shown(info: Option<&CollectionInfo>, key: &str, v: &Value) -> String {
    let field = info.and_then(|i| i.fields.iter().find(|f| f.field == key));
    match (field, v) {
        (Some(f), Value::String(s)) if !f.choices.is_empty() => f.value_text(s),
        (_, Value::Bool(true)) => t!("common-yes"),
        (_, Value::Bool(false)) => t!("common-no"),
        (_, Value::Array(a)) if !a.is_empty() && a.iter().all(is_plain) => a
            .iter()
            .map(|v| shown(info, key, v))
            .collect::<Vec<_>>()
            .join(", "),
        _ => show(v),
    }
}

/// A value that is one word or number, not a list or a group of values.
fn is_plain(v: &Value) -> bool {
    matches!(v, Value::String(_) | Value::Number(_) | Value::Bool(_))
}

/// How a person signed in, as the panel names it: the factors the sign-in used ("Password"); a dash when
/// the entry does not say.
pub fn method_of(after: Option<&Fields>) -> String {
    let words: Vec<String> = match after.and_then(|f| f.get("factors")) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(headla_core::title_case)
            .collect(),
        Some(Value::String(s)) => vec![headla_core::title_case(s)],
        _ => vec![],
    };
    if words.is_empty() {
        "—".into()
    } else {
        words.join(", ")
    }
}

/// The same time in full, with its zone, for the tooltip and the panel ("Dec 5, 2026, 08:20:02 UTC").
pub fn when_full(a: &Entry) -> String {
    dates::exact(&a.timestamp, &env()).unwrap_or_else(|| a.timestamp.clone())
}

/// The words that name an entry, in the panel and on a phone row: "Admin User signed in", "Ana created Demo content".
pub fn entry_title(by: &str, action: &str, item: &str) -> String {
    if action == "login" {
        return t!("activity-activity-title-signed-in", who = isolate(by)).to_string();
    }
    let said = label_of(action).text.to_lowercase();
    if item.is_empty() {
        t!(
            "activity-activity-title-action",
            who = isolate(by),
            action = said
        )
        .to_string()
    } else {
        t!(
            "activity-activity-title-action-item",
            who = isolate(by),
            action = said,
            item = isolate(item)
        )
        .to_string()
    }
}

/// What the title says of the item: a number, or the short id of an item with no name, is told with its collection ("Articles #7",
/// "Users #399ec1d3"), a name stays as the table shows it.
pub fn item_in_title(collection: &str, shown: &str, item: &str) -> String {
    let number = shown == item && !item.is_empty() && item.chars().all(|c| c.is_ascii_digit());
    let short = shown
        .strip_prefix('#')
        .is_some_and(|s| !s.is_empty() && item.starts_with(s));
    if number {
        format!("{collection} {}", isolate(&format!("#{item}")))
    } else if short {
        format!("{collection} {}", isolate(shown))
    } else {
        shown.to_string()
    }
}

/// What the title says of a thing of Headla's own that has no name to show: one of its kind ("a user", "an API token"), so the sentence
/// reads as one (issue #1574); its id is in the panel. None for a thing with a name, for the content, and for an action whose words take
/// no such thing ("password changed").
pub fn thing_in_title(action: &str, collection: &str, shown: &str, item: &str) -> Option<String> {
    const TAKES_ONE: [&str; 7] = [
        "create", "update", "delete", "invite", "revoke", "cancel", "retry",
    ];
    let named = shown != item && !shown.starts_with('#') && collection != "grants";
    if named || item.is_empty() || !TAKES_ONE.contains(&action) {
        return None;
    }
    one_of(collection)
}

/// What the right panel lists for an entry, in its order: who (the name and, on its own row, the email when there is one), the collection and the item, the exact
/// time, the method of a sign-in, the address and the client ("Firefox on Linux"; a dash for work Headla did itself).
pub fn panel_pairs(
    a: &Entry,
    by: &str,
    email: Option<String>,
    collection: &str,
    item: &str,
    when: String,
) -> Vec<(String, String)> {
    // The name, and under it the email when the name is not the email: both are the person's, each on its own row.
    let mut pairs = vec![(t!("activity-activity-by"), by.to_string())];
    if let Some(email) = email {
        pairs.push((t!("common-email"), email));
    }
    if a.action != "login" && !item.is_empty() {
        pairs.push((t!("common-collection"), collection.to_string()));
        pairs.push((t!("activity-activity-item"), item.to_string()));
    }
    // Set apart from its label in a right-to-left language; the tooltip and the export keep the text unmarked (issue #1938).
    pairs.push((t!("activity-activity-when"), isolate(&when)));
    if a.action == "login" {
        pairs.push((
            t!("activity-activity-sign-in-method"),
            method_of(a.after.as_ref()),
        ));
    }
    pairs.push((
        t!("activity-activity-ip-address"),
        a.ip_address.clone().unwrap_or_else(|| "—".into()),
    ));
    pairs.push((t!("activity-activity-client"), client_of(a)));
    pairs
}

/// A value that says nothing on a new entry: nothing, an empty text or an empty list. A number (0) and a switch (false) are values
/// the person set, so they stay.
fn blank(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        Some(_) => false,
    }
}

/// The changed fields: every key of `before` and `after` (before's first),
/// with both values, the bookkeeping fields last. A side that was not
/// recorded shows as a dash. The id is the Item row's, and a new entry leaves out the fields that have no value (issue #512).
/// `own` writes the values it knows (the keys of Headla's own collections, `field_words`).
pub fn changes_with(
    before: &Option<Fields>,
    after: &Option<Fields>,
    info: Option<&CollectionInfo>,
    own: &dyn Fn(&str, &Value) -> Option<String>,
) -> Vec<Change> {
    let said = |side: &Fields, k: &str| match side.get(k) {
        Some(v) => own(k, v).unwrap_or_else(|| shown(info, k, v)),
        None => "—".into(),
    };
    let empty = Fields::new();
    let (b, a) = (
        before.as_ref().unwrap_or(&empty),
        after.as_ref().unwrap_or(&empty),
    );
    let mut all: Vec<Change> = b
        .keys()
        .chain(a.keys().filter(|k| !b.contains_key(*k)))
        .filter(|k| k.as_str() != "id")
        .filter(|k| before.is_some() || !blank(a.get(*k)))
        .map(|k| Change {
            field: k.clone(),
            name: None,
            before: said(b, k),
            after: said(a, k),
            system: BOOKKEEPING.contains(&k.as_str()),
            // Shown as a word (`title_case`), so it reads as text, not in the code face.
            label: true,
            fresh: before.is_none(),
        })
        .collect();
    // Stable: the fields keep their order within each group.
    all.sort_by_key(|c| c.system);
    all
}

/// [`changes_with`] for fields that belong to no collection of Headla.
#[cfg(test)]
fn changes_of(
    before: &Option<Fields>,
    after: &Option<Fields>,
    info: Option<&CollectionInfo>,
) -> Vec<Change> {
    changes_with(before, after, info, &|_, _| None)
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "details_words_tests.rs"]
mod words_tests;
