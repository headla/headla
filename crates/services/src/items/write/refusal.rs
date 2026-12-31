//! A write that a row policy refuses, said so that it fits the caller. A person whose role may only save articles of its own, and saves one
//! with no author, is told that the Author is needed (issue #317). Every other refusal by a row policy is a 403, never a field to send
//! (issue #578): a person is told that the item is not theirs, an API token that it is no person (a rule about the signed-in person never
//! matches it), and a policy that is not about the person is named by its own name. A visitor gets the ordinary refusal and never the
//! names of the policies, which are the administrator's own text (issue #754). Only the policies in force refused, so only they are said.
//! A write inside a batch (a save with nested items) is refused here too, through the write that failed (issue #734). Permissive
//! policies are joined with OR, so every policy in force refused, and each is said; a change the database refused on its new values
//! (the CHECK) is told apart from an item the caller may not change at all (the USING), issue #799.

use headla_access::Access;
use headla_core::error::reason;
use headla_core::items::{told, told_names};
use headla_core::model::aliases::Use;
use headla_core::*;
use serde_json::{Map, Value};

/// `refused` as it is, unless it is a row policy's refusal: then a person who left a field that the policy looks at empty (a new item: a
/// field with no value; a change: a field set to nothing) is told that field is needed, and any other caller what [`by_row_policies`] says.
/// A field the caller may not read is skipped, so a refusal never tells that it is there (issue #1460).
pub(super) fn at_the_field(
    a: &Access,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
    obj: &Map<String, Value>,
    refused: ApiError,
) -> ApiError {
    if !matches!(refused, ApiError::ForbiddenBecause(_)) {
        return refused;
    }
    let empty = |field: &str| match privilege {
        "insert" => obj.get(field).is_none_or(Value::is_null),
        _ => obj.get(field).is_some_and(Value::is_null),
    };
    let reads = |field: &str| a.may_name(caller, Use::Read, &c.collection, Some(field));
    let looked_at = policies(a, c, caller, privilege)
        .into_iter()
        .filter_map(|p| p.check_expr.as_ref().and_then(Value::as_object))
        .flat_map(Map::keys)
        .filter_map(|key| c.field(key))
        .find(|f| empty(&f.field) && reads(&f.field));
    match looked_at {
        Some(f) if caller.kind() == CallerKind::Person => ApiError::field_because(
            f.field.as_str(),
            format!(
                "{} is needed: your role can only save {} that are yours.",
                told(&f.title()),
                told(&c.title().to_lowercase())
            ),
            reason::INVALID_VALUE,
        ),
        _ => said(a, c, caller, privilege, Stage::of_refused_values(privilege)),
    }
}

/// The values a write of a batch sends, as [`at_the_field`] reads a payload: a value is itself, and a column the server or an earlier
/// write of the batch fills is not empty.
pub(super) fn sent(w: &Write) -> Map<String, Value> {
    let filled = w
        .refs
        .iter()
        .map(|(f, _)| (f.field.clone(), Value::Bool(true)));
    // A new item with rules has no row yet: the one it was refused with is worked out again, with stand-ins for the keys of the batch.
    let worked_out = match (&w.recalc, &w.change) {
        (Some(recalc), Change::Insert(_)) => recalc.row(None, &w.row).ok(),
        _ => None,
    };
    let row = worked_out.as_ref().unwrap_or(&w.row);
    let row = row.iter().map(|(f, v)| match v {
        ColumnValue::Value(v) => (f.field.clone(), Value::clone(v)),
        _ => (f.field.clone(), Value::Bool(true)),
    });
    let sent = w.recalc.iter().flat_map(|r| r.sent().to_map());
    sent.chain(row).chain(filled).collect()
}

/// What a caller is told when the row policies of its roles keep it from `privilege` on an item of `c` that it may read.
/// The change reached no row: the USING of every policy left the item out.
pub(super) fn by_row_policies(
    a: &Access,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
) -> ApiError {
    said(a, c, caller, privilege, Stage::Item)
}

/// The refusal of `privilege` on an item of `c` at `stage`.
fn said(a: &Access, c: &Collection, caller: &Caller, privilege: &str, stage: Stage) -> ApiError {
    let what = told(&c.title().to_lowercase());
    let doing = Doing {
        verb: verb(privilege),
        what: &what,
        stage,
    };
    refusal(caller.kind(), &doing, &policies(a, c, caller, privilege))
}

