//! "In plain words" (issue #106): what a role may do, one sentence for each collection it has anything to say about, worked out from its
//! grants and row policies, so a person reads the result of the Access table instead of working it out. Each sentence starts with who it
//! is about ("Editors can ..."). A role that may do all four things with a collection "can do everything with" it; otherwise the actions
//! are listed in one sentence, those that reach the same items together ("can see and edit all site settings"); an action with a limit
//! says the limit ("can see articles where status is “published”"). Pure logic (the words come from the language files).

use super::level::{
    asks_fields, asks_items, asks_save, draft_of, level_of, no_longer_applies, policies_of,
    scope_of, CellDraft, Level, Scope, PRIVILEGES,
};
use super::rule::{self, Names};
use super::words::verb;
use crate::i18n::{isolate, t};
use headla_wire::access::{Grant, Policy, Role};

/// How far an allowed privilege reaches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reach {
    All,
    Own,
    Some,
}

/// How far the allow of one cell reaches: the items they own when the row policy says so, some when anything limits it.
fn reach(level: Level, policies: &[Policy], role: &str, resource: &str, privilege: &str) -> Reach {
    let own = asks_items(privilege)
        && policies_of(policies, role, resource, privilege)
            .iter()
            .any(|p| matches!(scope_of(&p.using), Scope::Own(_)));
    match level {
        Level::All => Reach::All,
        _ if own => Reach::Own,
        _ => Reach::Some,
    }
}

/// "a, b and c" (`last` is the word between the last two).
pub(super) fn join(parts: &[String], or: bool) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] if or => t!("access-plain-or", list = rest.join(", "), last = last),
        [rest @ .., last] => t!("access-plain-and", list = rest.join(", "), last = last),
    }
}

/// What the limit of one action is, in words: "see articles where status is “published”", "see only some fields of articles".
fn limited(d: &CellDraft, things: &str, names: Names) -> String {
    let verb = verb(&d.privilege);
    // The rule that limits an action is the one for its items, or, for an add (which has no items), the one for what it saves.
    let scope = if asks_items(&d.privilege) {
        &d.items
    } else {
        &d.save
    };
    match scope {
        Scope::Rule(rows) if rule::missing(rows).is_none() => t!(
            "access-plain-where",
            verb = verb,
            things = things,
            rule = rule::words_by(rows, names)
        ),
        Scope::Custom(_) => t!("access-plain-custom", verb = verb, things = things),
        _ if asks_fields(&d.privilege) && d.fields.is_some() => {
            t!("access-plain-fields", verb = verb, things = things)
        }
        _ if asks_save(&d.privilege) => t!("access-plain-checked", verb = verb, things = things),
        _ => t!("access-plain-custom", verb = verb, things = things),
    }
}

/// What the actions of one reach are, in words: "see and edit all site settings".
fn group(reach: Reach, privileges: &[&str], things: &str) -> String {
    let verbs = join(
        &privileges.iter().map(|p| verb(p)).collect::<Vec<_>>(),
        false,
    );
    match (reach, privileges) {
        (Reach::All, ["insert"]) => t!("access-plain-add", things = things),
        (Reach::All, _) => t!("access-plain-all", verbs = verbs, things = things),
        (Reach::Own, _) => t!("access-plain-own", verbs = verbs, things = things),
        (Reach::Some, _) => t!("access-plain-custom", verb = verbs, things = things),
    }
}

/// The phrases about what the role may do with one collection, in the order of the Access table (See, Add, Edit, Delete): a phrase stands
/// where its first action does. A limited action says its own limit; the others that reach the same items are one phrase.
fn allowed(
    (role, id, things): (&str, &str, &str),
    levels: &[(&str, Level)],
    (grants, policies): (&[Grant], &[Policy]),
    name: &Labels,
) -> Vec<String> {
    let at = |p: &str| PRIVILEGES.iter().position(|x| *x == p).unwrap_or(0);
    let limit = |p: &str| {
        let draft = draft_of(grants, policies, role, id, p);
        limited(&draft, things, &|field, value| name(id, field, value))
    };
    let mut phrases: Vec<(usize, String)> = vec![];
    for r in [Reach::All, Reach::Own, Reach::Some] {
        let same: Vec<&str> = levels
            .iter()
            .filter(|(p, l)| {
                matches!(l, Level::All | Level::Some) && reach(*l, policies, role, id, p) == r
            })
            .map(|(p, _)| *p)
            .collect();
        match same.first() {
            Some(_) if r == Reach::Some => phrases.extend(same.iter().map(|p| (at(p), limit(p)))),
            Some(first) => phrases.push((at(first), group(r, &same, things))),
            None => {}
        }
    }
    phrases.sort_by_key(|(at, _)| *at);
    phrases.into_iter().map(|(_, phrase)| phrase).collect()
}

