//! A start says when the account of `DATABASE_URL` has more rights than Headla needs, and nothing about the account of
//! `docs/connections.md` (issue #1504; OWASP ASVS 5.0.0 V13.2.2).
//!
//! A new file: the closest test is `a_start_warns_of_a_folder_of_files_that_is_open_to_others` in `binary.rs`, which reads the same output,
//! but its start ends before it reaches a database, and that file is at the limit of 300 lines.

// The throw-away PostgreSQL is started through `nice`, and Windows does not connect to 0.0.0.0.
#![cfg(unix)]

mod common;

use common::database_account::{a_start, about_the_account, said_by_a_start};
use headla_testroot::cluster::Cluster;

#[test]
fn a_start_names_the_rights_of_an_account_that_has_too_many() {
    let Some((cluster, documented)) = Cluster::owned_by_a_plain_user("account") else {
        return;
    };
    // The first start makes the tables, so it is the documented account that owns them.
    let said = said_by_a_start(&documented);
    assert_eq!(about_the_account(&said), Vec::<&str>::new(), "{said}");

    let said = said_by_a_start(&cluster.url("postgres", "127.0.0.1", "headla"));
    let [line] = about_the_account(&said)[..] else {
        panic!("one line for a database on this machine: {said}");
    };
    assert!(line.starts_with("note: "), "{line}");
    for part in [
        "\"postgres\"",
        "SUPERUSER and BYPASSRLS",
        "owner of its database",
        "CREATEROLE",
        "docs/connections.md",
    ] {
        assert!(line.contains(part), "no {part}: {line}");
    }

    let more = cluster.psql(&["ALTER ROLE headla BYPASSRLS"]);
    assert_eq!(more, Ok(()));
    // The system connects to 0.0.0.0 on this machine, and Headla takes every address that is not a loopback one for another machine.
    let said = said_by_a_start(&cluster.url("headla", "0.0.0.0", "headla"));
    let [warning, event] = about_the_account(&said)[..] else {
        panic!("a warning and an event for another machine: {said}");
    };
    assert!(warning.starts_with("warning: "), "{warning}");
    assert!(warning.contains("\"headla\" has BYPASSRLS,"), "{warning}");
    assert!(
        event.contains(
            "WARN headla::security: event=sys_database_account account=headla rights=BYPASSRLS"
        ),
        "{event}"
    );
}

/// Issue #1722: PostgreSQL's own `hostaddr` (in the address or as `PGHOSTADDR`) decides which machine is reached, whatever the host is
/// called. Beside the test above, which is at the length a test may have.
#[test]
fn a_start_judges_the_machine_that_hostaddr_names_not_the_host() {
    let Some((cluster, _)) = Cluster::owned_by_a_plain_user("hostaddr") else {
        return;
    };
    let here = cluster.url("postgres", "localhost", "headla");
    let there = format!("{here}?hostaddr=0.0.0.0");
    for (url, more) in [(&there, &[][..]), (&here, &[("PGHOSTADDR", "0.0.0.0")][..])] {
        let (code, said) = a_start(url, more);
        assert_eq!(code, Some(0), "{said}");
        let [warning, event] = about_the_account(&said)[..] else {
            panic!("a warning and an event for another machine ({more:?}): {said}");
        };
        assert!(warning.starts_with("warning: "), "{warning}");
        assert!(event.contains("event=sys_database_account"), "{event}");
        // The connection may be plain, which the operator allowed here: that is said of the machine reached too.
        assert!(said.contains("0.0.0.0 is not this machine"), "{said}");
    }
}

/// Issue #1722: the account is judged as soon as Headla is connected, so a start that fails later has said it. Beside the first test, in
/// which every start has to succeed.
#[test]
fn a_start_that_fails_after_it_connected_has_named_the_rights() {
    let Some((cluster, _)) = Cluster::owned_by_a_plain_user("fails") else {
        return;
    };
    // The database of `Cluster::psql`, so the test can break it.
    let url = cluster.url("postgres", "127.0.0.1", "postgres");
    said_by_a_start(&url);
    let broken = cluster.psql(&["ALTER TABLE headla_row_policies RENAME TO gone"]);
    assert_eq!(broken, Ok(()));
    let (code, said) = a_start(&url, &[]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("headla_row_policies"), "{said}");
    let [line] = about_the_account(&said)[..] else {
        panic!("one line about the account: {said}");
    };
    assert!(line.contains("SUPERUSER and BYPASSRLS"), "{line}");
}

/// Issue #1800: a migration can fail for want of another right while the account also lacks the roles of Headla. The start then names the
/// roles, and the log keeps what PostgreSQL said. Beside the test above, whose account is a superuser and lacks no role. The closest test of
/// the sentence, `a_database_owner_who_is_no_superuser_starts_a_project` of `headla-db`, cannot read the log.
#[test]
fn a_start_that_names_the_missing_roles_logs_the_error_of_the_migration() {
    let Some((cluster, documented)) = Cluster::owned_by_a_plain_user("denied") else {
        return;
    };
    // The first project makes the roles, which the user of the second one may then not use.
    said_by_a_start(&documented);
    let second = [
        "CREATE ROLE shop LOGIN CREATEROLE",
        "CREATE DATABASE shop OWNER shop",
        "\\connect shop",
        "REVOKE USAGE ON LANGUAGE plpgsql FROM PUBLIC",
    ];
    assert_eq!(cluster.psql(&second), Ok(()));

    let (code, said) = a_start(&cluster.url("shop", "127.0.0.1", "shop"), &[]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("a superuser has to run: GRANT"), "{said}");
    let cause = "permission denied for language plpgsql";
    let logged = said.lines().find(|l| l.contains(cause));
    assert!(logged.is_some_and(|l| l.contains(" WARN ")), "{said}");
}
