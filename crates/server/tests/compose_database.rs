//! The database of the `compose.yaml` of `docs/install.md`: Headla gets the account of `docs/connections.md`, which is no superuser, and the
//! commands for containers of the other pages work with it (issue #1708; OWASP ASVS 5.0.0 V13.2.2).
//!
//! No container runs here. A PostgreSQL of the test's own is the container `db`: it carries out the file that `compose.yaml` puts into
//! `/docker-entrypoint-initdb.d`, as the image does at its first start, and `docker … exec` is a stand-in that runs the command beside it.
//! A new file: the closest test is `the_compose_file_gives_redis_a_password_that_headla_uses` in `compose.rs`, which skips a machine
//! without Redis and starts Headla on the shared server, where the account of the file does not exist.
#![cfg(unix)]

mod common;

use common::compose::machine::{assert_same, Machine, NOTHING};
use common::compose::sessions::account_line;
use common::compose::{example, page};
use common::database_account::said_by_a_start;

#[test]
fn a_start_with_the_compose_file_says_nothing_about_the_database_account() {
    let Some(machine) = Machine::started("compose") else {
        return;
    };
    assert_eq!(machine.start(), NOTHING);
    // The password of the file is asked for: PostgreSQL refuses another one.
    let password = machine.files.variable("db", "DB_PASSWORD");
    let wrong = machine.url().replace(&password, "wrong");
    let refused = machine.run(&format!(
        "docker exec db psql '{wrong}' -c 'SELECT 1' 2>&1 || true"
    ));
    assert!(
        refused.contains("password authentication failed"),
        "{refused}"
    );

    let operating = page("docs/security/operating.md");
    let check = example(&operating, "## With containers", "rolsuper");
    // A session that ends late, as one of the start above does on a busy server: the check has a second line until it is gone.
    machine.run(&format!(
        "docker exec db psql '{}' -c 'SELECT 1' -c 'SELECT pg_sleep(3)' > late.txt 2>&1 &
for i in $(seq 500); do [ -s late.txt ] && break; sleep 0.2; done",
        machine.url()
    ));
    let line = account_line(&machine, &check, "headla").unwrap();
    assert!(line.contains("headla") && !line.contains("| t"), "{line}");
    // A session that PostgreSQL refuses: the error says why.
    let refused = account_line(&machine, &check, "nobody").unwrap_err();
    assert!(
        refused.contains("SESSION NEVER SEEN")
            && refused.contains("role \"nobody\" does not exist"),
        "{refused}"
    );

    // `sed -i` is written for Linux, the system of the page.
    if cfg!(target_os = "linux") {
        let part = |text: &str| example(&operating, "## With containers", text);
        machine.run(&[part("NEW="), part("sed -i")].join("\n"));
        assert_ne!(machine.files.variable("db", "DB_PASSWORD"), password);
        assert_eq!(machine.start(), NOTHING, "with the new password");
    }
}

#[test]
fn a_backup_of_the_compose_file_comes_back_with_the_commands_for_containers() {
    let backups = page("docs/backups.md");
    let Some(old) = Machine::started("compose-old") else {
        return;
    };
    assert_eq!(old.start(), NOTHING);
    old.write_a_note("headla");
    old.run(
        &example(&backups, "### Back up containers", "pg_dump")
            .replace("docker run", ": docker run")
            .replace("> \"$BACKUP/files.tar\"", ""),
    );
    let saved = old.dump("");
    assert!(
        saved.contains("OWNER TO headla;") && saved.contains("kept"),
        "{saved}"
    );

    let load = example(&backups, "### Restore containers", "pg_restore");
    // The compose file has made the account and the database already.
    let new = Machine::started("compose-new").unwrap();
    old.hand_over(&new);
    new.run(&example(
        &backups,
        "### Restore with the compose file",
        "exec -i headla-db-1",
    ));
    new.run(&load);
    assert_same(&new.dump(""), &saved);
    assert_eq!(new.start(), NOTHING);

    // A container `db` with nothing in it.
    let plain = Machine::new("compose-plain").unwrap();
    old.hand_over(&plain);
    plain.run(&example(
        &backups,
        "### Restore containers",
        "CREATE ROLE headla LOGIN",
    ));
    plain.run(&load);
    assert_same(&plain.dump(""), &saved);

    // Back on the same server, over a table that was written after the backup.
    old.run("docker exec db psql -U headla -c 'CREATE TABLE later (id int)'");
    old.run(&example(
        &backups,
        "## Go back on the same server",
        "docker exec -i db",
    ));
    old.run(&load);
    assert_same(&old.dump(""), &saved);
    assert_eq!(old.start(), NOTHING);
}

