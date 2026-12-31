//! Tests of the SQL type registry: every type has its SQL, and it is the same list, in the same order, as the core's.

use super::*;
use std::collections::BTreeSet;

#[test]
fn every_type_has_its_sql_and_its_description() {
    let sql: BTreeSet<&str> = shared().ids().collect();
    let described: BTreeSet<&str> = headla_core::model::types::shared().ids().collect();
    assert_eq!(sql, described);
    assert!(shared().duplicate_ids().is_empty());
    for t in headla_core::model::types::shared().all() {
        assert_eq!(of(t.field_type()).field_type(), t.field_type());
        // Each type keeps its place in the list: the shared entries of issue #531 hold the order each module gives them.
        assert_eq!(of(t.field_type()).order(), t.order(), "{}", t.id());
    }
}

#[test]
fn the_postgres_types_are_the_stored_ones() {
    let name = |kind| of(kind).pg_type();
    assert_eq!(name(FieldType::String), "text");
    assert_eq!(name(FieldType::Text), "text");
    assert_eq!(name(FieldType::Integer), "bigint");
    assert_eq!(name(FieldType::M2o), "bigint");
    assert_eq!(name(FieldType::Float), "numeric");
    assert_eq!(name(FieldType::Boolean), "boolean");
    assert_eq!(name(FieldType::DateTime), "timestamptz");
    assert_eq!(name(FieldType::Json), "jsonb");
    assert_eq!(name(FieldType::Uuid), "uuid");
    // The relation types (issue #531: one shared entry for those with no column, one for those that hold an id) still
    // name a whole number, the cast of a function value on them.
    for kind in [
        FieldType::O2o,
        FieldType::M2m,
        FieldType::O2m,
        FieldType::O2oInverse,
    ] {
        assert_eq!(name(kind), "bigint", "{kind:?}");
    }
    // Only the text types are searched on a trigram index (issue #105).
    let trigram: Vec<FieldType> = shared()
        .all()
        .iter()
        .filter(|t| t.trigram())
        .map(|t| t.field_type())
        .collect();
    assert_eq!(trigram, vec![FieldType::String, FieldType::Text]);
}

/// Extends `the_postgres_types_are_the_stored_ones` from the type names to the SQL of the two types written as text cast to
/// their column (issue #531: `dateTime` and `uuid` share one entry): a value is bound as text and cast, a term finds the
/// column by its day or its UUID, and only a UUID is sorted as text.
#[test]
fn the_cast_types_bind_search_and_sort_as_before() {
    use headla_core::time::DateOrder;
    let shape = |t: &str| headla_core::items::search::shape(t, DateOrder::Ymd);
    use sea_query::{PostgresQueryBuilder, Query};
    let sql = |e: Expr| Query::select().expr(e).to_string(PostgresQueryBuilder);
    let col = || Expr::col(sea_query::Alias::new("c"));
    let field = Field::new("c", FieldType::Uuid);
    let (moment, uuid) = (of(FieldType::DateTime), of(FieldType::Uuid));
    let bound = |t: &dyn TypeSql, v: &str| t.typed_value(&Value::from(v)).map(sql);
    assert_eq!(
        bound(moment, "2026-12-12T10:00:00Z"),
        Ok(r#"SELECT CAST('2026-12-12T10:00:00Z' AS timestamptz)"#.to_string())
    );
    let id = "0193b7a2-0000-7000-8000-000000000001";
    assert_eq!(
        bound(uuid, id),
        Ok(format!(r#"SELECT CAST('{id}' AS uuid)"#))
    );
    let day = moment.search(col(), &shape("2026-12-12"), &field).map(sql);
    assert_eq!(
        day,
        Some(
            r#"SELECT ("c" >= CAST('2026-12-12T00:00:00Z' AS timestamptz) AND "c" < CAST('2026-12-12T00:00:00Z' AS timestamptz) + interval '1 day')"#
                .to_string()
        )
    );
    // Issue #292: a day with the year last finds the same day in the order of the person, and no day in another order.
    let in_order = |t: &str, o| {
        moment
            .search(col(), &headla_core::items::search::shape(t, o), &field)
            .map(sql)
    };
    assert_eq!(in_order("12/12/2026", DateOrder::Mdy), day);
    assert_eq!(in_order("12/31/2026", DateOrder::Dmy), None);
    assert_eq!(moment.search(col(), &shape(id), &field), None);
    assert_eq!(
        uuid.search(col(), &shape(id), &field).map(sql),
        Some(format!(r#"SELECT "c" = CAST('{id}' AS uuid)"#))
    );
    assert_eq!(uuid.search(col(), &shape("2026-12-12"), &field), None);
    assert_eq!(sql(moment.sort_expr(col())), r#"SELECT "c""#);
    assert_eq!(sql(uuid.sort_expr(col())), r#"SELECT CAST("c" AS text)"#);
}
