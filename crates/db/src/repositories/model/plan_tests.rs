//! The SQL of a plan (the preview of issue #4): what a many-to-many, a one-to-many and a many-to-one run, in order.

use super::sql;
use headla_core::model::recipes::{kind, RelationRequest};
use headla_core::*;

fn snap() -> Snapshot {
    let c = |name: &str| Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    Snapshot {
        collections: vec![c("posts"), c("tags"), c("comments")],
        ..Default::default()
    }
}

fn run(id: &str, collection: &str, related: &str, field: Option<&str>) -> Vec<String> {
    let req = RelationRequest {
        junction_id_type: None,
        collection: collection.into(),
        related: related.into(),
        field: field.map(String::from),
        junction: None,
        ..Default::default()
    };
    let plan = kind(id)
        .map(|r| r.plan(&req, &snap()))
        .and_then(Result::ok)
        .unwrap_or_default();
    sql(&plan)
}

#[test]
fn a_many_to_many_creates_the_junction_table_with_a_key_to_each_side_and_secures_it() {
    let sql = run("m2m", "posts", "tags", None);
    // The junction, its one-pair unique index (issue #286), its triggers for the items that go (issue #1852), then its row-level security.
    assert_eq!(sql.len(), 6, "{sql:#?}");
    let trigger = "FOR EACH STATEMENT EXECUTE FUNCTION headla_forget_items()";
    assert_eq!(
        sql[2..4],
        [
            format!("CREATE OR REPLACE TRIGGER headla_items_deleted AFTER DELETE ON \"posts_tags\" REFERENCING OLD TABLE AS gone {trigger}"),
            format!("CREATE OR REPLACE TRIGGER headla_items_truncated AFTER TRUNCATE ON \"posts_tags\" {trigger}"),
        ]
    );
    assert!(
        sql[1].starts_with("CREATE UNIQUE INDEX")
            && sql[1].contains("(\"posts_id\" NULLS FIRST, \"tags_id\" NULLS FIRST)"),
        "{}",
        sql[1]
    );
    assert!(
        sql[0].starts_with("CREATE TABLE \"posts_tags\""),
        "{}",
        sql[0]
    );
    assert!(sql[0].contains("\"posts_id\" bigint"), "{}", sql[0]);
    assert!(sql[0].contains("\"tags_id\" bigint"), "{}", sql[0]);
    assert!(
        sql[0].contains(
            "FOREIGN KEY (\"posts_id\") REFERENCES \"posts\" (\"id\") ON DELETE SET NULL"
        ),
        "{}",
        sql[0]
    );
    assert!(
        sql[0]
            .contains("FOREIGN KEY (\"tags_id\") REFERENCES \"tags\" (\"id\") ON DELETE SET NULL"),
        "{}",
        sql[0]
    );
    assert!(sql[4].contains("ENABLE ROW LEVEL SECURITY") && sql[4].contains("\"posts_tags\""));
    assert!(
        sql[5].starts_with("GRANT") && sql[5].contains("\"posts_tags\""),
        "{}",
        sql[5]
    );
}

#[test]
fn a_one_to_many_adds_the_column_and_the_key_to_the_many_side() {
    let sql = run("o2m", "posts", "comments", Some("post"));
    assert_eq!(sql.len(), 2, "{sql:#?}");
    assert_eq!(
        sql[0],
        "ALTER TABLE \"comments\" ADD COLUMN \"post\" bigint"
    );
    assert_eq!(
        sql[1],
        "ALTER TABLE \"comments\" ADD FOREIGN KEY (\"post\") REFERENCES \"posts\" (\"id\") ON DELETE SET NULL"
    );
}

#[test]
fn a_many_to_one_adds_the_column_and_the_key_to_the_collection_that_points() {
    let sql = run("m2o", "posts", "tags", Some("main_tag"));
    assert_eq!(
        sql[0],
        "ALTER TABLE \"posts\" ADD COLUMN \"main_tag\" bigint"
    );
    assert!(sql[1].contains("REFERENCES \"tags\" (\"id\")"));
}

