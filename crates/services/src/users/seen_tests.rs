//! Issue #1142: a grant to read people that is limited to some fields, with fake repositories.
//!
//! Closest existing tests: `users_tests.rs` (who may list people at all) and `a_grant_limited_to_some_settings_reaches_nothing_beside_them` in
//! `crates/server/tests/grant_columns.rs` (the same rule on the settings). The first has no grant with a list, and its file could not hold
//! these; the second runs in another crate, so the merge gate would not see it catch a change here.

use super::*;
use crate::testing::{grant, role, services, user, Fakes};
use crate::Services;

const PEOPLE: &str = "headla:users";

/// A project where "r" holds the role `reader`, with one grant to read people for each entry of `lists` (None: the whole grant), and
/// "ann" is a person with a value in every field, locked for the next hour.
fn project(lists: &[Option<&[&str]>]) -> (Services, Fakes, Caller) {
    let roles = ["reader", "second", "writer"];
    let grants = lists.iter().zip(roles).map(|(columns, role)| {
        let mut g = grant(role, PEOPLE, "select", "allow");
        g.columns = columns.map(|c| c.iter().map(|f| f.to_string()).collect());
        g
    });
    let member = |role: &str| UserRole {
        user_id: "r".into(),
        role_id: role.into(),
    };
    let snap = Snapshot {
        roles: roles.iter().map(|r| role(r, false)).collect(),
        user_roles: roles.map(member).to_vec(),
        grants: grants
            .chain([grant("writer", PEOPLE, "update", "allow")])
            .collect(),
        ..Default::default()
    };
    let (s, f) = services(snap);
    f.users.add(user("r", "reader@example.com"), &roles);
    let ann = User {
        first_name: "Ann".into(),
        last_name: "Berg".into(),
        password_hash: "a hash".into(),
        last_access: Some("2026-12-24T08:00:00Z".into()),
        time_zone: Some("Asia/Yangon".into()),
        locked_until: i64::from(u32::MAX),
        totp_enabled: true,
        ..user("ann", "ann@example.com")
    };
    f.users.add(ann, &["second"]);
    let caller = Caller {
        user: Some("r".into()),
        roles: roles.map(String::from).to_vec(),
        ..Caller::anon()
    };
    (s, f, caller)
}

