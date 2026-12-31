//! Who may name a renamed collection or field by its old key (issue #1429).

use super::*;
use crate::decide::tests::{grant, role};
use headla_core::privileges::{DELETE, INSERT, SELECT, UPDATE};

/// `grants`, each (role, collection, privilege, effect, columns), on a model whose names this check does not need.
async fn access(grants: &[(&str, &str, &str, &str, Option<&str>)]) -> Access {
    let of = |(who, coll, privilege, effect, column): &(&str, &str, &str, &str, Option<&str>)| {
        let mut g = grant(who, coll, privilege, effect);
        g.columns = column.map(|c| vec![c.to_string()]);
        g
    };
    let mut roles: Vec<&str> = grants.iter().map(|g| g.0).collect();
    roles.dedup();
    let snap = Snapshot {
        roles: roles.iter().map(|r| role(r, false)).collect(),
        user_roles: roles
            .iter()
            .map(|r| crate::decide::tests::member(r, r))
            .collect(),
        grants: grants.iter().map(of).collect(),
        ..Default::default()
    };
    Access::build(snap).await.expect("the engine builds")
}

// Closest existing test: `a_field_shows_when_any_grant_covers_it…` of `model_view_tests.rs` asks which fields the model shows; here the
// answer depends on what the request does with the name.
#[tokio::test]
async fn a_name_is_open_to_who_may_make_that_use_of_it() {
    let a = access(&[
        ("reader", "authors", "select", "allow", Some("contact")),
        ("writer", "authors", "update", "allow", Some("contact")),
        ("adder", "authors", "insert", "allow", Some("contact")),
        ("remover", "authors", "delete", "allow", None),
        ("viewer", "headla:schema", "select", "allow", None),
        ("modeller", "headla:schema", "update", "allow", None),
        ("dropper", "headla:schema", "delete", "allow", None),
        ("barred", "authors", "select", "allow", None),
        ("barred", "authors", "select", "deny", None),
    ])
    .await;
    // A read of the items, an item made, an item changed; the model read, changed, and a part of it deleted.
    let uses = [
        Use::Read,
        Use::Write(INSERT),
        Use::Write(UPDATE),
        Use::Model(SELECT),
        Use::Model(UPDATE),
        Use::Model(DELETE),
    ];
    let may = |who: &str, field: Option<&str>| {
        let caller = a.caller_for(who);
        uses.map(|u| u8::from(a.may_name(&caller, u, "authors", field)))
    };
    let (none, items, model) = ([0; 6], [1, 1, 1, 0, 0, 0], [0, 0, 0, 1, 1, 1]);
    // (who, a field the grant names, a field it does not name, the collection), each for the six uses.
    for (who, named, other, collection) in [
        ("reader", [1; 6], none, [1; 6]),
        ("writer", [0, 0, 1, 1, 1, 1], none, [1; 6]),
        ("adder", [0, 1, 0, 1, 1, 1], none, [1; 6]),
        ("remover", none, none, items),
        ("viewer", model, model, model),
        (
            "modeller",
            [0, 0, 0, 0, 1, 0],
            [0, 0, 0, 0, 1, 0],
            [0, 0, 0, 0, 1, 0],
        ),
        (
            "dropper",
            [0, 0, 0, 0, 0, 1],
            [0, 0, 0, 0, 0, 1],
            [0, 0, 0, 0, 0, 1],
        ),
        ("barred", none, none, none),
        ("stranger", none, none, none),
    ] {
        assert_eq!(may(who, Some("contact")), named, "{who}: the field");
        assert_eq!(may(who, Some("bio")), other, "{who}: another field");
        assert_eq!(may(who, None), collection, "{who}: the collection");
    }
    let system = Caller::system(None);
    assert!(uses
        .iter()
        .all(|u| a.may_name(&system, *u, "authors", Some("bio"))));
}