#[test]
fn an_empty_plan_has_no_sql() {
    assert!(run("m2o", "posts", "ghosts", Some("x")).is_empty());
    // A model import (issue #459): an index on several fields is its CREATE INDEX, and the order of fields is no SQL.
    use headla_core::model::recipes::{Plan, Step};
    let fields = vec!["title".to_string(), "rank".to_string()];
    let index = Index {
        name: "posts_title_rank_1".into(),
        fields,
        unique: true,
    };
    let plan = Plan {
        steps: vec![
            Step::AddIndex {
                collection: "posts".into(),
                index,
            },
            Step::OrderFields {
                collection: "posts".into(),
                order: vec!["id".into(), "title".into()],
            },
        ],
    };
    assert_eq!(
        sql(&plan),
        vec![
            "CREATE UNIQUE INDEX \"posts_title_rank_1\" ON \"posts\" (\"title\" NULLS FIRST, \"rank\" NULLS FIRST)"
                .to_string()
        ]
    );
}

#[test]
fn a_field_with_no_column_adds_no_sql_and_is_left_out_of_create_table() {
    use headla_core::model::recipes::{Plan, Step};
    let mut tags = Field::new("tags", FieldType::M2m);
    tags.related_collection = Some("tags".into());
    let add = Plan {
        steps: vec![Step::AddField {
            collection: "posts".into(),
            field: Box::new(tags.clone()),
            sort: 2,
        }],
    };
    assert!(sql(&add).is_empty(), "{:?}", sql(&add));
    let create = Plan {
        steps: vec![Step::CreateCollection(Collection {
            collection: "notes".into(),
            fields: vec![
                Field::primary_key(),
                Field::new("title", FieldType::String),
                tags,
            ],
            ..Default::default()
        })],
    };
    let first = sql(&create).remove(0);
    assert!(
        first.contains("\"title\" text") && !first.contains("tags"),
        "{first}"
    );
}

fn people() -> Snapshot {
    let c = |name: &str| Collection {
        collection: name.into(),
        fields: vec![Field::primary_key(), Field::new("name", FieldType::String)],
        ..Default::default()
    };
    Snapshot {
        collections: vec![c("members"), c("profiles")],
        ..Default::default()
    }
}

fn one_to_one(required: bool, rule: Option<&str>, alias: Option<&str>) -> Vec<String> {
    let req = RelationRequest {
        junction_id_type: None,
        collection: "profiles".into(),
        related: "members".into(),
        field: Some("member".into()),
        alias: alias.map(String::from),
        required,
        on_delete: rule.map(String::from),
        ..Default::default()
    };
    let plan = kind("o2o")
        .map(|r| r.plan(&req, &people()))
        .and_then(Result::ok);
    plan.map(|p| sql(&p)).unwrap_or_default()
}

#[test]
fn a_one_to_one_adds_a_unique_column_and_a_foreign_key_with_the_chosen_rule() {
    let plain = one_to_one(false, None, None);
    assert_eq!(plain.len(), 2, "{plain:#?}");
    assert_eq!(
        plain[0],
        "ALTER TABLE \"profiles\" ADD COLUMN \"member\" bigint UNIQUE"
    );
    assert_eq!(
        plain[1],
        "ALTER TABLE \"profiles\" ADD FOREIGN KEY (\"member\") REFERENCES \"members\" (\"id\") ON DELETE SET NULL"
    );
    let cascade = one_to_one(true, Some("CASCADE"), None);
    assert_eq!(
        cascade[0],
        "ALTER TABLE \"profiles\" ADD COLUMN \"member\" bigint NOT NULL UNIQUE"
    );
    assert!(cascade[1].ends_with("ON DELETE CASCADE"), "{}", cascade[1]);
    assert!(one_to_one(false, Some("restrict"), None)[1].ends_with("ON DELETE RESTRICT"));
}

#[test]
fn the_field_that_shows_the_other_side_has_no_sql() {
    assert_eq!(
        one_to_one(false, None, Some("profile")).len(),
        2,
        "the alias adds no statement"
    );
}

#[test]
fn turning_a_many_to_one_into_a_one_to_one_adds_the_unique_constraint() {
    use headla_core::model::recipes::{Plan, Step};
    let plan = Plan {
        steps: vec![Step::OneToOne {
            collection: "invoices".into(),
            field: "order".into(),
        }],
    };
    assert_eq!(
        sql(&plan),
        vec!["ALTER TABLE \"invoices\" ADD UNIQUE (\"order\")".to_string()]
    );
}
