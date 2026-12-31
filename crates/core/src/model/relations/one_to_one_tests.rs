//! The one-to-one relation kinds (issue #125): the side that holds the key and the side that does not, what each reads from a
//! written value, how targets are attached, and the delete rules.

use super::*;
use serde_json::json;

/// The side of a one-to-one that holds the key (`profiles.user` points at `users`) and the side that does not.
fn profile() -> Field {
    let mut f = kind("o2o-inverse")
        .map(|k| k.define("profile", "profiles"))
        .unwrap();
    f.related_field = Some("user".into());
    f
}

#[test]
fn a_one_to_one_holds_one_target_with_a_unique_key_and_chooses_its_delete_rule() {
    let key = kind("o2o").unwrap();
    assert_eq!(
        (key.shape(), key.phase()),
        (Shape::One, Phase::BeforeParent)
    );
    let f = key.define("user", "users");
    assert!(f.unique && f.has_column() && f.field_type.is_relation());
    assert_eq!(
        key.delete_rules(),
        [
            DeleteRule::SetNull,
            DeleteRule::Cascade,
            DeleteRule::Restrict
        ]
    );
    assert_eq!(kind("m2o").unwrap().delete_rules(), [DeleteRule::SetNull]);
    assert!(key.exclusive() && kind("o2o-inverse").unwrap().exclusive());
    assert!(!kind("m2o").unwrap().exclusive() && !kind("o2m").unwrap().exclusive());
    assert_eq!(key.default_control(), "linked-item");
    let found = HashMap::from([(Key::Number(3), json!({"bio": "x"}))]);
    assert_eq!(key.attach(&json!(3), &found), json!({"bio": "x"}));
    assert_eq!(key.attach(&json!(9), &found), json!(null));
    let rows: Vec<Item> = [
        json!({"user": 3}),
        json!({"user": 1}),
        json!({"user": null}),
    ]
    .into_iter()
    .map(|v| serde_json::from_value(v).unwrap_or_default())
    .collect();
    assert_eq!(key.keys(&rows, &f), vec![Key::Number(1), Key::Number(3)]);
}

#[test]
fn the_other_side_has_no_column_reads_the_one_row_that_points_back_and_gives_one_item() {
    let f = profile();
    let k = of(&f).unwrap();
    assert!(!f.has_column());
    assert_eq!(
        k.link(&f),
        Some(Link {
            collection: "profiles".into(),
            owner: "user".into(),
            target: "id".into(),
            direct: true
        })
    );
    assert_eq!(k.phase(), Phase::AfterParent);
    let found = HashMap::from([(Key::Number(5), json!({"bio": "x"}))]);
    assert_eq!(k.attach(&json!([5]), &found), json!({"bio": "x"}));
    assert_eq!(k.attach(&json!([]), &found), json!(null));
    assert_eq!(
        k.attach(&json!([9]), &found),
        json!(null),
        "a target the caller can not see is no target"
    );
    assert_eq!(
        (k.keys_value(&[Key::Number(5)]), k.keys_value(&[])),
        (json!(5), json!(null))
    );
    assert_eq!(
        kind("o2m")
            .unwrap()
            .keys_value(&[Key::Number(5), Key::Number(6)]),
        json!([5, 6])
    );
}

#[test]
fn both_sides_read_a_written_value_as_one_target() {
    for id in ["o2o", "o2o-inverse"] {
        let k = kind(id).unwrap();
        let n = k.parse_nested(&json!({"id": 4, "bio": "y"})).unwrap();
        assert!(
            n.replace && n.link == vec![json!(4)] && n.update.len() == 1,
            "{id}"
        );
        assert_eq!(
            k.parse_nested(&json!({"bio": "z"})).unwrap().create.len(),
            1,
            "{id}"
        );
        assert!(
            k.parse_nested(&json!(null)).unwrap().link.is_empty(),
            "{id}"
        );
        assert!(k.parse_nested(&json!([1, 2])).is_err(), "{id}");
    }
}

#[test]
fn a_delete_rule_is_spelled_for_the_database_and_read_back_from_either_spelling() {
    for (rule, sql) in [
        (DeleteRule::SetNull, "SET NULL"),
        (DeleteRule::Cascade, "CASCADE"),
        (DeleteRule::Restrict, "RESTRICT"),
    ] {
        assert_eq!(rule.sql(), sql);
        assert_eq!(DeleteRule::parse(sql), Some(rule));
        assert_eq!(
            DeleteRule::parse(&sql.to_lowercase().replace(' ', "_")),
            Some(rule)
        );
        assert_eq!(serde_json::to_value(rule).unwrap(), json!(sql));
    }
    assert_eq!(DeleteRule::parse("drop it"), None);
}
