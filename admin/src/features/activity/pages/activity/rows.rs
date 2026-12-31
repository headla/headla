//! The activity table's rows: when, action, collection, item, who and from where. The columns are in `columns`.

use super::details::{entry_title, item_in_title, link_of, panel_pairs, thing_in_title, when_full};
use super::field_words;
use super::file_words;
use super::rename::{rename_changes, shown_item};
use super::system::system_name;
use crate::app::state::Schema;
use crate::components::data_table::Row;
use crate::components::{label_of, MomentText, StatusBadge};
use crate::features::access::grant_title;
use crate::i18n::t;
use crate::i18n::{dates, env};
use dioxus::prelude::*;
use headla_wire::activity::Entry;
use headla_wire::tokens::ApiToken;
use headla_wire::users::{email_of, User};

/// A person by name, or by email when they have no name (a name is shorter, so the columns fit their card; issue #341).
fn name_of(users: &[User], id: &str) -> Option<String> {
    users
        .iter()
        .find(|u| u.id == id)
        .map(crate::features::users::name_of)
}

/// Who made a change: their name (or email), "system" or "deleted user"; "Unknown person" when the people could not be read (`users`
/// None), because nobody is then known to be deleted (issue #1574).
pub fn who(users: Option<&[User]>, id: Option<&str>) -> String {
    match (id, users) {
        (None, _) => "system".into(),
        (Some(_), None) => t!("activity-activity-unknown-person"),
        (Some(id), Some(users)) => {
            name_of(users, id).unwrap_or_else(|| t!("activity-activity-deleted-user"))
        }
    }
}

/// Who is shown for an entry: the person, "API token" for a request made with
/// a token, the email that was tried for a failed sign-in, or `who`'s answer.
fn by_of(users: Option<&[User]>, a: &Entry) -> String {
    if a.by_token() {
        return t!("activity-activity-api-token");
    }
    if a.user.is_none() && a.action == "login_failed" {
        return a.attempted_email().unwrap_or("someone").to_string();
    }
    who(users, a.user.as_deref())
}

/// What a collection is called in the activity: a system collection by its name in `system` ("API tokens"), any other by its key read
/// as words ("Articles").
pub fn collection_label(collection: &str) -> String {
    system_name(collection).unwrap_or_else(|| crate::app::state::built_in_title(collection))
}

/// Does any entry of the page name an API token (its Item column then needs the token list)?
pub fn names_tokens(entries: &[Entry]) -> bool {
    entries.iter().any(|a| a.collection == "api_tokens")
}

/// The collection of the permissions; the item of its entries is `<role>:<area>:<privilege>`.
const GRANTS: &str = "grants";

/// Is `item` the text of an id: 36 characters, hex digits and four dashes? Anything else (user data) is not cut.
fn is_id(item: &str) -> bool {
    item.len() == 36
        && item.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
        && item.chars().filter(|c| *c == '-').count() == 4
}

/// An id as the first eight characters after a hash ("#399ec1d3"): short, no cut-off mark, and no one reads it for a name.
fn short_id(item: &str) -> String {
    format!("#{}", item.chars().take(8).collect::<String>())
}

/// What the Item column says: a person by their name or email (an entry of `users` names the person by id), an API token by its name
/// (issue #262), a permission by its area and action (issue #1574), an id that is a long code and has no name by `short_id` (the whole id is the tooltip and the export), a sentence with a capital,
/// anything else as it is (issue #341).
pub fn item_label(users: &[User], tokens: &[ApiToken], collection: &str, item: &str) -> String {
    if collection == "users" {
        if let Some(name) = name_of(users, item) {
            return name;
        }
    }
    if collection == "api_tokens" {
        if let Some(token) = tokens.iter().find(|t| t.id == item) {
            return token.name.clone();
        }
    }
    if collection == GRANTS {
        if let Some(title) = grant_title(item) {
            return title;
        }
    }
    if is_id(item) {
        return short_id(item);
    }
    // The settings are logged under a word of Headla ("project"), which is named in the language of the admin (issue #1740).
    if collection == "settings" {
        if let Some(name) = system_name(item) {
            return name;
        }
    }
    if item.contains(' ') {
        return headla_core::title_case(item);
    }
    item.to_string()
}