/// The row policies on `c` for `privilege` that refused the caller: those in force whose grants the caller holds: its own roles', those of
/// the roles these are based on (issue #1128), those of the access policies attached to any of them (issue #1327) and the public role's (issues #576, #754).
fn policies<'a>(
    a: &'a Access,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
) -> Vec<&'a RowPolicy> {
    a.snap
        .row_policies
        .iter()
        .filter(|p| p.collection == c.collection && p.privilege == privilege)
        .filter(|p| caller.holds_grants_of(&p.role_id, privilege))
        .filter(|p| p.is_in_force(&a.snap.grants))
        .collect()
}

/// What was refused: the verb of the privilege and the items, as a sentence says them, and what of the write the policies refused.
struct Doing<'a> {
    verb: &'a str,
    what: &'a str,
    stage: Stage,
}

/// What of a write the row policies refused.
#[derive(Clone, Copy)]
enum Stage {
    /// The item itself: a change or removal reached no row (the USING), or a new item was refused.
    Item,
    /// The new values of an item the caller may change (the CHECK of an update).
    NewValues,
}

impl Stage {
    /// What the database refused when it rejected the values of a write of `privilege`: the new values of a change, or a new item.
    fn of_refused_values(privilege: &str) -> Self {
        if privilege == privileges::UPDATE {
            Stage::NewValues
        } else {
            Stage::Item
        }
    }
}

/// The verb of `privilege` from the registry of privileges; a word that is no privilege is said as it is.
fn verb(privilege: &str) -> &str {
    verb_of(privilege).unwrap_or(privilege)
}

/// How every refusal by the row policies begins.
const REFUSED: &str = "Not allowed by the row policies";

/// Does `message`, the message of a refusal, say the name of a row policy? It is asked of a reason that was kept too (a failed scheduled
/// change, issue #1639), which may be cut off at its end: [`names`] writes each name in quotes, and nothing else in these refusals has them but a
/// title of a collection that has them itself, which is then taken for a name.
pub(in crate::items) fn names_a_policy(message: &str) -> bool {
    message.starts_with(REFUSED) && message.contains('"')
}

/// The refusal for a kind of caller held back by `rules` (pure, so each kind is tested here).
fn refusal(kind: CallerKind, doing: &Doing, rules: &[&RowPolicy]) -> ApiError {
    let Doing { verb, what, stage } = doing;
    let (about, others): (Vec<&RowPolicy>, Vec<&RowPolicy>) = rules
        .iter()
        .partition(|p| p.is_about_the_signed_in_person());
    let or_others = or_allowed_by(&others);
    let message = match (kind, about.is_empty()) {
        (CallerKind::Anonymous, _) => return ApiError::forbidden(),
        (CallerKind::Token, false) => format!(
            "{REFUSED}: this token's role may {verb} only {what} of the signed-in person{or_others}, and an API \
             token is no person. Sign in to {verb} your own {what}."
        ),
        (CallerKind::Person, false) => match stage {
            Stage::Item => format!(
                "{REFUSED}: your role may {verb} only {what} that are yours{or_others}."
            ),
            Stage::NewValues => format!(
                "{REFUSED}: your role may {verb} {what} only in a way that keeps them yours{or_others}."
            ),
        },
        (CallerKind::Internal, _) => format!("{REFUSED}."),
        _ if rules.is_empty() => format!("{REFUSED}."),
        (kind, _) => {
            let whose = if kind == CallerKind::Token { "this token's role" } else { "your role" };
            format!("{REFUSED} of {whose}: {}.", names(rules))
        }
    };
    ApiError::ForbiddenBecause(message)
}

/// The names of `rules`, each in quotes.
fn names(rules: &[&RowPolicy]) -> String {
    let names: Vec<&str> = rules.iter().map(|p| p.name.as_str()).collect();
    told_names(&names)
}

/// The rest of a sentence about the signed-in person that names the other policies that refused too (issue #799).
fn or_allowed_by(others: &[&RowPolicy]) -> String {
    match others {
        [] => String::new(),
        [one] => format!(" or that its row policy {} allows", names(&[one])),
        many => format!(" or that one of its row policies {} allows", names(many)),
    }
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "refusal_ruled_tests.rs"]
mod ruled_tests;
