//! Row-policy compilation: grants and row policies become `CREATE POLICY`
//! statements. Conditions are rendered by sea-query (values escaped by it).

use super::REQUEST_ROLES;
use crate::ddl;
use crate::query::{filter_cond, render_condition};
use headla_core::*;
use sea_query::{Condition, Expr, ExprTrait};
use serde_json::Value;

fn is_empty(v: &Value) -> bool {
    v.is_null() || v.as_object().map(|o| o.is_empty()).unwrap_or(false)
}

/// `'role' = ANY (auth.read_roles())` for a read grant, else `'role' = ANY (auth.roles())`: every caller holds the public
/// role's read grants, only the public its other grants (issues #744, #767: the rule of `is_shared_privilege`).
fn holds(role: &str, privilege: &str) -> Expr {
    let roles = if is_shared_privilege(privilege) {
        "$1 = ANY (auth.read_roles())"
    } else {
        "$1 = ANY (auth.roles())"
    };
    Expr::cust_with_exprs(roles, [Expr::val(role.to_string())])
}

/// (USING, WITH CHECK) of a deny: inserts only check, updates both, the rest only use.
fn deny_clauses(privilege: &str, not: String) -> (Option<String>, Option<String>) {
    match privilege {
        "insert" => (None, Some(not)),
        "update" => (Some(not.clone()), Some(not)),
        _ => (Some(not), None),
    }
}

/// A deny grant: a RESTRICTIVE policy for the SQL `command` that rejects the role.
fn deny_policy(n: usize, coll: &str, command: &str, g: &Grant) -> String {
    let not = render_condition(Condition::all().add(holds(&g.role_id, &g.privilege).not()));
    let (using, check) = deny_clauses(&g.privilege, not);
    let name = format!("hd_{}_{n}", g.privilege);
    ddl::create_policy(&name, coll, false, command, &REQUEST_ROLES, using, check)
}

/// USING and CHECK conditions of one row policy.
type Pair = (Option<Condition>, Option<Condition>);

/// One row policy's (USING, CHECK) conditions, or why it can't compile.
fn compile_rule(snap: &Snapshot, coll: &str, r: &RowPolicy) -> Result<Pair, String> {
    let compile = |e: &Option<Value>| {
        e.as_ref()
            .filter(|v| !is_empty(v))
            .map(|v| filter_cond(snap, coll, coll, v, 0))
            .transpose()
            .map_err(|err| format!("{coll}/{}: {err}", r.name))
    };
    Ok((compile(&r.using_expr)?, compile(&r.check_expr)?))
}

/// The (USING, CHECK) conditions of each row policy of the grant's role; one
/// pair without conditions when there are none.
fn rule_pairs(snap: &Snapshot, coll: &str, g: &Grant, problems: &mut Vec<String>) -> Vec<Pair> {
    let rules: Vec<&RowPolicy> = snap
        .row_policies
        .iter()
        .filter(|p| p.collection == coll && p.privilege == g.privilege && p.role_id == g.role_id)
        .collect();
    let mut compiled = vec![];
    if rules.is_empty() {
        compiled.push((None, None));
    }
    for r in rules {
        match compile_rule(snap, coll, r) {
            Ok(pair) => compiled.push(pair),
            Err(problem) => problems.push(problem),
        }
    }
    compiled
}

/// An allow grant: one PERMISSIVE policy for the SQL `command` per row policy of the role (or one without rules).
fn allow_policies(
    snap: &Snapshot,
    (n, command): (usize, &str),
    coll: &str,
    g: &Grant,
    problems: &mut Vec<String>,
) -> Vec<String> {
    let both = |x: Option<Condition>| {
        let c = Condition::all().add(holds(&g.role_id, &g.privilege));
        render_condition(match x {
            Some(x) => c.add(x),
            None => c,
        })
    };
    rule_pairs(snap, coll, g, problems)
        .into_iter()
        .enumerate()
        .map(|(i, (using, check))| {
            let (u, c) = match g.privilege.as_str() {
                "insert" => (None, Some(both(check))),
                "update" => {
                    let check = check.or_else(|| using.clone());
                    (Some(both(using)), Some(both(check)))
                }
                _ => (Some(both(using)), None),
            };
            let name = format!("hp_{}_{n}_{i}", g.privilege);
            ddl::create_policy(&name, coll, true, command, &REQUEST_ROLES, u, c)
        })
        .collect()
}

/// `CREATE POLICY` statements for one collection, and the row policies that
/// could not be compiled (skipped, with the reason).
pub fn policy_statements(snap: &Snapshot, coll: &str) -> (Vec<String>, Vec<String>) {
    let mut out = vec![];
    let mut problems = vec![];
    let mut n = 0;
    // The SQL command of each privilege comes from the registry; a grant reaches the database only when it counts (issue #799).
    for p in privileges() {
        for g in snap
            .grants
            .iter()
            .filter(|g| g.collection == coll && g.privilege == p.word)
        {
            if g.denies() {
                n += 1;
                out.push(deny_policy(n, coll, p.sql, g));
            } else if g.allows() {
                n += 1;
                out.extend(allow_policies(snap, (n, p.sql), coll, g, &mut problems));
            }
        }
    }
    (out, problems)
}

#[cfg(test)]
#[path = "compile/compile_tests.rs"]
mod tests;