/// The value of each field of `p` in words, by name; "" for one that is empty.
fn values(p: &UserWithRoles) -> [(&'static str, String); 8] {
    let u = &p.user;
    let or_empty = |v: &Option<String>| v.clone().unwrap_or_default();
    [
        ("email", u.email.clone()),
        ("first_name", u.first_name.clone()),
        ("last_name", u.last_name.clone()),
        ("roles", p.roles.join(" ")),
        ("status", u.status.clone()),
        ("last_access", or_empty(&u.last_access)),
        ("time_zone", or_empty(&u.time_zone)),
        (
            "locked_until",
            p.locked_until.map(|n| n.to_string()).unwrap_or_default(),
        ),
    ]
}

/// "ann" shows `fields` and nothing else.
fn assert_shows(p: &UserWithRoles, fields: &[&str]) {
    assert_eq!(p.user.id, "ann", "the id is always read");
    for (name, value) in values(p) {
        let shown = fields.contains(&name);
        assert_eq!(
            (p.shows(name), !value.is_empty()),
            (shown, shown),
            "{name} with {fields:?}: {value:?}"
        );
    }
}

/// "ann" in the list, as `who` reads it.
async fn listed(s: &Services, who: &Caller) -> UserWithRoles {
    let all = s.users.list(&[], who).await.unwrap();
    all.into_iter().find(|p| p.user.id == "ann").unwrap()
}

#[tokio::test]
async fn a_limited_reader_gets_only_the_listed_fields_and_the_id() {
    let pairs = FIELDS.windows(2).chain(FIELDS.chunks(1));
    for fields in pairs {
        let (s, _, who) = project(&[Some(fields)]);
        assert_shows(&s.users.get("ann", &who).await.unwrap(), fields);
        assert_shows(&s.users.seen("ann", &who).await.unwrap(), fields);
        let person = listed(&s, &who).await;
        assert_shows(&person, fields);
        assert!(person.user.password_hash.is_empty() && !person.user.totp_enabled);
    }
}

#[tokio::test]
async fn a_reader_without_a_list_gets_every_field_as_before() {
    let (s, _, who) = project(&[None]);
    for reader in [&who, &Caller::system(None)] {
        assert_shows(&s.users.get("ann", reader).await.unwrap(), &FIELDS);
        assert_shows(&listed(&s, reader).await, &FIELDS);
    }
}

#[tokio::test]
async fn two_grants_join_their_lists() {
    let (s, _, who) = project(&[Some(&["email", "status"]), Some(&["first_name", "status"])]);
    let person = s.users.get("ann", &who).await.unwrap();
    assert_shows(&person, &["email", "first_name", "status"]);
    let (s, _, who) = project(&[Some(&["email"]), None]);
    assert_shows(&listed(&s, &who).await, &FIELDS);
}

#[tokio::test]
async fn the_right_to_change_people_shows_none_of_their_fields() {
    let (s, _, who) = project(&[]);
    assert!(s.users.get("ann", &who).await.is_err());
    assert_shows(&s.users.seen("ann", &who).await.unwrap(), &[]);
}

fn hidden(field: &str) -> ApiError {
    headla_access::column_forbidden(field, PEOPLE)
}

#[tokio::test]
async fn sorting_or_filtering_by_a_hidden_field_is_refused() {
    let (s, _, who) = project(&[Some(&["first_name", "status"])]);
    let ask = |sort: &[&str], filter: Option<serde_json::Value>| Query {
        sort: sort.iter().map(|s| s.to_string()).collect(),
        filter,
        ..Query::default()
    };
    let refused = async |q: Query| s.users.list_by(&q, &who).await.map(|l| l.len()).err();
    for sort in [&["email"][..], &["-email"], &["first_name", "-email"]] {
        assert_eq!(
            refused(ask(sort, None)).await,
            Some(hidden("email")),
            "{sort:?}"
        );
        let sort: Vec<String> = sort.iter().map(|s| s.to_string()).collect();
        assert_eq!(s.users.list(&sort, &who).await.err(), Some(hidden("email")));
    }
    for filter in [
        serde_json::json!({"locked_until": {"_gt": 1}}),
        serde_json::json!({"_and": [{"status": {"_eq": "active"}}, {"locked_until": {"_gt": 1}}]}),
    ] {
        assert_eq!(
            refused(ask(&[], Some(filter))).await,
            Some(hidden("locked_until"))
        );
    }
    let own = serde_json::json!({"status": {"_eq": "active"}});
    assert_eq!(
        refused(ask(&["-status", "first_name"], Some(own))).await,
        None
    );
    // A name that is no field at all is not a hidden one: the sort says so, as before.
    assert!(matches!(
        refused(ask(&["nope"], None)).await,
        Some(ApiError::InvalidQuery(_))
    ));
}

// Closest test: `sorting_or_filtering_by_a_hidden_field_is_refused`, whose people all fit into one answer; this one reads pages of them.
#[tokio::test]
async fn people_are_answered_page_by_page_or_whole_or_not_at_all() {
    let (s, f, who) = project(&[None]);
    let read = async |limit: i64, page: Option<usize>, max: &str| {
        let q = Query {
            limit,
            limit_given: true,
            page,
            sort: vec!["-email".into()],
            max_limit: MaxLimit::from_text(Some(max)).unwrap(),
            ..Query::default()
        };
        let found = s.users.list_by(&q, &who).await;
        found.map(|l| l.into_iter().map(|p| p.user.id).collect::<Vec<_>>())
    };
    assert_eq!(read(-1, None, "2").await.unwrap(), ["r", "ann"]);
    assert_eq!(read(1, None, "1").await.unwrap(), ["r"]);
    // A page reads the roles of the people it shows and of nobody else (issue #1656).
    f.users.roles_read.lock().unwrap().clear();
    assert_eq!(read(1, Some(2), "1").await.unwrap(), ["ann"]);
    assert_eq!(*f.users.roles_read.lock().unwrap(), ["ann"]);
    let refused = read(-1, None, "1").await;
    assert!(
        matches!(refused, Err(ApiError::InvalidQuery(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn searching_does_not_match_on_a_hidden_field() {
    let (s, _, who) = project(&[Some(&["first_name"])]);
    let ids = async |search: Option<&str>| {
        let q = Query {
            search: search.map(String::from),
            ..Query::default()
        };
        let found = s.users.list_by(&q, &who).await.unwrap();
        assert!(found.iter().all(|p| p.user.email.is_empty()));
        found.into_iter().map(|p| p.user.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(Some("ann@example.com")).await, ids(None).await);
    assert_eq!(ids(Some("nobody@example.com")).await, ids(None).await);
}

#[tokio::test]
async fn users_me_is_not_limited() {
    let (s, _, who) = project(&[Some(&["first_name"])]);
    let me = s.users.me(&who).await.unwrap();
    assert_eq!(me.user.user.email, "reader@example.com");
    for own in [
        me.user,
        s.users.get("r", &who).await.unwrap(),
        s.users.seen("r", &who).await.unwrap(),
    ] {
        assert!(FIELDS.iter().all(|f| own.shows(f)));
        assert_eq!((own.user.status.as_str(), own.roles.len()), ("active", 3));
    }
}

#[tokio::test]
async fn where_a_person_is_signed_in_needs_the_whole_grant() {
    let every: &[&str] = &FIELDS;
    let (s, _, who) = project(&[Some(every)]);
    assert!(matches!(
        s.sessions.list_for("ann", &who).await,
        Err(ApiError::ForbiddenBecause(_))
    ));
    assert!(s.sessions.list_for("r", &who).await.is_ok(), "their own");
    let (s, _, who) = project(&[None]);
    assert!(s.sessions.list_for("ann", &who).await.is_ok());
    assert!(s.sessions.list_for("nobody", &who).await.is_err());
}

// Closest test: `sorting_or_filtering_by_a_hidden_field_is_refused`, which reads only whether a query is refused; this one reads the order of
// the people an allowed query gives (issue #1356), and needs people who are kept in another order than that of their ids.
#[tokio::test]
async fn the_order_of_the_list_says_nothing_of_a_hidden_address() {
    let order = async |columns: Option<&[&str]>, sort: &[&str]| {
        let (s, f, who) = project(&[columns]);
        // As the database gives them: by address, which is not the order of the ids.
        let zed = User {
            status: "suspended".into(),
            first_name: "Adam".into(),
            last_name: "Zuse".into(),
            ..user("c", "xavier@example.com")
        };
        f.users.add(zed, &[]);
        let zoe = User {
            first_name: "Zoe".into(),
            last_name: "Abel".into(),
            ..user("b", "yann@example.com")
        };
        f.users.add(zoe, &[]);
        let sort: Vec<String> = sort.iter().map(|s| s.to_string()).collect();
        let list = s.users.list(&sort, &who).await.unwrap();
        list.into_iter().map(|p| p.user.id).collect::<Vec<_>>()
    };
    let limited: Option<&[&str]> = Some(&["first_name", "status"]);
    assert_eq!(order(limited, &[]).await, ["ann", "b", "c", "r"]);
    // People with the same status stand by their ids too.
    assert_eq!(order(limited, &["status"]).await, ["ann", "b", "r", "c"]);
    assert_eq!(order(limited, &["-status"]).await, ["c", "ann", "b", "r"]);
    // Who may read the address gets the order of the repository, as before.
    for whole in [None, Some(&["email", "status"][..])] {
        assert_eq!(order(whole, &[]).await, ["r", "ann", "c", "b"]);
        assert_eq!(order(whole, &["status"]).await, ["r", "ann", "b", "c"]);
    }
    // Who has no name comes first.
    assert_eq!(order(None, &["first_name"]).await, ["r", "c", "ann", "b"]);
    assert_eq!(order(None, &["last_name"]).await, ["r", "b", "ann", "c"]);
}
