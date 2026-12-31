//! Making, previewing and dropping an index on several fields: permission, checks, the log and what the repository was told.

use crate::testing::{actions, services};
use headla_core::*;

fn snap(indexes: Vec<Index>) -> Snapshot {
    let field = |n: &str, t| Field::new(n, t);
    Snapshot {
        collections: vec![Collection {
            collection: "posts".into(),
            fields: vec![
                Field::primary_key(),
                field("status", FieldType::String),
                field("views", FieldType::Integer),
                field("body", FieldType::Text),
            ],
            indexes,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn an_index_on_two_fields_is_made_and_logged() {
    let (s, f) = services(snap(vec![]));
    let sys = Caller::system(None);
    let made = s
        .schema
        .create_index("posts", names(&["status", "views"]), &sys)
        .await
        .unwrap();
    assert!(
        made.name.starts_with("posts_status_views_"),
        "{}",
        made.name
    );
    assert_eq!(actions(&f.log).len(), 1);
    assert!(
        actions(&f.log)[0].starts_with("create indexes posts."),
        "{:?}",
        actions(&f.log)
    );
}

#[tokio::test]
async fn a_bad_index_is_refused_before_anything_runs() {
    let (s, f) = services(snap(vec![]));
    let sys = Caller::system(None);
    for fields in [
        names(&["status"]),
        names(&["status", "body"]),
        names(&["status", "nope"]),
        names(&["status", "status"]),
    ] {
        assert!(
            s.schema
                .create_index("posts", fields.clone(), &sys)
                .await
                .is_err(),
            "{fields:?}"
        );
    }
    assert!(s
        .schema
        .create_index("missing", names(&["a", "b"]), &sys)
        .await
        .is_err());
    assert!(actions(&f.log).is_empty());
}

#[tokio::test]
async fn nobody_without_the_privilege_makes_lists_or_drops_an_index() {
    let existing = Index {
        name: "posts_status_views_x".into(),
        fields: names(&["status", "views"]),
        unique: false,
    };
    let (s, f) = services(snap(vec![existing]));
    let anon = Caller::anon();
    assert!(s.schema.indexes("posts", &anon).await.is_err());
    assert!(s
        .schema
        .create_index("posts", names(&["views", "status"]), &anon)
        .await
        .is_err());
    assert!(s
        .schema
        .preview_index("posts", names(&["views", "status"]), &anon)
        .await
        .is_err());
    assert!(s
        .schema
        .delete_index("posts", "posts_status_views_x", &anon)
        .await
        .is_err());
    assert!(actions(&f.log).is_empty());
}

#[tokio::test]
async fn an_index_is_listed_previewed_and_dropped_by_name() {
    let existing = Index {
        name: "posts_status_views_x".into(),
        fields: names(&["status", "views"]),
        unique: false,
    };
    let (s, f) = services(snap(vec![existing.clone()]));
    let sys = Caller::system(None);
    assert_eq!(
        s.schema.indexes("posts", &sys).await.unwrap(),
        vec![existing]
    );
    let sql = s
        .schema
        .preview_index("posts", names(&["views", "status"]), &sys)
        .await
        .unwrap();
    assert_eq!(sql.len(), 1);
    assert!(
        sql[0].starts_with("CREATE INDEX \"posts_views_status_")
            && sql[0].ends_with("(\"views\" NULLS FIRST, \"status\" NULLS FIRST)"),
        "{sql:?}"
    );
    assert!(actions(&f.log).is_empty(), "a preview changes nothing");
    assert!(
        s.schema
            .create_index("posts", names(&["status", "views"]), &sys)
            .await
            .is_err(),
        "the same fields in the same order twice"
    );
    assert!(s.schema.delete_index("posts", "nope", &sys).await.is_err());
    s.schema
        .delete_index("posts", "posts_status_views_x", &sys)
        .await
        .unwrap();
    assert_eq!(
        actions(&f.log),
        vec!["delete indexes posts.posts_status_views_x"]
    );
}
