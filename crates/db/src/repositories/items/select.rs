//! The SELECTs that read items as one jsonb object per row (`to_jsonb(t0)`): all the rows a condition finds, the rows with these ids, the
//! link rows of a field with no column. The columns of an exact type (a decimal, issue #253) are read as text, so a number keeps every
//! digit it was written with. [`ItemRows`] is the only way to read a whole row of an item (`crates/arch/tests/item_reads.rs`), and it cannot
//! be made without the exact columns of the collection (issue #1855).

use super::table;
use crate::query::{key_eq, key_in, tcol, types};
use crate::{db_err, ddl, Tx};
use headla_core::*;
use sea_query::{Alias, Condition, Expr, Order, Query as Sq, SelectStatement};
use std::collections::hash_map::{Entry, HashMap};

/// How the items of one collection are read: its table, and the columns that are read as text (`"19.99"`, `"1234.50"`).
#[derive(Debug, Clone)]
pub struct ItemRows {
    coll: String,
    exact: Vec<String>,
}

impl ItemRows {
    /// The items of `coll`, with the exact columns that the data model `snap` names.
    pub fn of(snap: &Snapshot, coll: &str) -> ItemRows {
        let fields = snap.collection(coll).into_iter().flat_map(|c| &c.fields);
        let exact = fields.filter(|f| types::of(f.field_type).exact_text());
        ItemRows {
            coll: coll.into(),
            exact: exact.map(|f| f.field.clone()).collect(),
        }
    }

    /// The items of `coll`, with the exact columns as they are stored now: for a row that is kept, where an older data model would lose the
    /// digits of a new field. Runs as the connection user. No column changes afterwards until `tx` ends, because the table is locked against
    /// that first, as any read of it does.
    async fn stored(tx: &mut Tx, coll: &str) -> ApiResult<ItemRows> {
        ddl::run(tx, ddl::lock_columns(coll))
            .await
            .map_err(|e| db_err(e, true))?;
        let exact = sqlx::query_scalar(
            "SELECT field FROM headla_fields WHERE collection = $1 AND type = ANY($2::text[]) ORDER BY field",
        )
        .bind(coll)
        .bind(types::exact_names())
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(ItemRows {
            coll: coll.into(),
            exact,
        })
    }

    /// The row as one jsonb object: `to_jsonb(t0)`, with the exact columns as text.
    fn row_json(&self) -> Expr {
        if self.exact.is_empty() {
            return Expr::cust("to_jsonb(t0)");
        }
        let pairs = self.exact.iter().map(|c| {
            let key = c.replace('\'', "''");
            let col = c.replace('"', "\"\"");
            format!("'{key}', CAST(t0.\"{col}\" AS text)")
        });
        let pairs = pairs.collect::<Vec<_>>().join(", ");
        Expr::cust(format!("to_jsonb(t0) || jsonb_build_object({pairs})"))
    }

    /// `SELECT to_jsonb(t0) FROM "coll" AS t0 WHERE cond`
    pub fn matching(&self, cond: Condition) -> SelectStatement {
        Sq::select()
            .expr(self.row_json())
            .from_as(table(&self.coll), Alias::new("t0"))
            .cond_where(cond)
            .to_owned()
    }

    /// The row with this key. An internal error when the key cannot be bound (issue #1047), as for the two below.
    pub fn by_id(&self, id: Key) -> ApiResult<SelectStatement> {
        Ok(self.matching(Condition::all().add(key_eq(tcol("t0", "id"), id)?)))
    }

    /// `SELECT to_jsonb(t0) FROM "coll" AS t0 WHERE t0.id IN (ids)`: the targets of a batch of rows, read like any other items.
    pub fn by_ids(&self, ids: Vec<Key>) -> ApiResult<SelectStatement> {
        Ok(self.matching(Condition::all().add(key_in(tcol("t0", "id"), &ids)?)))
    }

    /// `SELECT to_jsonb(t0) FROM "coll" AS t0 WHERE t0.column IN (keys) ORDER BY t0.id`: the link rows of a field with no column, read
    /// like any other items.
    pub fn linked(&self, column: &str, keys: Vec<Key>) -> ApiResult<SelectStatement> {
        let cond = Condition::all().add(key_in(tcol("t0", column), &keys)?);
        let mut sel = self.matching(cond);
        sel.order_by_expr(tcol("t0", "id"), Order::Asc);
        Ok(sel)
    }
}

/// How the items of each collection are read in one transaction that keeps their rows, looked up once for each: a table that was read stays
/// as it is until the transaction ends.
#[derive(Debug, Default)]
pub(super) struct StoredRows(pub(super) HashMap<String, ItemRows>);

impl StoredRows {
    /// The items of `coll` (see [`ItemRows::stored`]); `tx` runs as the connection user.
    pub(super) async fn of(&mut self, tx: &mut Tx, coll: &str) -> ApiResult<&ItemRows> {
        Ok(match self.0.entry(coll.into()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(ItemRows::stored(tx, coll).await?),
        })
    }
}
