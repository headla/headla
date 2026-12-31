//! How much work the search for the cause of an error may do (issue #1300). It works parts of a formula out again with samples, over a
//! hundred times for each part that fails, and every try copies the values it reads: with a large text or list that would make one
//! write cost far more than its formula. So the search has a fixed number of bytes to read, and gives up when they are used.

use super::parts::children;
use cel::common::ast::Expr;
use cel::{Context, IdedExpr, Value};
use std::cell::Cell;

/// The bytes one search may read, in all its tries together.
const MOST: usize = 4 * 1024 * 1024;
/// What a try costs beside the values it reads, so that small values have a limit too (about 16,000 tries).
const EACH: usize = 256;

/// The bytes a search has left.
pub(super) struct Effort(Cell<usize>);

impl Effort {
    pub(super) fn new() -> Self {
        Effort(Cell::new(MOST))
    }

    /// Pay for a try that reads `bytes`; false when the search has too little left, and from then on for every try.
    pub(super) fn pays(&self, bytes: usize) -> bool {
        let left = self.0.get().checked_sub(bytes.saturating_add(EACH));
        self.0.set(left.unwrap_or(0));
        left.is_some()
    }
}

/// The bytes that working `part` out reads: the value of each field, as often as the part names it.
pub(super) fn read_by(part: &IdedExpr, ctx: &Context) -> usize {
    match &part.expr {
        Expr::Ident(_) => Value::resolve(part, ctx).map_or(0, |value| size(&value)),
        _ => children(part).into_iter().map(|c| read_by(c, ctx)).sum(),
    }
}

/// The bytes of a value: those of its texts, and the place each member of a list takes.
pub(super) fn size(value: &Value) -> usize {
    match value {
        Value::String(text) => text.len(),
        Value::List(list) => list.iter().map(|m| size_of::<Value>() + size(m)).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    //! Closest test: `cause_tests::an_error_in_a_formula_with_a_large_value_is_looked_for_only_so_long`. It shows that a formula stops
    //! being looked into, not at which byte, nor what counts.

    use super::*;
    use std::sync::Arc;

    fn text(bytes: usize) -> Value {
        Value::String(Arc::new("x".repeat(bytes)))
    }

    #[test]
    fn a_search_ends_when_its_bytes_are_used_and_stays_ended() {
        let effort = Effort::new();
        assert!(effort.pays(MOST - 2 * EACH));
        assert!(effort.pays(0), "the last try fits exactly");
        assert!(!effort.pays(0));
        let effort = Effort::new();
        assert!(!effort.pays(MOST - EACH + 1));
        assert!(!effort.pays(0), "a try that is too large ends the search");
        assert!(!Effort::new().pays(usize::MAX));
        // The tries of a formula with small values have a limit as well.
        let effort = Effort::new();
        assert_eq!((0..20_000).filter(|_| effort.pays(0)).count(), 16_384);
    }

    #[test]
    fn a_list_counts_its_members_and_what_is_in_them() {
        let place = size_of::<Value>();
        assert_eq!(size(&text(7)), 7);
        assert_eq!(size(&Value::Float(1.0)), 0);
        let list = Value::List(Arc::new(vec![text(5), Value::Null]));
        assert_eq!(size(&list), 5 + 2 * place);
    }

    #[test]
    fn a_field_counts_as_often_as_the_part_names_it() -> Result<(), String> {
        let mut ctx = Context::default();
        ctx.add_variable_from_value("t", text(10));
        ctx.add_variable_from_value("u", text(3));
        let program = cel::Program::compile("t + u == t ? [t, 'word'] : {'x': u.size()}")
            .map_err(|e| e.to_string())?;
        assert_eq!(read_by(program.expression(), &ctx), 36);
        Ok(())
    }
}
