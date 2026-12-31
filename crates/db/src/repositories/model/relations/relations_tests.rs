//! Tests of the SQL of the relation kinds: the same list as the core's and the foreign key (the batched keys and how
//! a target is attached are tested with the kinds in `headla-core`).

use super::*;
use headla_core::model::relations as core;

#[test]
fn every_kind_has_its_sql_and_its_description() {
    assert_eq!(shared().ids_apart_from(core::shared()), Vec::<&str>::new());
}

fn author(name: &str) -> Field {
    core::kind("m2o").unwrap().define(name, "authors")
}

#[test]
fn many_to_one_is_a_foreign_key_that_sets_the_field_to_empty() {
    use sea_query::PostgresQueryBuilder;
    let f = author("author");
    let sql = of(&f)
        .unwrap()
        .create_fk("articles", &f)
        .unwrap()
        .to_string(PostgresQueryBuilder);
    assert_eq!(
        sql,
        "ALTER TABLE \"articles\" ADD FOREIGN KEY (\"author\") REFERENCES \"authors\" (\"id\") ON DELETE SET NULL"
    );
    let plain = Field::new("title", headla_core::FieldType::String);
    assert!(of(&plain).is_none());
}

#[test]
fn the_kinds_that_hold_many_have_no_constraint_of_their_own() {
    for id in ["o2m", "m2m"] {
        let mut f = core::kind(id).unwrap().define("link", "targets");
        f.related_field = Some("back".into());
        let sql = of(&f).unwrap();
        assert_eq!(sql.id(), id);
        assert!(sql.create_fk("owners", &f).is_none(), "{id}");
    }
}
