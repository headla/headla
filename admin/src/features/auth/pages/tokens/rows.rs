//! The tokens table's columns and rows: name, role, the start of the secret,
//! status, last day, last use and when it was made.

use crate::components::data_table::{Column, Row};
use crate::components::{
    badge_width, date_width, heading_width, label_of, name_width, words_width, MomentText,
    StatusBadge,
};
use crate::features::access::role_called;
use crate::i18n::t;
use crate::i18n::{dates, dates::Style, env, isolate};
use dioxus::prelude::*;
use headla_core::time::parse_rfc3339;
use headla_core::{SortKey, AUTHENTICATED_ROLE};
use headla_wire::access::Role;
use headla_wire::tokens::ApiToken;

/// The room a name and a role have at least, when their words need it, whatever the other columns ask for: 100 px of words and the padding of the
/// cell, so a name of two ordinary words ("Website build", "Reader check") and the role "Signed in" are on one line in every language. With more, the
/// table would not fit its card in Arabic (the step `tokens-names`, at 1440 px).
const WORDS_KEEP: u32 = 124;

/// What the end of a token takes beyond a moment on the minute: ":59" in the figures of the table (issue #1519); a fraction is in the details and the tooltip.
const EXACT_PX: u32 = 28;

/// The columns of the table; on a phone (`phone`) every one shows, on a wide window Created starts in the Columns menu. The name column is as
/// wide as the longest name of `tokens`, in any script (issue #1033), up to [`WORDS_KEEP`]; past that it takes the room the
/// others leave, and a name that is longer still goes on on the next line, as a role does, so neither is ever cut. It never gets wider than its names: the room
/// short names leave is after the last value.
pub fn columns(phone: bool, tokens: &[ApiToken], roles: &[Role]) -> Vec<Column> {
    let names: Vec<String> = tokens.iter().map(|t| t.name.clone()).collect();
    let held: Vec<String> = tokens.iter().map(|t| role_words(roles, &t.role)).collect();
    let masks: Vec<String> = tokens.iter().map(|t| masked(&t.prefix)).collect();
    let (role, token) = (t!("common-role"), t!("auth-tokens-token"));
    let status = t!("common-status");
    let states = badge_width(&["active", "expired", "revoked"]);
    let last_used = Column::new("last_used", &t!("auth-tokens-last-used"))
        .sortable()
        .min(date_width(Style::DateTime));
    let created = Column::new("created", &t!("common-created"))
        .sortable()
        .min(date_width(Style::DateTime));
    vec![
        Column::new("name", &t!("common-name"))
            .sortable()
            .min(name_width(&t!("common-name"), &names).min(WORDS_KEEP)),
        Column::new("role", &role)
            .sortable()
            .min(words_width(&role, &held).min(WORDS_KEEP)),
        Column::new("prefix", &token)
            .sortable()
            .min(words_width(&token, &masks)),
        Column::new("status", &status)
            .sortable()
            .min(heading_width(&status).max(states)),
        // The end of a token reads as every moment does, with its time and zone, on one line (review 2 of issue #109); it is exact, so a touch screen
        // that has no tooltip still reads the end (issue #1519). On a wide window Created waits in the
        // Columns menu (and the details show it), so the table fits its card beside the settings menu; a phone's card names it.
        Column::new("expires", &t!("auth-tokens-last-day"))
            .sortable()
            .min(date_width(Style::DateTime) + EXACT_PX),
        // The end of a token is a whole moment with its seconds (issue #1519) and the card is too narrow for two of them in every language (Arabic needs
        // 24 px more than it has), so on a wide window Last used and Created wait in the Columns menu (and the details show them); a phone's card names both.
        wide_hidden(last_used, phone),
        wide_hidden(created, phone),
    ]
}

/// `column` as it is, or waiting in the Columns menu on a wide window.
fn wide_hidden(column: Column, phone: bool) -> Column {
    if phone {
        column
    } else {
        column.hidden()
    }
}

/// The columns the table may sort by (the keys of `columns`).
pub const SORTABLE: [&str; 7] = [
    "name",
    "role",
    "prefix",
    "status",
    "expires",
    "last_used",
    "created",
];

/// The role of a token in words: its name ("Not shown" to a person who may not read the roles), except for the built-in role of every signed-in person, whose name ("Signed in") reads like a
/// state in a column of roles; it says who has it (issue #1169).
pub fn role_words(roles: &[Role], id: &str) -> String {
    if id == AUTHENTICATED_ROLE {
        t!("auth-tokens-role-signed-in")
    } else {
        role_called(roles, id)
    }
}

/// What a token sorts by in a column: the words it shows, or the moment itself as a number of microseconds (a fraction of a second or
/// an offset makes the text order differ from the time order, issue #1519; a text that is no moment sorts as text); a token that
/// never expires or was never used sorts as no value.
pub fn sort_key(t: &ApiToken, roles: &[Role], column: &str) -> SortKey {
    let moment = |at: &Option<String>| {
        at.as_deref().map_or(SortKey::Null, |s| {
            parse_rfc3339(s).map_or_else(|| SortKey::text(s), |us| SortKey::Num(us as f64))
        })
    };
    match column {
        "name" => SortKey::text(&t.name),
        "role" => SortKey::text(&role_words(roles, &t.role)),
        "prefix" => SortKey::text(&t.prefix),
        "status" => SortKey::text(&t.status),
        "expires" => moment(&t.expires),
        "last_used" => moment(&t.last_used),
        _ => moment(&Some(t.created.clone())),
    }
}

