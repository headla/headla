//! May the caller delete one item (issue #555)? The row policies for DELETE are read from the database catalog and checked with a
//! plain read of the row, in the caller's request transaction. Nothing is deleted, so no delete trigger or `ON DELETE` action runs,
//! and no row is locked: the check never waits for a writer of the item or its children, and never holds one up.
//!
//! PostgreSQL combines the policies as it does for a real DELETE: at least one permissive policy must let the row through and every
//! restrictive one must, among the policies that apply to the caller's role. The read also passes the policies for SELECT, as the
//! `WHERE` of a delete does. Where row security does not apply to the role, the row only has to be there.

use crate::db_err;
use crate::query::{key_eq, tcol};
use headla_core::*;
use sea_query::{Condition, Expr};
use sqlx::PgConnection;

/// Is row security on for the caller's role on this table?
const ACTIVE: &str = "SELECT coalesce(row_security_active(to_regclass(quote_ident($1))), false)";

/// The DELETE (and ALL) policies of the table that apply to the caller's role: permissive or not, and the USING condition as SQL.
const POLICIES: &str = "SELECT p.polpermissive, pg_get_expr(p.polqual, p.polrelid) FROM pg_policy p \
     WHERE p.polrelid = to_regclass(quote_ident($1)) AND p.polcmd IN ('d', '*') \
     AND (0::oid = ANY (p.polroles) OR EXISTS (SELECT 1 FROM unnest(p.polroles) r WHERE pg_has_role(current_user, r, 'MEMBER')))";

/// One policy: permissive or restrictive, and its USING condition (none lets every row through).
type Policy = (bool, Option<String>);

/// True when the caller may delete the row `id` of `coll` by the row policies; false when they refuse or the row is not there or hidden.
pub async fn may_delete(tx: &mut PgConnection, coll: &str, id: Key) -> ApiResult<bool> {
    let mut cond = Condition::all().add(key_eq(tcol(coll, "id"), id)?);
    if active(tx, coll).await? {
        let policies = policies(tx, coll).await?;
        match row_condition(&policies) {
            Some(c) => cond = cond.add(c),
            None => return Ok(false),
        }
    }
    super::write::row_found(tx, coll, cond).await
}

async fn active(tx: &mut PgConnection, coll: &str) -> ApiResult<bool> {
    sqlx::query_scalar::<_, bool>(ACTIVE)
        .bind(coll)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))
}

async fn policies(tx: &mut PgConnection, coll: &str) -> ApiResult<Vec<Policy>> {
    sqlx::query_as::<_, Policy>(POLICIES)
        .bind(coll)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))
}

/// The condition the row must meet, or none when no permissive policy applies (row security then refuses every row).
fn row_condition(policies: &[Policy]) -> Option<Condition> {
    let using = |q: &Option<String>| Expr::cust(format!("({})", q.as_deref().unwrap_or("TRUE")));
    let mut any = Condition::any();
    let mut all = Condition::all();
    for (permissive, q) in policies {
        if *permissive {
            any = any.add(using(q));
        } else {
            all = all.add(using(q));
        }
    }
    policies.iter().any(|(p, _)| *p).then(|| all.add(any))
}

#[cfg(test)]
mod tests {
    use super::row_condition;
    use sea_query::{PostgresQueryBuilder, Query};

    fn sql(policies: &[(bool, Option<String>)]) -> Option<String> {
        let c = row_condition(policies)?;
        let q = Query::select()
            .expr(sea_query::Expr::cust("1"))
            .cond_where(c)
            .to_owned();
        Some(q.to_string(PostgresQueryBuilder))
    }

    // The closest test is the API test `the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it`
    // (`crates/server/tests/item_rights.rs`); it cannot be extended to these cases, because the demo has no table with a restrictive
    // delete policy beside a permissive one, nor one with no permissive delete policy.
    #[test]
    fn permissive_policies_are_any_and_restrictive_ones_are_all() {
        assert_eq!(sql(&[]), None, "no policy: every row is refused");
        assert_eq!(sql(&[(false, Some("a".into()))]), None, "restrictive only");
        let both = sql(&[
            (true, Some("a".into())),
            (true, None),
            (false, Some("b".into())),
        ])
        .unwrap();
        assert!(
            both.ends_with("WHERE ((b)) AND (((a)) OR ((TRUE)))"),
            "{both}"
        );
    }
}
