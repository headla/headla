//! A machine with the two files of the install page and a PostgreSQL that plays the container `db`.

use super::Files;
use crate::common::database_account::{about_the_account, said_by_a_start};
use headla_testroot::cluster::Cluster;
use headla_testroot::stand_in;
use std::fs;
use std::path::PathBuf;

/// Only a command that runs in a container does something: its options, and the name of the container or the service, are left out.
const DOCKER: &str = r#"[ "$1" = compose ] && shift
[ "$1" = exec ] || exit 0
shift
while [ "${1#-}" != "$1" ]; do shift; done
shift"#;

/// `sudo -u postgres` makes `postgres` the account that PostgreSQL's programs connect with.
const SUDO: &str = r#"[ "$1" = -u ] && { export PGUSER="$2"; shift 2; }"#;

/// As the image of PostgreSQL has it: no password inside the container, and one for every connection over the network.
const HBA: &str = "local all all trust\nhost all all all scram-sha-256\n";

/// A machine with the two files of the install page and an empty PostgreSQL, whose first account is the superuser `postgres`.
pub struct Machine {
    dir: PathBuf,
    pub files: Files,
    pub cluster: Cluster,
}

impl Machine {
    pub fn new(name: &str) -> Option<Self> {
        let cluster = Cluster::start(name, |dir| {
            let hba = dir.join("hba.conf");
            fs::write(&hba, HBA).map_err(|e| e.to_string())?;
            Ok(format!("hba_file = '{}'", hba.display()))
        })?;
        let dir = cluster.file("machine");
        let files = Files::written_in(&dir);
        let inside = cluster.inside();
        for (program, before) in [("docker", DOCKER), ("sudo", SUDO)] {
            let line = format!("{before}\n{inside}\nexec \"$@\"");
            stand_in::program(&dir, program, &line).unwrap();
        }
        fs::create_dir_all(dir.join("backup")).unwrap();
        Some(Self {
            dir,
            files,
            cluster,
        })
    }

    /// A machine whose database has had its first start.
    pub fn started(name: &str) -> Option<Self> {
        let machine = Self::new(name)?;
        machine.first_start();
        Some(machine)
    }

    /// Carry out commands in the folder of the two files; what they print.
    pub fn run(&self, commands: &str) -> String {
        let (dir, home) = (self.dir.display(), self.dir.join("headla"));
        let commands = commands.replace("/opt/headla", &home.to_string_lossy());
        let commands = format!(
            "set -e\ncd '{}'\nBACKUP='{dir}/backup'\n{commands}",
            home.display()
        );
        let out = stand_in::shell(&self.dir, &commands).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{commands}\n{errors}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// What the image does at the first start: the file of `/docker-entrypoint-initdb.d`, as its superuser and with its variables.
    fn first_start(&self) {
        let service = self.files.service("db");
        assert!(!service.contains("POSTGRES_USER"), "{service}");
        assert!(service.contains("source: account\n"), "{service}");
        assert!(service.contains("target: /docker-entrypoint-initdb.d/account.sql"));
        let own = self.files.variable("db", "POSTGRES_PASSWORD");
        assert_ne!(own, self.files.variable("db", "DB_PASSWORD"));
        fs::write(self.dir.join("account.sql"), self.files.config("account")).unwrap();
        let variables = self.files.variables("db");
        let given = variables.iter().map(|(n, v)| format!("export {n}='{v}'\n"));
        self.run(&format!(
            "{}docker exec db psql -U postgres -v ON_ERROR_STOP=1 --no-psqlrc -f '{}/account.sql'",
            given.collect::<String>(),
            self.dir.display()
        ));
    }

    /// The `DATABASE_URL` of the file, which names the container `db`, with the address of this test.
    pub fn url(&self) -> String {
        let url = self.files.variable("headla", "DATABASE_URL");
        assert!(url.contains("@db:5432/"), "{url}");
        url.replace("db:5432", &self.cluster.address())
    }

    /// Start Headla with that address; what it says about the account.
    pub fn start(&self) -> Vec<String> {
        let said = said_by_a_start(&self.url());
        about_the_account(&said)
            .iter()
            .map(|l| l.to_string())
            .collect()
    }

    /// The database `headla` as text: every table with its owner, its rights and its rows, or without rows with `--schema-only`.
    pub fn dump(&self, options: &str) -> String {
        let dump = self.run(&format!(
            "docker exec db pg_dump -U postgres {options} headla"
        ));
        // `restrict` has a word that is new in every dump, and the name of a search index one that is new in every project.
        let new = [
            "\\restrict",
            "\\unrestrict",
            "-- Name: headla_trgm_",
            "CREATE INDEX headla_trgm_",
        ];
        let same = dump
            .lines()
            .filter(|l| !new.iter().any(|n| l.starts_with(n)));
        same.collect::<Vec<_>>().join("\n")
    }

    /// Make a table with one row as the user `user`.
    pub fn write_a_note(&self, user: &str) {
        self.run(&format!(
            "docker exec -i db psql -U {user} -d headla <<SQL
CREATE TABLE notes (id serial PRIMARY KEY, text text);
INSERT INTO notes (text) VALUES ('kept');
SQL"
        ));
    }

    /// Take the backup of this machine to another one.
    pub fn hand_over(&self, to: &Machine) {
        let file = "backup/database.dump";
        fs::copy(self.dir.join(file), to.dir.join(file)).unwrap();
    }
}

/// The two dumps have the same lines; a failure shows only those that differ.
#[track_caller]
pub fn assert_same(found: &str, expected: &str) {
    let only = |a: &str, b: &str| -> Vec<String> {
        let b: Vec<&str> = b.lines().collect();
        let lines = a.lines().filter(|l| !b.contains(l));
        lines.map(String::from).collect()
    };
    let (more, less) = (only(found, expected), only(expected, found));
    assert_eq!((more, less), (NOTHING, NOTHING), "found only, missing");
    assert!(found == expected, "the same lines in another order");
}

pub const NOTHING: Vec<String> = Vec::new();
