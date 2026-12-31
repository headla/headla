//! The move to a new database account and the second project on one Redis, as `docs/connections.md`,
//! `docs/backups.md` and `docs/install.md` describe them (issues #1737 and #1455).
//!
//! These tests were in `connections_docs.rs`, which reached 298 lines; they moved here unchanged so that
//! the nginx test there can grow (issue #2037).

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod docs_common;

use docs_common::{flat, section_of};

/// The text of the guide between the heading `start` and the next heading of the same level or higher.
fn section(start: &str) -> String {
    section_of("docs/connections.md", start)
}

// Follow-ups of the review of #1708 (issue #1737). The closest tests are the ones above, which also hold a part of a
// page to its facts; the parts here are in `backups.md` and in another part of `connections.md`.

#[test]
fn the_backup_page_backs_up_before_the_move_and_leaves_the_superuser_afterwards() {
    let part = flat(&section_of("docs/backups.md", "### Back up containers"));
    assert!(part.contains("back up with `-U headla`"), "{part}");
    assert!(
        part.contains("until you [leave it](connections.md#leave-a-superuser)"),
        "{part}"
    );
    assert!(
        part.contains("write `-U postgres` in the commands of a later restore"),
        "{part}"
    );
    assert!(
        !part.contains("before you go on"),
        "the circular wording is gone"
    );
}

#[test]
fn a_backup_made_as_postgres_is_given_back_to_the_new_account() {
    let part = flat(&section("### Leave a superuser"));
    assert!(
        part.contains("A backup made with the old account"),
        "{part}"
    );
    // `move.sql` makes the account only when it is missing, so it can run again after a restore.
    assert!(
        part.contains("WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'headla')"),
        "{part}"
    );
    assert!(
        part.contains("write `move.sql` again as in step 2"),
        "{part}"
    );
    assert!(!part.contains("Run step 2 again"), "{part}");
}

#[test]
fn the_ways_cover_containers_that_connect_as_postgres_and_a_container_without_compose() {
    let part = flat(&section("### Leave a superuser"));
    assert!(part.contains("| `postgres`, in containers ("), "{part}");
    assert!(
        part.contains(
            "`docker exec -i db psql -U postgres -d headla -v ON_ERROR_STOP=1 < move.sql`"
        ),
        "{part}"
    );
    assert!(
        part.contains("`docker exec -i db psql -U postgres -v ON_ERROR_STOP=1`"),
        "{part}"
    );
}

#[test]
fn an_old_env_file_is_given_the_values_it_lacks() {
    let part = flat(&section_of(
        "docs/backups.md",
        "### Restore with the compose file",
    ));
    assert!(part.contains("has no `DB_ADMIN_PASSWORD`"), "{part}");
    assert!(
        part.contains(
            r#"cd /opt/headla && printf '\nDB_ADMIN_PASSWORD=%s\n' "$(openssl rand -hex 24)" >> .env"#
        ),
        "{part}"
    );
    assert!(part.contains("`CACHE_PASSWORD`"), "{part}");
}

#[test]
fn a_restore_container_is_made_without_a_postgres_user_setting() {
    let part = flat(&section_of("docs/backups.md", "### Restore containers"));
    assert!(part.contains("without `POSTGRES_USER`"), "{part}");
    assert!(part.contains("already exists"), "{part}");
}

#[test]
fn only_the_log_lines_of_the_last_start_count_after_the_move() {
    let part = flat(&section("### Leave a superuser"));
    assert!(
        part.contains("stands above its own line *Headla is running*"),
        "{part}"
    );
    assert!(
        !part.contains("after the last *Headla is running*"),
        "{part}"
    );
    assert!(part.contains("docker compose logs --since"), "{part}");
}

#[test]
fn the_move_names_the_settings_the_passwords_and_the_counts_of_every_case() {
    let part = flat(&section("### Leave a superuser"));
    for fact in [
        "in the first three cases Headla gets a new account",
        "cd /opt/headla && . ./.env",
        "DB_PASSWORD=$(openssl rand -hex 24)",
        "`DB_ADMIN_PASSWORD`",
        "ALTER ROLE postgres PASSWORD '$DB_ADMIN_PASSWORD'",
        "(umask 077; docker inspect",
    ] {
        assert!(part.contains(fact), "missing: {fact}: {part}");
    }
}

