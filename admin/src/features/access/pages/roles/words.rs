//! What a choice of the side panel says in words (issue #106): the short note under "Some" in the Access table ("own items", "chosen fields",
//! "by rule"; one pattern, each naming the limit) and the one sentence at the bottom of the panel ("Editors can edit articles
//! where status is not “published”"). Pure logic (the words come from the language files), so it is unit-tested.

use super::level::{asks_fields, asks_items, asks_save, CellDraft, Scope};
use super::preset;
use super::rule;
use crate::i18n::{isolate, isolate_each, t};

/// The note about a scope in the table (nothing for all).
fn scope_note(scope: &Scope) -> Option<String> {
    match scope {
        Scope::All => None,
        Scope::Own(_) => Some(t!("access-note-own")),
        Scope::Rule(rows) => Some(t!("access-note-when", rule = rule::words(rows))),
        Scope::Custom(_) => Some(t!("access-note-custom")),
    }
}

/// The few words under Some in a cell of the table, which always fit (the whole note is the tooltip of the cell and the panel says it all):
/// the items first ("own items", "by rule", "custom rule"), else the fields ("chosen fields"), else what they save ("checked saves"); the count of what is filled in follows it.
pub fn short_note(d: &CellDraft) -> String {
    let p = d.privilege.as_str();
    let items = asks_items(p)
        .then_some(&d.items)
        .and_then(|scope| match scope {
            Scope::All => None,
            Scope::Own(_) => Some(t!("access-note-short-own")),
            Scope::Rule(_) => Some(t!("access-note-short-rule")),
            Scope::Custom(_) => Some(t!("access-note-custom")),
        });
    let fields = d
        .fields
        .as_ref()
        .filter(|_| asks_fields(p))
        .map(|_| t!("access-note-short-fields"));
    let limits = (asks_save(p) && d.save != Scope::All).then(|| t!("access-note-short-checked"));
    let limit = items.or(fields).or(limits);
    // What is filled in is counted beside the other limit, so a cell that has both says both.
    match (limit, fills(d)) {
        (Some(limit), Some(fills)) => format!("{limit} · {fills}"),
        (limit, fills) => limit.or(fills).unwrap_or_else(|| t!("access-note-custom")),
    }
}

/// "2 filled in" when the cell fills fields in; nothing for a cell that has no such block.
fn fills(d: &CellDraft) -> Option<String> {
    let rows = preset::asks_fill_in(&d.privilege, &d.collection).then_some(d.presets.len())?;
    (rows > 0).then(|| t!("access-note-fills", n = rows))
}

/// The short note under Some: which items, how many fields and whether what is saved is limited.
pub fn note(d: &CellDraft) -> String {
    let p = d.privilege.as_str();
    let mut parts = vec![];
    if asks_items(p) {
        parts.extend(scope_note(&d.items));
    }
    if let Some(list) = d.fields.as_ref().filter(|_| asks_fields(p)) {
        parts.push(match list.len() {
            1 => t!("access-note-field"),
            n => t!("access-note-fields", n = n),
        });
    }
    if asks_save(p) && d.save != Scope::All {
        parts.push(t!("access-note-limits"));
    }
    parts.extend(fills(d));
    if parts.is_empty() {
        t!("access-note-custom")
    } else {
        parts.join(" · ")
    }
}

/// What the sentence says while a rule has a row without a value: to pick one, naming the field by its label ("Pick a status to finish
/// this rule."), so the sentence never has a placeholder in it. None when every rule of the choice is finished.
pub fn unfinished(d: &CellDraft, label: &dyn Fn(&str) -> String) -> Option<String> {
    let p = d.privilege.as_str();
    [(asks_items(p), &d.items), (asks_save(p), &d.save)]
        .into_iter()
        .filter(|(asked, _)| *asked)
        .find_map(|(_, scope)| match scope {
            Scope::Rule(rows) => rule::missing(rows).map(|c| {
                t!(
                    "access-summary-pick",
                    field = isolate(&label(&c.field).to_lowercase())
                )
            }),
            // An owner that is not chosen yet (issue #245): Done waits for the person to pick the field.
            Scope::Own(field) if field.trim().is_empty() => {
                Some(t!("access-panel-choose-owner-field"))
            }
            _ => None,
        })
        .or_else(|| {
            let (open, problem) = preset::asks_fill_in(p, &d.collection)
                .then(|| preset::open(&d.presets))
                .flatten()?;
            Some(match problem {
                preset::Problem::Missing => {
                    t!(
                        "access-fill-in-pick",
                        field = isolate(&label(open).to_lowercase())
                    )
                }
                preset::Problem::Json(e) => {
                    t!(
                        "access-roles-isn-t-valid-json",
                        label = isolate(&label(open)),
                        e = isolate(&e)
                    )
                }
            })
        })
}

