//! What can be said about a query before it has a connection.

use super::{apply_order_in, filter_cond, keyset};
use headla_core::*;
use sea_query::Query as Sq;

/// Refuse the filter or the order of `q`, a list of `c` (as the caller sees it) read by cursor, when it makes no statement: an unknown field or
/// operator, a value that is none of its field's type, an order a cursor cannot follow. A collection of a single item has no cursor.
pub fn check_by_cursor(snap: &Snapshot, c: &Collection, q: &Query) -> ApiResult<()> {
    if let Some(filter) = &q.filter {
        filter_cond(snap, &c.collection, "t0", filter, 0)?;
    }
    if !c.is_single {
        keyset::after(c, "t0", &q.sort, None)?;
    }
    apply_order_in(&mut Sq::select(), c, "t0", &q.sort, Some(snap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::tests::articles::articles;
    use serde_json::{json, Value};

    /// The closest tests are `bad_filters_are_refused` and `a_sort_through_a_relation_that_cannot_be_followed_is_refused` in `query_tests.rs`,
    /// about each part alone; they cannot be extended, because that file is at the size limit.
    #[test]
    fn a_query_that_makes_no_statement_is_refused_before_it_has_a_connection() {
        let snap = articles(vec![Field::new("views", FieldType::Integer)]);
        let many = snap.collection("articles").cloned().unwrap();
        let single = Collection {
            is_single: true,
            ..many.clone()
        };
        let said = |c: &Collection, filter: Option<Value>, sort: &str| {
            let q = Query {
                filter,
                sort: vec![sort.into()],
                ..Query::default()
            };
            check_by_cursor(&snap, c, &q).err().map(|e| e.code())
        };
        let refused = Some("INVALID_QUERY_PARAMETER");
        let views = |value: Value| Some(json!({"views": {"_gte": value}}));
        for c in [&many, &single] {
            assert_eq!(said(c, None, "-views"), None);
            assert_eq!(said(c, views(json!(3)), "views"), None);
            assert_eq!(said(c, views(json!("many")), "views"), refused);
            assert_eq!(said(c, None, "nope"), refused);
        }
        // A cursor holds values of the collection alone, and a single item needs none.
        assert_eq!(said(&many, None, "author.name"), refused);
        assert_eq!(said(&single, None, "author.name"), None);
    }
}
