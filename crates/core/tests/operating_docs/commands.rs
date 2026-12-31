//! The checks of `docs/security/operating.md` that look for the server secret, carried out as they stand on the page (issue #1577): a
//! check that says "clean" without having searched is worse than none.
//!
//! `sudo` and `systemctl` are stand-ins, and a sleeping process with the variables of the case is the Headla that runs. The closest tests
//! are those of `operating_docs.rs`; they read the page and run nothing.

use super::point;
use headla_testroot::stand_in;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command};

const NOW: &str = "1f0c5e7a9b3d2846c1e0f7a8b5d49263";
const BEFORE: &str = "9a7b3c1d5e2f4860b8d6c4a2e0f13579";

/// A folder with the stand-ins and the backups, and the process that plays Headla.
struct Server {
    dir: PathBuf,
    headla: Child,
}

impl Server {
    fn new(name: &str, variables: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("operating-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("backups")).unwrap();
        let headla = Command::new("/bin/sleep")
            .arg("60")
            .env_clear()
            .envs(variables.iter().copied())
            .spawn()
            .unwrap();
        let server = Self { dir, headla };
        server.program("sudo", "exec \"$@\"");
        server.program("systemctl", &format!("echo {}", server.headla.id()));
        server
    }

    fn program(&self, name: &str, line: &str) {
        stand_in::program(&self.dir, name, line).unwrap();
    }

    fn backup(&self, file: &str, text: &str) {
        fs::write(self.dir.join("backups").join(file), text).unwrap();
    }

    /// What the check of the point prints, with the folder of the backups in the place of the real one.
    fn check(&self, name: &str) -> String {
        let text = point(name);
        let check = text.split("**Check:**").nth(1).unwrap_or_default();
        let block = check.split("```sh\n").nth(1).unwrap_or_default();
        let commands = block.split("```").next().unwrap_or_default();
        let backups = self.dir.join("backups");
        let commands = commands.replace("/var/backups/headla", &backups.to_string_lossy());
        let out = stand_in::shell(&self.dir, &commands).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.headla.kill();
        let _ = self.headla.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const CLEAN: &str = "No file holds a secret";
const FOUND: &str = "These files hold a secret";
const NOTHING: &str = "nothing to search for";

/// A file of the case `name` that holds `text`.
fn file_of(name: &str, text: &str) -> PathBuf {
    let file = std::env::temp_dir().join(format!("operating-keys-{}-{name}", std::process::id()));
    fs::write(&file, text).unwrap();
    file
}

/// The backup check says which file holds a secret, and "clean" only after a search.
fn assert_backups(server: &Server, holds: &str) {
    server.backup("notes.txt", "no secret, only a project and a # sign\n");
    let clean = server.check("backup");
    assert!(clean.contains(CLEAN) && !clean.contains(FOUND), "{clean}");
    server.backup("headla.env", &format!("SOME_NAME={holds}\n"));
    let found = server.check("backup");
    assert!(found.contains("backups/headla.env"), "{found}");
    assert!(!found.contains("notes.txt"), "{found}");
    assert!(found.contains(FOUND) && !found.contains(CLEAN), "{found}");
    assert!(!found.contains(holds), "the check prints the secret");
}

#[test]
fn the_backup_check_searches_the_current_and_the_previous_secrets() {
    let previous = format!("project, {BEFORE}");
    let variables = [
        ("HEADLA_SECRET", NOW),
        ("HEADLA_SECRET_PREVIOUS", previous.as_str()),
    ];
    assert_backups(&Server::new("current", &variables), NOW);
    assert_backups(&Server::new("previous", &variables), BEFORE);
}

#[test]
fn the_backup_check_searches_every_secret_of_the_keyring_file() {
    for (name, holds) in [("first", NOW), ("later", BEFORE)] {
        let keys = file_of(
            name,
            &format!("# the keys\n\n  {NOW} \r\nproject\n{BEFORE}\n"),
        );
        let path = keys.to_string_lossy().into_owned();
        assert_backups(&Server::new(name, &[("HEADLA_KEYRING_FILE", &path)]), holds);
        fs::remove_file(&keys).unwrap();
    }
}

/// Issue #1502: the current and the previous secrets can each stand in a file, with no line break at its end.
/// Closest test: `the_backup_check_searches_every_secret_of_the_keyring_file`; a keyring cannot be combined with these two.
#[test]
fn the_backup_check_searches_the_secrets_that_stand_in_files_of_their_own() {
    let now = file_of("one", NOW);
    let before = file_of("replaced", &format!("project,{BEFORE}"));
    let variables = [
        ("HEADLA_SECRET_FILE", &*now.to_string_lossy()),
        ("HEADLA_SECRET_PREVIOUS_FILE", &*before.to_string_lossy()),
    ];
    assert_backups(&Server::new("in-file", &variables), NOW);
    assert_backups(&Server::new("replaced-in-file", &variables), BEFORE);
    fs::remove_file(&now).unwrap();
    fs::remove_file(&before).unwrap();
}

#[test]
fn the_backup_check_never_says_clean_without_a_search() {
    let missing = [("HEADLA_KEYRING_FILE", "/nowhere/keys")];
    for (name, variables) in [("none", &[][..]), ("unreadable", &missing[..])] {
        let said = Server::new(name, variables).check("backup");
        assert!(said.contains(NOTHING) && !said.contains(CLEAN), "{said}");
    }
    let stopped = Server::new("stopped", &[("HEADLA_SECRET", NOW)]);
    stopped.program("systemctl", "echo 0");
    let said = stopped.check("backup");
    assert!(said.contains(NOTHING) && !said.contains(CLEAN), "{said}");
    let gone = Server::new("gone", &[("HEADLA_SECRET", NOW)]);
    fs::remove_dir_all(gone.dir.join("backups")).unwrap();
    // The file of the current secret was moved after the start; the previous one is known and no backup holds it.
    let moved = [
        ("HEADLA_SECRET_FILE", "/nowhere/secret"),
        ("HEADLA_SECRET_PREVIOUS", BEFORE),
    ];
    let moved = Server::new("moved", &moved);
    moved.backup("headla.env", &format!("SOME_NAME={NOW}\n"));
    for server in [gone, moved] {
        let said = server.check("backup");
        let unread = said.contains("Not everything could be read");
        assert!(unread && !said.contains(CLEAN), "{said}");
    }
}

/// The secret can stand in the systemd unit or in another file, so the running Headla is asked, not the settings file.
#[test]
fn the_secret_check_asks_the_running_headla() {
    const OWN: &str = "it is in the database";
    for variable in ["HEADLA_SECRET", "HEADLA_SECRET_FILE", "HEADLA_KEYRING_FILE"] {
        let said = Server::new(variable, &[(variable, NOW)]).check("server secret");
        assert!(said.contains("was given a secret"), "{said}");
        assert!(!said.contains(OWN) && !said.contains(NOW), "{said}");
    }
    for (name, variables) in [
        ("no-secret", &[][..]),
        ("empty", &[("HEADLA_SECRET", " ")][..]),
    ] {
        let said = Server::new(name, variables).check("server secret");
        assert!(said.contains(OWN), "{said}");
    }
    let stopped = Server::new("secret-stopped", &[]);
    stopped.program("systemctl", "echo 0");
    let said = stopped.check("server secret");
    assert!(
        said.contains("could not be read") && !said.contains(OWN),
        "{said}"
    );
}
