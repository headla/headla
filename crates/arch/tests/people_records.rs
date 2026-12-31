//! Issue #1142: a full record of a person leaves only through the people service, over the real tree and on planted text.
//! Closest existing test: `account_checks.rs`, which reads the same service for the right to change people; it finds functions by the right
//! they ask for, and a read past the people service asks for none.

use headla_arch::people_records::{account_readers, offenders};
use headla_arch::source_scan::rust_sources;

#[test]
fn people_records_leave_only_through_the_people_service() {
    let sources = rust_sources();
    assert_eq!(offenders(&sources), Vec::<String>::new());
    // The readers of today are found, so the rule does not pass by reading nothing.
    let readers = account_readers(&sources);
    for file in [
        "auth/sessions.rs",
        "auth/providers/engine.rs",
        "access/two_factor.rs",
    ] {
        let path = format!("crates/services/src/{file}");
        assert!(
            readers.contains(&path.as_str()),
            "{file} is not read: {readers:?}"
        );
    }
}

/// What the rule says of one file `path` that holds `code`.
fn said(path: &str, code: &str) -> Vec<String> {
    offenders(&[(path.to_string(), code.to_string())])
}

#[test]
fn a_planted_read_past_the_people_service_is_found() {
    let items = "crates/services/src/items/authors.rs";
    for (code, call) in [
        ("fn a() { self.users.get(id).await }", "users.get("),
        (
            "fn a() { repos\n    .users\n    .list()\n    .await }",
            "users.list(",
        ),
        (
            "fn a() { UserRepository::get(&*people, id) }",
            "UserRepository::get(",
        ),
        (
            "fn a() { UserRepository::list(&*people) }",
            "UserRepository::list(",
        ),
        ("fn a() { account_of(&*people, id).await }", "account_of("),
        // Issue #1356: the two other ways to a whole person.
        (
            "fn a() { services\n    .users\n    .find(id)\n    .await }",
            "users.find(",
        ),
        ("fn a() { UserService::find(&s, id) }", "UserService::find("),
        (
            "fn a() { self.users.by_email(address).await }",
            "users.by_email(",
        ),
        (
            "fn a() { UserRepository::by_email(&*people, address) }",
            "UserRepository::by_email(",
        ),
    ] {
        assert_eq!(
            said(items, code),
            [format!("{items} calls {call})")],
            "{code}"
        );
    }
}

/// Split from `a_planted_read_past_the_people_service_is_found`, whose cases are all of one file: sign-in and the controllers have rules of
/// their own, and one test of both is longer than a function may be.
#[test]
fn sign_in_and_the_controllers_are_refused_other_calls() {
    // Sign-in may read the account, and only through the one function.
    let auth = "crates/services/src/auth/methods/new.rs";
    assert_eq!(
        said(auth, "fn a() { account_of(&*people, id).await }"),
        Vec::<String>::new()
    );
    assert_eq!(
        said(auth, "fn a() { users.get(id) }"),
        [format!("{auth} calls users.get()")]
    );
    // Sign-in finds a person by the address they type; the second factor of the access rules has no such need.
    let by_address = "fn a() { users.by_email(typed); users.find(id) }";
    assert_eq!(said(auth, by_address), Vec::<String>::new());
    let factor = "crates/services/src/access/two_factor.rs";
    assert_eq!(
        said(factor, by_address),
        [
            format!("{factor} calls users.find()"),
            format!("{factor} calls users.by_email()")
        ]
    );
    let answer = "crates/api/src/users/handlers.rs";
    let code = "fn a() { s.services\n.users\n.find(&id).await }";
    assert_eq!(said(answer, code), [format!("{answer} calls users.find()")]);
    assert_eq!(
        said(answer, "fn a() { UserService::find(&s.users, &id).await }"),
        [format!("{answer} calls UserService::find()")]
    );
    assert_eq!(
        said(answer, "fn a() { s.services.users.get(&id, &acc).await }"),
        Vec::<String>::new()
    );
}

#[test]
fn a_read_that_hands_out_nobody_is_let_through() {
    let items = "crates/services/src/items/authors.rs";
    for code in [
        "// self.users.get(id) is only named here\nfn a() {}",
        "fn a() { all_users.get(0) }",
        "fn a() { users.getter(0); users.roles(id) }",
        "fn a() { all_users.find(0); users.finder(0); people.iter().find(|p| p.id == id) }",
        "#[cfg(test)]\nmod tests {\n    fn a() { f.users.get(id); }\n}\n",
    ] {
        assert_eq!(said(items, code), Vec::<String>::new(), "{code}");
    }
    let code = "fn a() { self.users.get(id); self.users.list(); account_of(u, id); users.find(id); users.by_email(a) }";
    assert_eq!(
        said("crates/services/src/users/new.rs", code),
        Vec::<String>::new()
    );
    assert_eq!(
        said("crates/db/src/seed.rs", code),
        Vec::<String>::new(),
        "another layer"
    );
}
