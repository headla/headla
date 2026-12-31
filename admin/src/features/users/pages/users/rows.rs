//! The users table's columns and rows: name, email, roles, status and last
//! sign-in.

use super::UserDraft;
use crate::app::state::Reads;
use crate::components::data_table::{Column, Row};
use crate::components::{badge_width, date_width, label_of, MomentText, StatusBadge};
use crate::features::access::role_called;
use crate::features::users;
use crate::i18n::t;
use crate::i18n::{dates, env, isolate};
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;

/// Does the list show the column `key` to a person who may read `reads` of the people (issue #1142)? The Name column holds two fields, and
/// stays when nothing else says who a row is about.
fn shows(key: &str, reads: &Reads) -> bool {
    match key {
        "first_name" => reads.field(key) || reads.field("last_name") || !reads.field("email"),
        _ => reads.field(key),
    }
}

/// The columns of the list, without those of the fields the person may not read. On a phone each person is a card with every value on a
/// line of its own under its column's name, so no column is left out there and nothing is cut off (issue #546 review), as the roles list
/// does.
pub fn columns(phone: bool, reads: &Reads) -> Vec<Column> {
    let name = Column::new("first_name", &t!("common-name"));
    // The server sorts by the first name, so the column sorts only for a person who may read it.
    let name = if reads.field("first_name") {
        name.sortable()
    } else {
        name
    };
    let mut all = vec![
        name.min(if phone { 120 } else { 190 }).grow(),
        Column::new("email", &t!("common-email"))
            .sortable()
            .min(210),
        Column::new("roles", &t!("common-role")).sortable().min(140),
        Column::new("status", &t!("common-status"))
            .sortable()
            .min(badge_width(&["active", "invited", "suspended"])),
        // The day and the time, as every list writes a moment (review of issue #109); the tooltip has it with its zone.
        Column::new("last_access", &t!("common-last-sign-in"))
            .sortable()
            .min(date_width(dates::Style::DateTime)),
    ];
    all.retain(|c| shows(&c.key, reads));
    all
}

/// The draft for editing this user. It keeps which fields the server left out, so the form neither shows them empty nor saves them so.
pub fn draft_of(u: &User) -> UserDraft {
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let hidden = [
        ("email", u.email.is_none()),
        ("first_name", u.first_name.is_none()),
        ("last_name", u.last_name.is_none()),
        ("roles", u.roles.is_none()),
        ("status", u.status.is_none()),
    ];
    UserDraft {
        id: Some(u.id.clone()),
        email: text(&u.email),
        first: text(&u.first_name),
        last: text(&u.last_name),
        password: String::new(),
        roles: u.held().to_vec(),
        stored: Some(u.clone()),
        status: text(&u.status),
        invite: false,
        hidden: hidden
            .into_iter()
            .filter(|(_, left_out)| *left_out)
            .map(|(field, _)| field)
            .collect(),
    }
}

/// The user's name, or their email when they have none.
pub fn display_name(u: &User) -> String {
    users::name_of(u)
}

/// The names of the roles a user holds.
fn role_names(u: &User, roles: &[Role]) -> Vec<String> {
    u.held().iter().map(|r| role_called(roles, r)).collect()
}

/// The names of the roles of `u` as one sort key, in lower case: "" for a person with no role, who comes first.
pub fn roles_key(u: &User, roles: &[Role]) -> String {
    role_names(u, roles).join(", ").to_lowercase()
}

