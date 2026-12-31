//! Tests of the SQL of the kinds of key (issue #976). Closest test: `every_type_has_its_sql_and_its_description` in
//! `query/types/types_tests.rs`. It cannot be extended: it holds the field types together, and the kinds of key are a registry of
//! their own with their own halves.

use super::*;
use headla_core::model::key_kinds as core;
use sea_query::{PostgresQueryBuilder, Query};

#[test]
fn every_kind_has_its_sql_and_its_description() {
    assert_eq!(shared().ids_apart_from(core::shared()), Vec::<&str>::new());
}

#[test]
fn each_kind_names_its_columns_and_binds_only_its_own_keys() {
    let (n, u) = (of(core::number::kind()), of(core::uuid::kind()));
    assert_eq!((n.primary_type(), n.link_type()), ("bigserial", None));
    assert_eq!((u.primary_type(), u.link_type()), ("uuid", Some("uuid")));
    let sql = |e: Option<Expr>| e.map(|e| Query::select().expr(e).to_string(PostgresQueryBuilder));
    let id = "0190c0de-0000-7000-8000-000000000001";
    let key = Key::read(id);
    assert_eq!(sql(n.bound(Key::Number(7))).as_deref(), Some("SELECT 7"));
    assert_eq!(
        sql(key.and_then(|k| u.bound(k))),
        Some(format!("SELECT CAST('{id}' AS uuid)"))
    );
    assert!(n.bound(Key::read(id).unwrap_or(Key::Number(0))).is_none());
    assert!(u.bound(Key::Number(7)).is_none());
    // A text key (issue #509) has a `text` key column and link column, and is bound as its text.
    let t = of(core::text::kind());
    assert_eq!((t.primary_type(), t.link_type()), ("text", Some("text")));
    let acme = Key::read("acme");
    assert_eq!(
        sql(acme.and_then(|k| t.bound(k))).as_deref(),
        Some("SELECT 'acme'")
    );
    assert!(t.bound(Key::Number(7)).is_none() && acme.and_then(|k| n.bound(k)).is_none());
    // A function compared with a field is cast to the type of the field's column: a link to UUID keys has a `uuid` column, one
    // to text keys a `text` column, and any other field keeps the type of its field.
    let link = |kind| {
        let mut f = headla_core::Field::new("writer", headla_core::FieldType::M2o);
        f.related_key = Some(kind);
        f
    };
    let call = serde_json::json!({"_fn": "auth.uid"});
    let cast = |f: &headla_core::Field| {
        crate::query::value::rhs(&call, f)
            .ok()
            .flatten()
            .and_then(|e| sql(Some(e)))
    };
    let text = headla_core::Field::new("title", headla_core::FieldType::String);
    assert_eq!(
        cast(&link(core::uuid::kind())).as_deref(),
        Some("SELECT CAST((auth.uid()) AS uuid)")
    );
    assert_eq!(
        cast(&link(core::text::kind())).as_deref(),
        Some("SELECT CAST((auth.uid()) AS text)")
    );
    // The id of a person is a UUID, never a whole number, so no filter compares it with number keys (issue #1288).
    assert_eq!(cast(&link(core::number::kind())), None);
    assert_eq!(
        cast(&text).as_deref(),
        Some("SELECT CAST((auth.uid()) AS text)")
    );
}

// Closest test: `each_kind_names_its_columns_and_binds_only_its_own_keys` above. It cannot be extended: it reads each kind's SQL
// from the shared registry, where every kind has its SQL; this reads a registry that lacks one (issue #1047).
#[test]
fn a_kind_without_its_sql_is_never_read_as_a_number() {
    let kinds: Registry<dyn KeyKindSql> = Registry::new(vec![&number::ENTRY]);
    let missing = in_kinds(&kinds, core::uuid::kind());
    assert_eq!(missing.id(), "missing");
    let ty = missing.primary_type();
    assert!(!["bigserial", "bigint", "uuid", "text"].contains(&ty));
    assert_eq!(missing.link_type(), Some(ty));
    assert!(missing.bound(Key::Number(7)).is_none());
    let id = "0190c0de-0000-7000-8000-000000000001";
    assert!(Key::read(id).and_then(|k| missing.bound(k)).is_none());
    // A kind that has its SQL is still found in the same registry.
    let n = in_kinds(&kinds, core::number::kind());
    assert_eq!(n.primary_type(), "bigserial");
}
