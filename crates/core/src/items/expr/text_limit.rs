//! How much text a formula may work with (issue #1228). A step that makes a text (`concat`, `+`, `upper` and `lower`) is refused before
//! its text exists, and a formula that names long texts too often is refused before it runs, since each call copies the values it gets.

use super::parts::children_mut;
use super::{ExprError, MAX_RESULT_BYTES};
use cel::common::ast::{operators, Expr};
use cel::extractors::Arguments;
use cel::{ExecutionError, IdedExpr, Value as Cel};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::{Display, Write};
use std::sync::Arc;

/// The most a formula may read, in bytes: the value of each field, as often as the formula names it. A text in one request has at most
/// 10 MB, so a formula that only measures or compares a long text once still works.
pub const MAX_READ_BYTES: usize = 16 * 1024 * 1024;

/// What a member of a list counts beside its text. A fixed number, so the server and the admin refuse the same formula.
pub(super) const MEMBER_BYTES: usize = 32;

/// The function that answers `+`. The space keeps a formula from calling it by its name.
pub(super) const JOIN: &str = "join +";

/// The refusal of a formula that works with too much text, the same for a step and for the input.
pub(super) fn sentence() -> String {
    format!(
        "The formula works with too much text: a step may give at most {MAX_RESULT_BYTES} bytes, and the fields it reads at most \
         {MAX_READ_BYTES} bytes in all."
    )
}

/// May a step give a text made of parts with these lengths? Every function that makes a new text asks this first.
pub(super) fn step(parts: impl Iterator<Item = usize>) -> Result<(), String> {
    if parts.sum::<usize>() > MAX_RESULT_BYTES {
        return Err(sentence());
    }
    Ok(())
}

/// The bytes an answer may still take. Writing to it keeps nothing, and stops with an error when they are used up.
struct Room(usize);

impl Write for Room {
    fn write_str(&mut self, part: &str) -> std::fmt::Result {
        self.0 = self.0.checked_sub(part.len()).ok_or(std::fmt::Error)?;
        Ok(())
    }
}

/// Is the answer of a formula, written out, within the limit? It is never held as text, and a large one is written only up to the limit.
pub(super) fn fits(answer: &impl Display) -> bool {
    write!(Room(MAX_RESULT_BYTES), "{answer}").is_ok()
}

/// Make every `+` of the formula a call of [`JOIN`], and count how often the formula names each field.
pub(super) fn prepare(node: &mut IdedExpr, mentions: &mut BTreeMap<String, usize>) {
    match &mut node.expr {
        Expr::Ident(name) => {
            // `.name` is the field `name` too.
            let field = name.trim_start_matches('.').to_string();
            *mentions.entry(field).or_default() += 1;
        }
        Expr::Call(call) if call.func_name == operators::ADD => {
            call.func_name = JOIN.to_string();
        }
        _ => {}
    }
    for part in children_mut(node) {
        prepare(part, mentions);
    }
}

/// Refuse the item when the fields that a formula names hold too much for it.
pub(super) fn input(
    mentions: &BTreeMap<String, usize>,
    item: &Map<String, Value>,
) -> Result<(), ExprError> {
    let read = mentions.iter().map(|(field, times)| {
        let bytes = item.get(field).map_or(0, size);
        bytes.saturating_mul(*times)
    });
    if read.fold(0, usize::saturating_add) > MAX_READ_BYTES {
        return Err(ExprError::new(sentence()));
    }
    Ok(())
}

/// The bytes of a value: those of its texts, and the place each member of a list takes.
fn size(value: &Value) -> usize {
    match value {
        Value::String(text) => text.len(),
        Value::Array(list) => list.iter().map(|m| MEMBER_BYTES + size(m)).sum(),
        _ => 0,
    }
}

/// `left + right` as the engine adds them, refused before it builds a text over the limit.
pub(super) fn join(Arguments(parts): Arguments) -> Result<Cel, ExecutionError> {
    let refused = |sentence: String| ExecutionError::function_error(JOIN, sentence);
    match &parts[..] {
        [Cel::String(left), Cel::String(right)] => {
            step([left.len(), right.len()].into_iter()).map_err(refused)?;
            Ok(Cel::String(Arc::new([left.as_str(), right].concat())))
        }
        [Cel::Bytes(left), Cel::Bytes(right)] => {
            step([left.len(), right.len()].into_iter()).map_err(refused)?;
            Ok(Cel::Bytes(Arc::new([&left[..], right].concat())))
        }
        [left, right] => left.clone() + right.clone(),
        other => Err(ExecutionError::invalid_argument_count(2, other.len())),
    }
}
