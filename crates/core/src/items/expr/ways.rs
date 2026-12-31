//! The ways through a formula: which part gives the answer when a field picks it (issue #1828). `flag == name ? 0 : 'x'` has two, `0`
//! and `'x'`. Samples show the kind of a way only when one of them takes it, so each way is written out as a formula of its own.

use super::parts::{children, choice, replace_children};
use cel::IdedExpr;

/// The most ways a formula is tried with; every choice beside another one doubles them.
const MOST: usize = 16;

/// The formula once for each way the values of these `fields` can pick through it, with no such choice left; None when there are too
/// many.
pub(super) fn ways(formula: &IdedExpr, fields: &[&str]) -> Option<Vec<IdedExpr>> {
    let mut found = vec![formula.clone()];
    // Each round writes out one choice of every way that has one, so there are too many ways when the rounds run out.
    for _ in 0..MOST {
        if found.iter().all(|way| split(way, fields).is_none()) {
            return Some(found);
        }
        let next = found.into_iter();
        found = next
            .flat_map(|way| split(&way, fields).unwrap_or_else(|| vec![way]))
            .collect();
        if found.len() > MOST {
            break;
        }
    }
    None
}

/// The formula with each value of its first, outermost choice in place of that choice; None when the fields pick nothing in it.
fn split(node: &IdedExpr, fields: &[&str]) -> Option<Vec<IdedExpr>> {
    if let Some((picker, values)) = choice(node) {
        let read = picker.references();
        if fields.iter().any(|f| read.has_variable(f)) {
            return Some(values.into_iter().cloned().collect());
        }
    }
    let parts = children(node);
    let (place, values) = parts
        .iter()
        .enumerate()
        .find_map(|(i, part)| Some((i, split(part, fields)?)))?;
    let with = |value: IdedExpr| {
        let mut parts: Vec<IdedExpr> = parts.iter().map(|part| (*part).clone()).collect();
        parts[place] = value;
        replace_children(node, parts)
    };
    Some(values.into_iter().map(with).collect())
}