/// The word for a privilege in a sentence: see, add, edit, delete.
pub fn verb(privilege: &str) -> String {
    match privilege {
        "select" => t!("access-verb-select"),
        "insert" => t!("access-verb-insert"),
        "update" => t!("access-verb-update"),
        _ => t!("access-verb-delete"),
    }
}

/// The part of the sentence about which items (an add has no items to name). `owner` is the words of the owner field (issue #245).
fn items_part(role: &str, d: &CellDraft, things: &str, owner: &str) -> String {
    if d.privilege == "insert" {
        return t!("access-summary-add", role = role, things = things);
    }
    let verb = verb(&d.privilege);
    match &d.items {
        Scope::All => t!(
            "access-summary-all",
            role = role,
            verb = verb,
            things = things
        ),
        Scope::Own(_) if owner.is_empty() => t!(
            "access-summary-own-unchosen",
            role = role,
            verb = verb,
            things = things
        ),
        Scope::Own(_) => t!(
            "access-summary-owner",
            role = role,
            verb = verb,
            things = things,
            owner = isolate(&owner.to_lowercase())
        ),
        // A rule that has a row without a value is said as a rule, with no placeholder in the sentence; the hint beside the rule says what is missing.
        Scope::Rule(rows) if rule::missing(rows).is_some() => t!(
            "access-summary-rule-open",
            role = role,
            verb = verb,
            things = things
        ),
        Scope::Rule(rows) => t!(
            "access-summary-rule",
            role = role,
            verb = verb,
            things = things,
            rule = rule::words(rows)
        ),
        Scope::Custom(_) => t!(
            "access-summary-custom",
            role = role,
            verb = verb,
            things = things
        ),
    }
}

/// How many fields the sentence names; a longer list is counted, so it never fills a phone (the boxes say which ones).
const NAMED_FIELDS: usize = 6;

/// The one sentence of the choice: who can do what with which items, which fields and what they may save. `owner` is the words of
/// the owner field the person picked ("" when none is picked yet, issue #245).
pub fn summary(role: &str, things: &str, d: &CellDraft, owner: &str) -> String {
    let p = d.privilege.as_str();
    let mut parts = vec![items_part(role, d, things, owner)];
    if let Some(list) = d.fields.as_ref().filter(|_| asks_fields(p)) {
        parts.push(if list.len() > NAMED_FIELDS {
            t!("access-summary-fields-many", n = list.len())
        } else {
            t!("access-summary-fields", fields = isolate_each(list))
        });
    }
    if asks_save(p) {
        match &d.save {
            Scope::All => {}
            Scope::Own(_) => parts.push(t!("access-summary-save-own")),
            Scope::Rule(rows) => {
                parts.push(t!("access-summary-save-rule", rule = rule::words(rows)))
            }
            Scope::Custom(_) => parts.push(t!("access-summary-save-custom")),
        }
    }
    if preset::asks_fill_in(p, &d.collection) && !d.presets.is_empty() {
        let names: Vec<&str> = d.presets.iter().map(|r| r.field.as_str()).collect();
        parts.push(if names.len() > NAMED_FIELDS {
            t!("access-summary-fills-many", n = names.len())
        } else {
            t!("access-summary-fills", fields = isolate_each(&names))
        });
    }
    format!("{}.", parts.join(", "))
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