/// Another file can name other volumes: `docker compose up -d` then starts a new, empty database.
#[test]
fn a_compose_file_of_ones_own_is_kept_and_only_its_address_changes() {
    let part = flat(&section("### Leave a superuser"));
    let own = part.find(
        "With a compose file of your own (one that is not from the installation page), keep it",
    );
    let ours = part.find("write the present [compose file]");
    assert!(
        own.is_some() && own < ours,
        "it is told before the other file: {part}"
    );
    for fact in [
        "keep it: another file can have other volume names",
        "Change only the user and the password in `DATABASE_URL`",
        "leave the volumes, the image of PostgreSQL",
        "With the file of the installation page, write the present",
        // Not the password of `postgres`, which such a file can call `DB_PASSWORD`.
        "because that can be the password of `postgres`",
        "postgres://headla:${HEADLA_DB_PASSWORD}@",
    ] {
        assert!(part.contains(fact), "missing: {fact}: {part}");
    }
}

/// The passwords of the move reach neither a file that others can read nor the list of processes, and the line before them stays whole.
#[cfg(unix)]
#[test]
fn the_passwords_of_the_move_stay_private() {
    use std::os::unix::fs::PermissionsExt;
    let part = section("### Leave a superuser");
    let command = part
        .lines()
        .map(str::trim)
        .find(|l| l.contains("HEADLA_DB_PASSWORD=%s"))
        .expect("the command that keeps the new password");
    let dir = std::env::temp_dir().join(format!("headla-move-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let env = dir.join(".env");
    // A file that everybody can read and whose last line has no end, as an editor can leave it.
    std::fs::write(&env, "HEADLA_SECRET=abc").expect("written");
    std::fs::set_permissions(&env, std::fs::Permissions::from_mode(0o644)).expect("opened");
    let done = std::process::Command::new("sh")
        .args(["-c", command])
        .env("DB_PASSWORD", "s3cret")
        .current_dir(&dir)
        .status()
        .expect("sh runs");
    assert!(done.success());
    let kept = std::fs::read_to_string(&env).expect("read");
    let lines: Vec<_> = kept.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines, ["HEADLA_SECRET=abc", "HEADLA_DB_PASSWORD=s3cret"]);
    let mode = env.metadata().expect("there").permissions().mode();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(mode & 0o777, 0o600);

    // The other passwords are added to such a file in the same way.
    assert!(!part.contains("echo \"DB_ADMIN_PASSWORD"), "{part}");

    // An argument of a command stands in the list of processes; the text a command reads does not.
    for line in part.lines().filter(|l| l.contains("psql")) {
        assert!(!line.contains("PASSWORD"), "{line}");
    }
}

/// Two projects on one Redis share the cache: one could answer with the content of the other (issue #1455). The commands of the page are
/// carried out on a copy of the settings that Ubuntu installs. Closest test: `a_compose_file_of_ones_own_is_kept_and_only_its_address_changes`;
/// it reads the words of another page and runs nothing.
#[cfg(target_os = "linux")]
#[test]
fn a_second_project_gets_a_redis_of_its_own() {
    use headla_testroot::stand_in;
    let part = section_of(
        "docs/install.md",
        "#### A second project on the same PostgreSQL server",
    );
    let dir = std::env::temp_dir().join(format!("second-redis-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let first = "port 6379\npidfile /run/redis/redis-server.pid\nlogfile /var/log/redis/redis-server.log\ndir /var/lib/redis\n";
    std::fs::write(dir.join("redis.conf"), first).unwrap();
    stand_in::program(&dir, "sudo", "exec \"$@\"").unwrap();
    stand_in::program(&dir, "systemctl", "echo \"$@\"").unwrap();
    stand_in::program(&dir, "install", "echo \"$@\"").unwrap();
    let block = part.split("```sh\n").nth(1).unwrap_or_default();
    let commands = block.split("```").next().unwrap_or_default();
    let commands = commands.replace("/etc/redis", &dir.to_string_lossy());
    let out = stand_in::shell(&dir, &commands).output().unwrap();
    let second = std::fs::read_to_string(dir.join("redis-shop.conf")).unwrap_or_default();
    let kept = std::fs::read_to_string(dir.join("redis.conf")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let expected = "port 6380\npidfile /run/redis-shop/redis-server.pid\nlogfile /var/log/redis/redis-server-shop.log\ndir /var/lib/redis/shop\n";
    assert_eq!(second, expected);
    assert_eq!(kept, first, "the Redis of the first project stays");
    let started = String::from_utf8_lossy(&out.stdout);
    let expected =
        "-d -o redis -g redis -m 750 /var/lib/redis/shop\nenable --now redis-server@shop\n";
    assert_eq!(started, expected);
    assert!(part.contains("`REDIS_URL=redis://127.0.0.1:6380`"));
}
