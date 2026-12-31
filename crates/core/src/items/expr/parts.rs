//! The parts of a formula that has been read: what stands below a node, and which of it decides the rest.

use super::{functions, lex};
use cel::common::ast::{operators, EntryExpr, Expr};
use cel::IdedExpr;

/// The condition and the two branches of a choice.
pub(super) fn ternary(node: &IdedExpr) -> Option<(&IdedExpr, &IdedExpr, &IdedExpr)> {
    match &node.expr {
        Expr::Call(call) if call.func_name == operators::CONDITIONAL => match &call.args[..] {
            [condition, then, otherwise] => Some((condition, then, otherwise)),
            _ => None,
        },
        _ => None,
    }
}

/// Is the node `&&` or `||`, where one side can make the other one not matter?
pub(super) fn is_logic(node: &IdedExpr) -> bool {
    let logic = [operators::LOGICAL_AND, operators::LOGICAL_OR];
    matches!(&node.expr, Expr::Call(call) if logic.contains(&call.func_name.as_str()))
}

/// Is the node `||`, where a side that is true decides the answer? For `&&` a side that is false does.
pub(super) fn picks_true(node: &IdedExpr) -> bool {
    matches!(&node.expr, Expr::Call(call) if call.func_name == operators::LOGICAL_OR)
}

/// Can the part have another value at another moment, because a function in it asks for the time?
pub(super) fn asks_for_the_time(part: &IdedExpr) -> bool {
    let calls = part.references();
    let mut functions = functions::shared().all().iter();
    functions.any(|f| f.asks_for_the_time() && calls.has_function(lex::callable(f.id())))
}

/// The operand that picks which other one is the answer: the condition of a choice, or the key of an index.
pub(super) fn picker(node: &IdedExpr) -> Option<&IdedExpr> {
    match &node.expr {
        Expr::Call(call) if call.func_name == operators::INDEX => call.args.last(),
        _ => ternary(node).map(|(condition, _, _)| condition),
    }
}

/// What picks a value the formula writes out, and the values it picks from: the branches of a choice, or what a list or a map holds.
/// None for a field that is indexed, whose values are not written out, and for every other part.
pub(super) fn choice(node: &IdedExpr) -> Option<(&IdedExpr, Vec<&IdedExpr>)> {
    if let Some((condition, then, otherwise)) = ternary(node) {
        return Some((condition, vec![then, otherwise]));
    }
    let (held, key) = match &node.expr {
        Expr::Call(call) if call.func_name == operators::INDEX => match &call.args[..] {
            [held, key] => (held, key),
            _ => return None,
        },
        _ => return None,
    };
    let values = match &held.expr {
        Expr::List(list) => list.elements.iter().collect(),
        Expr::Map(map) => {
            let entries = map.entries.iter();
            entries.filter_map(|e| entry(&e.expr).pop()).collect()
        }
        _ => return None,
    };
    Some((key, values))
}

/// The operands the engine works out for this node itself: of a ternary that is the condition.
pub(super) fn operands(node: &IdedExpr) -> Vec<&IdedExpr> {
    ternary(node).map_or_else(|| children(node), |(condition, _, _)| vec![condition])
}

/// Every part right below this one.
pub(super) fn children(node: &IdedExpr) -> Vec<&IdedExpr> {
    match &node.expr {
        Expr::Call(call) => call
            .target
            .as_deref()
            .into_iter()
            .chain(&call.args)
            .collect(),
        Expr::Select(select) => vec![&*select.operand],
        Expr::List(list) => list.elements.iter().collect(),
        Expr::Map(map) => map.entries.iter().flat_map(|e| entry(&e.expr)).collect(),
        _ => vec![],
    }
}

/// What an entry of a map is made of, its value last.
fn entry(entry: &EntryExpr) -> Vec<&IdedExpr> {
    match entry {
        EntryExpr::MapEntry(e) => vec![&e.key, &e.value],
        EntryExpr::StructField(f) => vec![&f.value],
    }
}

/// The parts of [`children`], in the same order, to change them.
pub(super) fn children_mut(node: &mut IdedExpr) -> Vec<&mut IdedExpr> {
    match &mut node.expr {
        Expr::Call(call) => {
            let target = call.target.as_deref_mut().into_iter();
            target.chain(&mut call.args).collect()
        }
        Expr::Select(select) => vec![&mut *select.operand],
        Expr::List(list) => list.elements.iter_mut().collect(),
        Expr::Map(map) => {
            let entries = map.entries.iter_mut();
            entries.flat_map(|e| entry_mut(&mut e.expr)).collect()
        }
        _ => vec![],
    }
}

fn entry_mut(entry: &mut EntryExpr) -> Vec<&mut IdedExpr> {
    match entry {
        EntryExpr::MapEntry(e) => vec![&mut e.key, &mut e.value],
        EntryExpr::StructField(f) => vec![&mut f.value],
    }
}

/// The node with other parts in place of its own.
pub(super) fn replace_children(node: &IdedExpr, parts: Vec<IdedExpr>) -> IdedExpr {
    let mut node = node.clone();
    let places = children_mut(&mut node).into_iter();
    places.zip(parts).for_each(|(place, part)| *place = part);
    node
}

/// An expression as a part of a formula.
pub(super) fn named(expr: Expr) -> IdedExpr {
    IdedExpr { id: 0, expr }
}