/// A project made with a superuser gets the account of the page, and then has the same tables, owners and rights as a new one.
#[test]
fn a_project_of_a_superuser_moves_to_an_account_of_its_own() {
    let connections = page("docs/connections.md");
    let part = |text: &str| example(&connections, "### Leave a superuser", text);
    let Some(new) = Machine::started("move-new") else {
        return;
    };
    assert_eq!(new.start(), NOTHING);
    new.write_a_note("headla");
    let expected = new.dump("--schema-only");

    // The compose file of before: the image was told to name its first account `headla`.
    let old = Machine::new("move-compose").unwrap();
    let password = old.files.variable("db", "DB_PASSWORD");
    old.run(&format!(
        "docker exec db psql -U postgres -c 'CREATE ROLE other LOGIN SUPERUSER'
docker exec db psql -U other -d postgres -c 'ALTER ROLE postgres RENAME TO headla'
docker exec -i db psql -U headla -d postgres <<SQL
DROP ROLE other;
ALTER ROLE headla PASSWORD '{password}';
CREATE DATABASE headla;
SQL"
    ));
    let said = old.start().join("\n");
    assert!(
        said.contains("\"headla\" has SUPERUSER and BYPASSRLS"),
        "{said}"
    );
    old.write_a_note("headla");
    let write = part("> move.sql");
    let inside = part("docker compose exec -T db psql -U postgres -d headla");
    // One terminal: the second example uses the password that the first one has read from `.env`.
    old.run(&[part("RENAME TO postgres"), write.clone(), inside].join("\n"));
    assert_eq!(old.start(), NOTHING);
    assert_same(&old.dump("--schema-only"), &expected);
    assert!(old.dump("").contains("\tkept\n"));

    // A PostgreSQL beside Headla, used with its account `postgres`.
    let host = Machine::new("move-host").unwrap();
    host.run("docker exec -i db psql -U postgres <<SQL\nALTER ROLE postgres PASSWORD 'first';\nCREATE DATABASE headla;\nSQL");
    let first = format!(
        "postgres://postgres:first@{}/headla",
        host.cluster.address()
    );
    let said = said_by_a_start(&first);
    assert!(
        said.contains("\"postgres\" has SUPERUSER and BYPASSRLS"),
        "{said}"
    );
    host.write_a_note("postgres");
    let password = format!("DB_PASSWORD={}", host.files.variable("db", "DB_PASSWORD"));
    host.run(&[password, write, part("sudo -u postgres psql -d headla")].join("\n"));
    assert_eq!(host.start(), NOTHING);
    assert_same(&host.dump("--schema-only"), &expected);
    assert!(host.dump("").contains("\tkept\n"));

    // Another superuser than the first account of the server.
    new.run("docker exec db psql -U postgres -c 'ALTER ROLE headla SUPERUSER BYPASSRLS'");
    assert_eq!(new.start().len(), 1);
    new.run(&example(
        &connections,
        "#### Take the rights away",
        "NOSUPERUSER",
    ));
    assert_eq!(new.start(), NOTHING);
}

/// A backup made as `postgres` is restored after the move: the page's ownership commands give the tables to `headla` again
/// (the closest test is `a_project_of_a_superuser_moves_to_an_account_of_its_own`, which stops after the move).
#[test]
fn a_backup_of_the_old_account_is_given_back_to_the_new_one_after_a_restore() {
    let connections = page("docs/connections.md");
    let backups = page("docs/backups.md");
    let part = |text: &str| example(&connections, "### Leave a superuser", text);
    let Some(old) = Machine::started("move-back") else {
        return;
    };
    let password = old.files.variable("db", "DB_PASSWORD");
    // The first start makes the three roles of Headla.
    assert_eq!(old.start(), NOTHING);
    old.write_a_note("headla");
    let saved = old.dump("--schema-only");
    let move_it = [
        format!("DB_PASSWORD={password}"),
        part("> move.sql"),
        part("docker compose exec -T db psql -U postgres -d headla"),
    ]
    .join("\n");
    let owner = "docker exec db psql -U postgres -d headla -Atc \"SELECT tableowner FROM pg_tables WHERE tablename = 'notes'\"";
    // A backup made by the administrator, which then owns the tables.
    old.run("docker exec db psql -U postgres -d headla -c 'ALTER TABLE notes OWNER TO postgres'");
    old.run(
        &example(&backups, "### Back up containers", "pg_dump")
            .replace("docker run", ": docker run")
            .replace("> \"$BACKUP/files.tar\"", ""),
    );
    old.run("docker exec db psql -U postgres -d headla -c 'ALTER TABLE notes OWNER TO headla'");
    // Go back on the same server: restore as `postgres`, then carry out the ownership commands of the page again.
    old.run(&example(
        &backups,
        "## Go back on the same server",
        "docker exec -i db",
    ));
    old.run(&example(&backups, "### Restore containers", "pg_restore"));
    assert_eq!(
        old.run(owner).trim(),
        "postgres",
        "the restore gives the table to its old owner"
    );
    old.run(&move_it);
    assert_eq!(old.run(owner).trim(), "headla");
    assert_eq!(old.start(), NOTHING);
    assert_same(&old.dump("--schema-only"), &saved);
    assert!(old.dump("").contains("\tkept\n"));
}