fn roles_text(names: &[String]) -> String {
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

fn last_access(u: &User) -> String {
    u.last_sign_in()
        // The list says the day and the time ("Nov 28, 2026 at 09:17"); the tooltip has the whole moment with its zone.
        .map(|s| dates::time(s, &env()).unwrap_or_else(|| s.to_string()))
        .unwrap_or_else(|| t!("users-users-never"))
}

/// The same moment in full, with its zone, for the tooltip.
fn last_access_full(u: &User) -> String {
    u.last_sign_in()
        .map(|s| dates::full(s).unwrap_or_else(|| s.to_string()))
        .unwrap_or_else(|| t!("users-users-never"))
}

/// The name of the list's Name column when the person has none: "No name", as the address is in the column beside it; when the names may
/// not be read, what else they are called (issue #1142).
fn unnamed_as(u: &User) -> String {
    if u.first_name.is_none() && u.last_name.is_none() {
        display_name(u)
    } else {
        t!("users-users-no-name")
    }
}

#[component]
fn NameCell(name: String, initials: String, unnamed: bool) -> Element {
    rsx! {
        div { class: "row user-name", style: "flex-wrap:nowrap",
            div { class: "avatar", "{initials}" }
            span { class: if unnamed { "dimmed" } else { "" }, style: "font-weight:500", "{name}" }
        }
    }
}

/// An address that may break only before its "@" when it does not fit (issue #546 review: it broke at a hyphen of the name part).
#[component]
fn EmailCell(email: String) -> Element {
    let (local, domain) = email
        .split_once('@')
        .map(|(l, d)| (l.to_string(), format!("@{d}")))
        .unwrap_or((email.clone(), String::new()));
    rsx! {
        span { class: "user-email", "{local}" wbr {} "{domain}" }
    }
}

#[component]
fn RoleBadges(names: Vec<String>) -> Element {
    rsx! {
        div { class: "row", style: "gap:0.25rem;flex-wrap:nowrap",
            for n in names.iter() { span { key: "{n}", class: "badge accent role-chip", "{n}" } }
            if names.is_empty() { span { class: "dimmed small", {t!("users-users-signed-in-only")} } }
        }
    }
}

/// "Mara Lindqvist" as "ML".
fn initials_of(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// One value of a row: the key of its column, its cell, the same as text, and its line of the right panel (the name is the title there).
type Value = (&'static str, Element, String, Option<(String, String)>);

/// The values of a person in the order of the columns.
fn values(u: &User, roles: &[Role]) -> Vec<Value> {
    let initials = u
        .name()
        .map_or_else(|| "?".into(), |name| initials_of(&name));
    // A locked account shows "Locked" in the status column (issue #283); its state otherwise is the stored status.
    let status = if u.locked_until.is_some() {
        "locked".to_string()
    } else {
        u.state().to_string()
    };
    let (email, last) = (u.address().to_string(), last_access(u));
    let names = role_names(u, roles);
    let unnamed = u.full_name().is_none();
    let listed = u.full_name().unwrap_or_else(|| unnamed_as(u));
    let (cell_name, cell_names, cell_email) = (listed.clone(), names.clone(), email.clone());
    let halves = u.last_sign_in().and_then(|s| dates::time_halves(s, &env()));
    let (day, clock) = halves.unwrap_or((last.clone(), String::new()));
    // The panel's line sets a time apart from its label (issue #1938); "Never" stays plain.
    let last_apart = if u.last_sign_in().is_some() {
        isolate(&last)
    } else {
        last
    };
    let badge = status.clone();
    vec![
        (
            "first_name",
            rsx! { NameCell { name: cell_name, initials, unnamed } },
            listed,
            None,
        ),
        (
            "email",
            rsx! { EmailCell { email: cell_email } },
            email.clone(),
            Some((t!("common-email"), email)),
        ),
        (
            "roles",
            rsx! { RoleBadges { names: cell_names } },
            names.join(", "),
            Some((t!("common-roles"), roles_text(&names))),
        ),
        (
            "status",
            rsx! { StatusBadge { code: badge } },
            label_of(&status).text,
            Some((t!("common-status"), status)),
        ),
        (
            "last_access",
            rsx! { MomentText { first: day, second: clock } },
            last_access_full(u),
            Some((t!("common-last-sign-in"), last_apart)),
        ),
    ]
}

fn row(u: &User, roles: &[Role], reads: &Reads) -> Row {
    let (mut cells, mut text, mut details) = (vec![], vec![], vec![]);
    for (key, cell, words, line) in values(u, roles) {
        if shows(key, reads) {
            cells.push(cell);
            text.push(words);
            details.extend(line);
        }
    }
    Row {
        id: u.id.clone(),
        cells,
        text,
        title: display_name(u),
        shown: vec![],
        details,
        open: Some(Route::Users(users::Route::User(u.id.clone()))),
        changes: vec![],
    }
}

/// The rows of the list, each with the values of the `columns` of the same `reads`.
pub fn rows(users: &[User], roles: &[Role], reads: &Reads) -> Vec<Row> {
    users.iter().map(|u| row(u, roles, reads)).collect()
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