/// A moment as the reader's format, or "Never" (in the language of the admin).
fn moment_full(at: &Option<String>) -> String {
    at.as_deref()
        .map(|s| dates::full(s).unwrap_or_else(|| s.to_string()))
        .unwrap_or_else(|| t!("common-never").to_string())
}

/// A moment in its two halves for a cell (the day, the clock with its zone), or "Never".
fn moment_halves(at: &Option<String>) -> (String, String) {
    at.as_deref()
        .and_then(|s| dates::time_halves(s, &env()))
        .unwrap_or_else(|| (moment(at), String::new()))
}

/// A moment of the details set apart from the words around it (issue #1938); "Never" stays plain.
fn apart(at: &Option<String>, text: String) -> String {
    if at.is_some() {
        isolate(&text)
    } else {
        text
    }
}

fn moment(at: &Option<String>) -> String {
    at.as_deref()
        .map(|s| dates::time(s, &env()).unwrap_or_else(|| s.to_string()))
        .unwrap_or_else(|| t!("common-never").to_string())
}

/// The end of a token in its two halves for a cell: seconds show when it has them, the fraction only in the details and the tooltip (issue #1519); "Never" when it does not expire.
fn end_halves(at: &Option<String>) -> (String, String) {
    at.as_deref()
        .and_then(|s| dates::exact_halves(s, &env(), false))
        .unwrap_or_else(|| (moment(at), String::new()))
}

/// The last four characters of the token's visible start, without the fixed `hla_` lead, to tell two tokens apart.
fn masked_tail(prefix: &str) -> String {
    let id = prefix.strip_prefix("hla_").unwrap_or(prefix);
    let n = id.chars().count();
    id.chars().skip(n.saturating_sub(4)).collect()
}

/// A masked token with its short ending: the secret itself is shown once, when it is made (a raw key read as a broken value).
fn masked(prefix: &str) -> String {
    t!("auth-tokens-masked", tail = masked_tail(prefix))
}

fn row(t: &ApiToken, roles: &[Role]) -> Row {
    let (name, status) = (t.name.clone(), t.status.clone());
    let role = role_words(roles, &t.role);
    let prefix = masked(&t.prefix);
    let created = Some(t.created.clone());
    // The details give the exact end with its time, seconds and zone, as Last used and Created give theirs: a touch screen has no tooltip (issue #1519).
    let (ends_day, ends_clock) = end_halves(&t.expires);
    let ends = t
        .expires
        .as_deref()
        .and_then(|s| dates::exact_moment(s, &env()))
        .unwrap_or_else(|| moment(&t.expires));
    let ends = apart(&t.expires, ends);
    let (used, made) = (
        apart(&t.last_used, moment(&t.last_used)),
        apart(&created, moment(&created)),
    );
    let shown = (name.clone(), role.clone(), prefix.clone());
    let ((used_day, used_clock), (made_day, made_clock)) =
        (moment_halves(&t.last_used), moment_halves(&created));
    Row {
        id: t.id.clone(),
        cells: vec![
            // A name longer than its column goes on on the next line, never cut (issue #1033). The words read in the
            // direction of their own script, and every line starts where the column does.
            rsx! { span { class: "note-wrap", style: "font-weight:500", bdi { "{shown.0}" } } },
            // A role longer than its column does the same.
            rsx! { span { class: "note-wrap", "{shown.1}" } },
            rsx! { span { class: "dimmed one-line", "{shown.2}" } },
            rsx! { StatusBadge { code: status.clone() } },
            rsx! { MomentText { first: ends_day, second: ends_clock } },
            // A moment reads as every list writes one, on one line: the day, the time and the zone (review 2 of issue #109).
            rsx! { MomentText { first: used_day, second: used_clock } },
            rsx! { MomentText { first: made_day, second: made_clock } },
        ],
        text: vec![
            name.clone(),
            role.clone(),
            prefix.clone(),
            label_of(&status).text,
            moment_full(&t.expires),
            moment_full(&t.last_used),
            moment_full(&created),
        ],
        title: name,
        shown: vec![],
        details: vec![
            (t!("common-role"), role),
            (t!("auth-tokens-token"), prefix),
            (t!("common-status"), status),
            (t!("auth-tokens-last-day"), ends),
            (t!("auth-tokens-last-used"), used),
            (t!("common-created"), made),
        ],
        open: None,
        changes: vec![],
    }
}

pub fn rows(tokens: &[ApiToken], roles: &[Role]) -> Vec<Row> {
    tokens.iter().map(|t| row(t, roles)).collect()
}

/// The ids of the tokens that can still be revoked, from a selection.
pub fn revocable(tokens: &[ApiToken], ids: &[String]) -> Vec<String> {
    tokens
        .iter()
        .filter(|t| t.status != "revoked")
        .filter(|t| ids.contains(&t.id))
        .map(|t| t.id.clone())
        .collect()
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