/// The sentence about one collection; None when the role has nothing to say about it.
fn line(
    (role, id, things): (&str, &str, &str),
    who: &str,
    grants: &[Grant],
    policies: &[Policy],
    name: &Labels,
) -> Option<String> {
    let levels: Vec<(&str, Level)> = PRIVILEGES
        .iter()
        .map(|p| (*p, level_of(grants, policies, role, id, p)))
        .collect();
    let allowed = allowed((role, id, things), &levels, (grants, policies), name);
    let blocked: Vec<String> = levels
        .iter()
        // A deny stored on the public role before issue #576 no longer applies, so it is not said.
        .filter(|(_, l)| *l == Level::Blocked && !no_longer_applies(*l, role))
        .map(|(p, _)| verb(p))
        .collect();
    let (what, verbs) = (join(&allowed, false), join(&blocked, true));
    let said = match (allowed.is_empty(), blocked.is_empty()) {
        (true, true) => return None,
        (false, true) => t!("access-plain-can", what = what),
        (true, false) => t!("access-plain-never", verbs = verbs, things = things),
        (false, false) => t!("access-plain-can-but", what = what, verbs = verbs),
    };
    Some(subject_line(who, &said))
}

/// "Editors can edit articles": who, then what they may do (a role that may only be held back says "Editors never ...").
fn subject_line(who: &str, what: &str) -> String {
    format!("{who} {what}")
}

/// Can the role do all four things with the collection?
fn everything(role: &str, id: &str, grants: &[Grant], policies: &[Policy]) -> bool {
    PRIVILEGES
        .iter()
        .all(|p| level_of(grants, policies, role, id, p) == Level::All)
}

/// The words of a field or one of its values in a collection: (collection, field, value).
pub type Labels<'a> = dyn Fn(&str, &str, Option<&str>) -> String + 'a;

/// The lines about what a role may do, with the keys of the fields as they are (see `lines_by`).
#[cfg(test)]
pub fn lines(
    who: (&str, &str),
    grants: &[Grant],
    policies: &[Policy],
    resources: &[(String, String)],
) -> Vec<String> {
    lines_by(who, grants, policies, resources, &|_, field, value| {
        value.unwrap_or(field).to_string()
    })
}

/// The lines about what a role may do: one for all the collections it may do everything with ("Editors can do everything with articles,
/// authors and files"), then one for each other collection it has anything to say about. A limit names its field and value by the
/// words `name` gives (the label of the field, the text of the choice).
pub fn lines_by(
    (role, who): (&str, &str),
    grants: &[Grant],
    policies: &[Policy],
    resources: &[(String, String)],
    name: &Labels,
) -> Vec<String> {
    let all: Vec<String> = resources
        .iter()
        .filter(|(id, _)| everything(role, id, grants, policies))
        .map(|(_, title)| isolate(&title.to_lowercase()))
        .collect();
    let mut out = vec![];
    if !all.is_empty() {
        let what = t!("access-plain-everything", things = join(&all, false));
        out.push(subject_line(who, &t!("access-plain-can", what = what)));
    }
    out.extend(
        resources
            .iter()
            .filter(|(id, _)| !everything(role, id, grants, policies))
            .filter_map(|(id, title)| {
                line(
                    (role, id, &isolate(&title.to_lowercase())),
                    who,
                    grants,
                    policies,
                    name,
                )
            }),
    );
    out
}

/// The sentence above the lines, for a role that has none: a superuser, or a role that has nothing yet. None when lines follow.
pub fn heading(role: &Role, who: &str, any: bool) -> Option<String> {
    if role.is_superuser {
        Some(t!("access-plain-superuser", role = who))
    } else if any {
        None
    } else {
        Some(t!("access-plain-nothing", role = who))
    }
}

/// The line that names the bases and access policies whose levels are counted in the sentences; None when none sets any.
pub fn base_line(bases: &[String]) -> Option<String> {
    let named: Vec<String> = bases.iter().map(|b| isolate(b)).collect();
    (!bases.is_empty()).then(|| t!("access-plain-base", base = join(&named, false)))
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