/// What the tooltip and the CSV say for the Item cell: the whole id where the cell shows only the short id of an item no name was found
/// for ("#09a7fa8e"), else what the cell says, so a named item never shows its raw id on hover (issue 409). Decided from the id, not
/// from how the text looks: a token whose name ends in "…" keeps its name.
pub fn item_tip(shown: &str, item: &str) -> String {
    if is_id(item) && shown == short_id(item) {
        item.to_string()
    } else {
        shown.to_string()
    }
}

/// The time of an entry as a person reads it, in their time zone.
fn when(a: &Entry) -> String {
    dates::time(&a.timestamp, &env()).unwrap_or_else(|| a.timestamp.clone())
}

/// The email of the person who made the entry, when it is not already the name shown (the panel lists it on its own line).
fn email_in_full(users: &[User], a: &Entry, by: &str) -> Option<String> {
    a.user
        .as_deref()
        .and_then(|id| email_of(users, id))
        .filter(|email| *email != by && !a.by_token())
        .map(str::to_string)
}

fn row(
    a: &Entry,
    (by, email): (String, Option<String>),
    shown_item: String,
    schema: Option<&Schema>,
) -> Row {
    let (action, collection, item, when) = (
        a.action.clone(),
        a.collection.clone(),
        a.item.clone(),
        when(a),
    );
    let said = label_of(&action).text;
    let shown_collection = collection_label(&collection);
    let ip = a.ip_address.clone().unwrap_or_else(|| "—".into());
    let full = when_full(a);
    // A permission keeps its whole item in the export: the cell does not say whose it is.
    let tip = if collection == GRANTS {
        item.clone()
    } else {
        item_tip(&shown_item, &item)
    };
    let in_title = item_in_title(&shown_collection, &shown_item, &item);
    let told = thing_in_title(&action, &collection, &shown_item, &item);
    let title = entry_title(&by, &action, told.as_ref().unwrap_or(&in_title));
    let details = panel_pairs(a, &by, email, &shown_collection, &in_title, full.clone());
    // The collection is shown by its name ("Users"), not by its key; an item that is a sentence starts with a capital ("Demo content").
    Row {
        id: a.id.to_string(),
        cells: vec![
            // On a phone only When and Action fit: the title says who did what, and the time sits under it (issue 409).
            rsx! { div { class: "two-line phone-stack",
                span { class: "phone-line", "{title}" }
                span { class: "num when-line", MomentText { first: when.clone() } }
            } },
            rsx! { StatusBadge { code: action.clone() } },
            rsx! { span { "{shown_collection}" } },
            rsx! { "{shown_item}" },
            rsx! { "{by}" },
            rsx! { span { class: "dimmed", "{ip}" } },
        ],
        text: vec![
            // The tooltip: the readable exact time with the offset of its instant (`dates::exact_text`, review of #109).
            full.clone(),
            said.clone(),
            shown_collection.clone(),
            // Searched and exported with plain spaces: the no-break spaces of a rename only keep its keys on one line (issue #425).
            tip.replace('\u{a0}', " "),
            by.clone(),
            ip.clone(),
        ],
        title: title.clone(),
        open: link_of(&collection, &item, &action),
        // A sign-in is no change: its method is a row of the panel, and it has no Changes card.
        changes: if action == "login" {
            vec![]
        } else {
            rename_changes(a).unwrap_or_else(|| field_words::changes(a, schema))
        },
        shown: vec![],
        details,
    }
}

/// The row of one entry, as the table draws it and the shared panel shows it (an item's history uses it without the table).
/// `users` is None when the people could not be read.
pub fn row_of(
    a: &Entry,
    users: Option<&[User]>,
    tokens: &[ApiToken],
    schema: Option<&Schema>,
) -> Row {
    let (by, known) = (by_of(users, a), users);
    let users = users.unwrap_or_default();
    let email = email_in_full(users, a, &by);
    let mut shown = row(a, (by, email), shown_item(users, tokens, a), schema);
    file_words::refine(a, known, &mut shown.changes);
    shown
}

pub fn rows(
    list: &[Entry],
    users: Option<&[User]>,
    tokens: &[ApiToken],
    schema: Option<&Schema>,
) -> Vec<Row> {
    list.iter()
        .map(|a| row_of(a, users, tokens, schema))
        .collect()
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "things_tests.rs"]
mod things_tests;
