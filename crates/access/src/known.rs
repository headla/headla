//! What a refused write says of the fields (issue #1428; OWASP ASVS 5.0 V8.2.3): it names only those the caller may read or write. A value
//! that Headla fills in or that nobody sent can be refused too (a needed field that was left out, a default, a preset, a formula or a
//! rule), and its field may be hidden from the caller. The answer then says in general words that something is not valid, and the server
//! log is told which field. A write of values that were saved earlier names less: only what the caller may read (issue #1524).

use crate::columns::{allowed_columns, covers};
use crate::enforcer::Access;
use headla_core::*;

const NOT_VALID: &str =
    "This item can't be saved: a value that your role may not see is missing or not valid. Ask an administrator.";
const TAKEN: &str =
    "This item can't be saved: a value that your role may not see is taken. Ask an administrator.";
const NO_ITEM: &str =
    "This item can't be saved: a value that your role may not see is a link to nothing. Ask an administrator.";
const NOT_THERE: &str =
    "This item can't be saved: a saved value belongs to a field that was changed or deleted since. Ask an administrator.";

/// Does `message` have the word `field`? (A message that lists the fields of a pair has no field error for each.)
fn has_word(message: &str, field: &str) -> bool {
    message
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .any(|word| word == field)
}

/// The refusal `refused` of a write of an item of `c`, as `caller` is told it: the errors of fields the caller may not know of are left out,
/// and when no other is left, one general message takes their place. The log gets the hidden fields and the reason of each, never a value.
pub fn only_known(access: &Access, c: &Collection, caller: &Caller, refused: ApiError) -> ApiError {
    let may =
        |privilege: &str, field: &str| covers(access, caller, (&c.collection, privilege), field);
    let known = |field: &str| {
        may(privileges::SELECT, field)
            || may(privileges::INSERT, field)
            || may(privileges::UPDATE, field)
    };
    match without_hidden(c, known, &refused) {
        Some((shown, reason)) => ApiError::Unseen {
            shown: Box::new(shown),
            reason,
            gone: false,
        },
        None => refused,
    }
}

/// What came of a write of values the caller did not send (a version, a draft or a scheduled change, saved earlier and maybe by somebody
/// else), told as [`only_known`] tells it. A refusal can say the value (the key of a link), so a field the caller may write and not read
/// is left out too. The payload is not the caller's, so what is wrong with it is said in general words, to an administrator too: a field that
/// was deleted since is shown to nobody ([`deleted_field`]), and only the log gets its name and that no right was refused.
pub fn only_seen<T>(
    access: &Access,
    c: &Collection,
    caller: &Caller,
    done: ApiResult<T>,
) -> ApiResult<T> {
    let known = |field: &str| covers(access, caller, (&c.collection, privileges::SELECT), field);
    done.or_else(|refused| {
        let (refused, before) = match refused {
            ApiError::Unseen { shown, reason, .. } => (*shown, Some(reason)),
            ApiError::InvalidPayload(why) => {
                return ApiError::gone(deleted_field(access, c, caller), why)
            }
            refused => (refused, None),
        };
        match (without_hidden(c, known, &refused), before) {
            (Some((shown, reason)), None) => ApiError::unseen(shown, reason),
            (Some((shown, reason)), Some(before)) => {
                ApiError::unseen(shown, format!("{before} {reason}"))
            }
            (None, Some(before)) => ApiError::unseen(refused, before),
            (None, None) => Err(refused),
        }
    })
}

/// What `caller` is told of a saved field that was deleted since. A field can be hidden from who may neither read nor write every field: they
/// get the answer of a saved field that is hidden from them, so that it does not tell them which of the two it was.
fn deleted_field(access: &Access, c: &Collection, caller: &Caller) -> ApiError {
    let every = |privilege: &str| {
        access.can(caller, &c.collection, privilege)
            && allowed_columns(access, caller, &c.collection, privilege).is_none()
    };
    if every(privileges::SELECT) || every(privileges::UPDATE) {
        ApiError::invalid_payload(NOT_THERE)
    } else {
        ApiError::Forbidden
    }
}

/// The fields of `c` that `message` has as words.
fn worded<'a>(c: &'a Collection, message: &'a str) -> impl Iterator<Item = &'a str> {
    let fields = c.fields.iter().map(|f| f.field.as_str());
    fields.filter(move |f| has_word(message, f))
}

/// The fields that what is shown of `refused`, the refusal of a write of an item of `c`, speaks of. They are kept beside a message that
/// others read later (the reason of a failed schedule, issue #1568), so that it is shown only to who may read them all.
pub fn fields_named(c: &Collection, refused: &ApiError) -> Vec<String> {
    match refused {
        ApiError::Unseen { shown, .. } => fields_named(c, shown),
        ApiError::NotUnique(m) | ApiError::InvalidForeignKey(m) => {
            worded(c, m).map(String::from).collect()
        }
        other => {
            let named = other.field_errors().into_iter().map(|e| e.field);
            let named: Vec<String> = named.collect();
            if !named.is_empty() {
                return named;
            }
            // A refused column has no field error: its message has the field in quotes.
            let message = other.public_message();
            let fields = c.fields.iter().map(|f| f.field.clone());
            fields
                .filter(|f| message.contains(&format!("\"{f}\"")))
                .collect()
        }
    }
}

/// What is shown of `refused` when it speaks of fields that are not `known`, and the reason for the log. None when it speaks of none.
fn without_hidden(
    c: &Collection,
    known: impl Fn(&str) -> bool,
    refused: &ApiError,
) -> Option<(ApiError, String)> {
    let (told, kept): (Vec<_>, Vec<_>) = refused
        .field_errors()
        .into_iter()
        .partition(|e| known(&e.field));
    let mut hidden: Vec<String> = kept
        .iter()
        .map(|e| format!("\"{}\" ({})", e.field, e.code))
        .collect();
    if let ApiError::NotUnique(m) | ApiError::InvalidForeignKey(m) = refused {
        let named = worded(c, m).filter(|f| !known(f));
        hidden.extend(named.map(|f| format!("\"{f}\"")));
    }
    if hidden.is_empty() {
        return None;
    }
    let shown = match refused {
        ApiError::NotUnique(_) | ApiError::Duplicate(_) => ApiError::not_unique(TAKEN),
        ApiError::InvalidForeignKey(_) | ApiError::UnknownReference(_) => {
            ApiError::InvalidForeignKey(NO_ITEM.into())
        }
        _ if told.is_empty() => ApiError::failed_validation(NOT_VALID),
        _ => ApiError::Invalid(told),
    };
    let reason = format!(
        "Not valid in \"{}\", in fields hidden from the caller: {}.",
        c.collection,
        hidden.join(", ")
    );
    Some((shown, reason))
}

#[cfg(test)]
#[path = "known_tests.rs"]
mod tests;
