//! Every service function that asks for the right to change or remove people checks the account it changes (issue #1093) and, unless it is
//! listed as giving no way in, the right to change what the person signs in with (issue #1114), over the real tree and on planted text. Closest existing test: `limiter_calls.rs`, which also pairs a call with another one in the same
//! function; it reads a fixed list of files, while this rule finds the functions by the right they ask for, so a new one is read too.

use headla_arch::account_checks::{changers, stale_no_way_in, without_sign_in_check, Changer};
use headla_arch::source_scan::rust_sources;

const USERS: &str = "crates/services/src/users/mod.rs";

/// The functions of `all` that miss the check.
fn unchecked(all: &[Changer]) -> Vec<&str> {
    all.iter()
        .filter(|c| !c.checks)
        .map(|c| c.at.as_str())
        .collect()
}

#[test]
fn every_function_that_changes_people_checks_the_account() {
    let all = changers(&rust_sources());
    assert_eq!(unchecked(&all), Vec::<&str>::new());
    // The functions of today are found, so the rule does not pass by reading nothing.
    for (file, name) in [
        ("users/mod.rs", "update"),
        ("users/mod.rs", "delete"),
        ("users/invite.rs", "resend_invite"),
        ("users/lock.rs", "unlock"),
        ("auth/sessions.rs", "allow"),
        ("auth/twofactor/mod.rs", "reset"),
    ] {
        let path = format!("crates/services/src/{file}:");
        assert!(
            all.iter()
                .any(|c| c.at.starts_with(&path) && c.at.ends_with(&format!(" {name}"))),
            "{file} {name} is not read: {all:?}"
        );
    }
}

/// Every function that changes people either checks the right to what they sign in with or is listed with the reason it needs none, so a
/// new one fails until somebody decides.
#[test]
fn every_function_that_changes_what_a_person_signs_in_with_checks_the_right_to_their_roles() {
    let all = changers(&rust_sources());
    assert_eq!(without_sign_in_check(&all), Vec::<String>::new());
    assert_eq!(stale_no_way_in(&all), Vec::<String>::new());
    let mut checked: Vec<(&str, &str)> = all
        .iter()
        .filter(|c| c.checks_sign_in)
        .map(|c| (c.path.as_str(), c.name.as_str()))
        .collect();
    checked.sort();
    assert_eq!(
        checked,
        [
            ("crates/services/src/auth/twofactor/mod.rs", "reset"),
            ("crates/services/src/users/invite.rs", "resend_invite"),
            ("crates/services/src/users/mod.rs", "update"),
        ]
    );
}

#[test]
fn a_planted_function_without_the_sign_in_check_is_found() {
    let planted = r#"
impl UserService {
    async fn update(&self) {
        let a = self.require(acc, "headla:users", "update").await?;
        check_account(&a, acc, &roles)?;
        check_sign_in(&a, acc, &roles)?;
    }
    async fn delete(&self) {
        let a = self.require(acc, "headla:users", "delete").await?;
        check_account(&a, acc, &roles)?;
    }
    async fn unlock(&self) {
        let a = self.require(acc, "headla:users", "update").await?;
        // check_sign_in( is only named here, and `unlock` is let through in another file only
        check_account(&a, acc, &roles)?;
    }
}
"#;
    let all = changers(&[(USERS.to_string(), planted.to_string())]);
    assert_eq!(unchecked(&all), Vec::<&str>::new());
    assert_eq!(without_sign_in_check(&all), [format!("{USERS}:12 unlock")]);
    // `delete` is there and checks nothing, so its line of the list holds; the other two lines name functions that are not there.
    assert_eq!(
        stale_no_way_in(&all),
        [
            "crates/services/src/users/lock.rs unlock",
            "crates/services/src/auth/sessions.rs allow",
        ]
    );
}

#[test]
fn a_planted_function_without_the_check_is_found() {
    let planted = r#"
impl UserService {
    pub async fn list(&self) { self.require(acc, "headla:users", "select").await?; }
    async fn create(&self) { self.require(acc, "headla:users", "insert").await?; }
    async fn good(&self) {
        let a = self.require(acc, "headla:users", "delete").await?;
        check_account(&a, acc, &roles)?;
    }
    async fn bad(&self) {
        // check_account( is only named here
        self.require(acc, "headla:users", "update").await?;
    }
    async fn over_lines(&self) {
        a.can(
            acc,
            "headla:users",
            "delete",
        );
    }
    async fn reads_then_changes(&self) {
        self.require(acc, "headla:users", "select").await?;
        self.require(acc, "headla:users", privilege).await?;
    }
}
const HIDDEN: &str = "headla:users";
#[cfg(test)]
mod tests {
    fn in_a_test() { s.require(acc, "headla:users", "update"); }
}
"#;
    let sources = [
        (USERS.to_string(), planted.to_string()),
        (
            "crates/access/src/decide.rs".to_string(),
            "fn elsewhere() { a.can(c, \"headla:users\", \"update\"); }\n".to_string(),
        ),
    ];
    let all = changers(&sources);
    assert_eq!(
        unchecked(&all),
        [
            format!("{USERS}:9 bad"),
            format!("{USERS}:13 over_lines"),
            format!("{USERS}:20 reads_then_changes"),
            format!("{USERS}:25 HIDDEN"),
        ]
    );
    assert_eq!(all.len(), 5, "and `good`, which checks: {all:?}");
}
