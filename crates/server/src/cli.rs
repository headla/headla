//! Command-line arguments.

use headla::DEFAULT_PORT;

pub const USAGE: &str = "Headla headless CMS

USAGE:
  headla                      serve the API and the web admin on http://127.0.0.1:8800 (admin at /admin)
  headla serve                same as above
  headla worker               run only the background job workers (no web server); scale them apart
  headla --demo               also add demo content and demo logins to an empty database; the logins have
                              random passwords, shown once here (demo listens on 127.0.0.1 only)
  headla --demo --demo-public   let a demo listen on an address other machines can reach (--host)
  headla secret rotate        seal everything again under the current secret (see docs/connections.md)
  headla files take-over      make the folder or bucket of the files this project's, after the project was moved there
                              (docs/files.md); the clean-up then removes the files there it does not know
  headla project new-id       make this copy of a database a project of its own (docs/backups.md)
  headla db reset             development only (HEADLA_DEV=1): drop and recreate the database
  headla db reset --demo      same, then add demo content and demo logins
  headla --screenshot F.png   run headla-check: picture of the web admin (needs the headla-check binary)
  headla --self-test F.json   run headla-check's core loop (move, act, hud) in a few seconds (needs the
                              headla-check binary); the full self-test is `headla-check F.json`

ENVIRONMENT:
  DATABASE_URL     PostgreSQL (default postgres://postgres@localhost:5432/headla); add ?sslmode=require
                   (or verify-ca, verify-full) for TLS, see docs/connections.md
  DATABASE_CA_FILE a PEM file with the certificate authority to trust for TLS to PostgreSQL
  REDIS_URL        Redis cache (default redis://127.0.0.1:6379; rediss:// for TLS; Headla keeps
                   working without it)
  DB_SCHEMA        PostgreSQL schema to use (default: the server's default schema)
  HEADLA_SECRET    server secret, at least 32 random bytes, e.g. openssl rand -hex 32 (default: generated once and kept in the database)
  HEADLA_SECRET_PREVIOUS  the secrets HEADLA_SECRET replaced, newest first, separated by commas; `project` is the
                   one kept in the database. Data sealed with them still opens; `headla secret rotate` seals it again
  HEADLA_KEYRING_FILE  the same in a file: one secret a line, the first is current (instead of the two variables)
  <NAME>_FILE      for each variable that holds a secret (DATABASE_URL_FILE, REDIS_URL_FILE, HEADLA_SECRET_FILE, …):
                   a file with the value, instead of the variable (docs/connections.md)
  HEADLA_TLS_CERT  PEM file with the certificate chain: serve HTTPS (TLS 1.3 and 1.2); needs HEADLA_TLS_KEY
  HEADLA_TLS_KEY   PEM file with the private key; SIGHUP reads both files again
  HEADLA_ALLOW_PLAINTEXT  services (postgres, redis, smtp, links, listen) or hosts allowed to be reached without TLS;
                   anything else on another machine must be encrypted (see docs/connections.md)
  HEADLA_LOG_EXPORT_FILE  append every activity entry and security event to this file (JSON lines), a copy the
                   application cannot rewrite once sent (docs/security/logging.md)
  HEADLA_LOG_EXPORT_URL  the same to a webhook, signed with HEADLA_LOG_EXPORT_SECRET (32 characters or more)
  HEADLA_DEV       set to 1 to allow `headla db reset`
  HEADLA_DEMO      set to 1 for the same as --demo (never use it for a real project)
  HEADLA_DEMO_PASSWORD  one password of your own for the three demo logins instead of random ones;
                   it has to pass the password policy (15 characters, nothing predictable)
  HEADLA_WORKERS   set to 0 for the same as --no-workers
  HEADLA_PUBLIC_URL  the address of this server for links and provider redirects (default: the address it listens on)
  HEADLA_TRUSTED_PROXIES  reverse proxies to believe about the client address: addresses and CIDR ranges
                   (10.0.0.0/8, 192.168.1.5); empty trusts none, so their headers are ignored
  HEADLA_PROXY_HEADER  the one header those proxies write, the only one Headla reads: x-forwarded-for (default) or forwarded
  HEADLA_ALLOWED_ORIGINS  the websites whose pages may read the API in a browser, separated by commas
                   (https://www.example.com), or none (default: every website; never with the cookie)
  HEADLA_RATE_LIMIT  reads a minute one caller may make (default 600; 0 = no limit)
  HEADLA_RATE_LIMIT_WRITES  writes a minute one caller may make (default 120; 0 = no limit)
  HEADLA_QUERY_SECONDS  seconds one database query of a request may take (default 30; 1 to 86400)
  HEADLA_OUTBOUND_HOSTS  the hosts Headla may call, separated by commas, *.example.com for names below one (default every host)
  HEADLA_PWNED_URL  where the optional breached-password check asks (default https://api.pwnedpasswords.com)
  HEADLA_MAIL      set to log to write email to the log and a folder instead of sending (development)
  HEADLA_MAIL_DIR  that folder (default target/mail-outbox)
  HEADLA_MAIL_TEMPLATES  a folder of email template files that replace the built-in texts
  RUST_LOG         log filter (default warn,headla::security=info)

OPTIONS:
  --port <n>       port (default 8800)
  --host <addr>    address (default 127.0.0.1; 0.0.0.0 shares on the network and needs HEADLA_TLS_CERT or
                   HEADLA_TRUSTED_PROXIES, or `listen` in HEADLA_ALLOW_PLAINTEXT)
  --no-workers     serve only; leave the background jobs to `headla worker`
";

#[derive(Debug, PartialEq)]
pub enum Command {
    Serve {
        host: String,
        port: u16,
        demo: bool,
        /// A demo may listen beyond this machine (`--demo-public`).
        demo_public: bool,
        /// Run the job workers in this process too.
        workers: bool,
    },
    /// Run only the job workers.
    Worker,
    DbReset {
        demo: bool,
    },
    /// Seal everything again under the current key (`headla secret rotate`).
    SecretRotate,
    /// Make the place of the files this project's (`headla files take-over`).
    TakeOver,
    /// Give a copied project an id of its own (`headla project new-id`).
    NewProjectId,
    /// Run `headla-check` with these arguments.
    Check(Vec<String>),
    Help,
    Unknown(String),
}

/// `db reset` with its options (only `--demo`).
fn reset(rest: Vec<String>) -> Command {
    let mut demo = false;
    for a in rest {
        match a.as_str() {
            "--demo" => demo = true,
            other => return Command::Unknown(format!("db reset {other}")),
        }
    }
    Command::DbReset { demo }
}

/// `command` when the word `wanted`, and nothing more, follows `group`.
fn only(
    group: &str,
    wanted: &str,
    rest: impl Iterator<Item = String>,
    command: Command,
) -> Command {
    let rest: Vec<String> = rest.collect();
    if rest == [wanted] {
        command
    } else {
        Command::Unknown(format!("{group} {}", rest.join(" ")))
    }
}

pub fn parse(args: Vec<String>) -> Command {
    let mut host = "127.0.0.1".to_string();
    let mut port = DEFAULT_PORT;
    let mut demo = false;
    let mut demo_public = false;
    let mut workers = true;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "serve" => {}
            "worker" => return Command::Worker,
            "secret" | "secrets" => return only("secret", "rotate", it, Command::SecretRotate),
            "files" => return only("files", "take-over", it, Command::TakeOver),
            "project" => return only("project", "new-id", it, Command::NewProjectId),
            "db" => {
                return match it.next().as_deref() {
                    Some("reset") => reset(it.collect()),
                    other => Command::Unknown(format!("db {}", other.unwrap_or(""))),
                }
            }
            "--screenshot" | "--self-test" => {
                let mut rest = vec![a];
                rest.extend(it);
                return Command::Check(rest);
            }
            "--port" => {
                port = it
                    .next()
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(DEFAULT_PORT)
            }
            "--host" => host = it.next().unwrap_or(host),
            "--demo" => demo = true,
            "--demo-public" => demo_public = true,
            "--no-workers" => workers = false,
            "-h" | "--help" | "help" => return Command::Help,
            other => return Command::Unknown(other.to_string()),
        }
    }
    Command::Serve {
        host,
        port,
        demo,
        demo_public,
        workers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn commands() {
        assert_eq!(
            parse(args(&[])),
            Command::Serve {
                host: "127.0.0.1".into(),
                port: 8800,
                demo: false,
                demo_public: false,
                workers: true
            }
        );
        assert_eq!(
            parse(args(&["serve", "--port", "9000", "--host", "0.0.0.0"])),
            Command::Serve {
                host: "0.0.0.0".into(),
                port: 9000,
                demo: false,
                demo_public: false,
                workers: true
            }
        );
        assert_eq!(
            parse(args(&["--demo", "--port", "9100"])),
            Command::Serve {
                host: "127.0.0.1".into(),
                port: 9100,
                demo: true,
                demo_public: false,
                workers: true
            }
        );
        assert_eq!(
            parse(args(&["--demo", "--host", "0.0.0.0", "--demo-public"])),
            Command::Serve {
                host: "0.0.0.0".into(),
                port: 8800,
                demo: true,
                demo_public: true,
                workers: true
            }
        );
    }

    #[test]
    fn the_commands_of_two_words_are_commands_and_nothing_else_is() {
        assert_eq!(parse(args(&["secret", "rotate"])), Command::SecretRotate);
        assert_eq!(parse(args(&["secrets", "rotate"])), Command::SecretRotate);
        assert_eq!(parse(args(&["files", "take-over"])), Command::TakeOver);
        assert_eq!(parse(args(&["project", "new-id"])), Command::NewProjectId);
        for wrong in [
            &["files"][..],
            &["files", "new-id"],
            &["files", "take-over", "now"],
            &["project"],
            &["project", "take-over"],
        ] {
            assert_eq!(
                parse(args(wrong)),
                Command::Unknown([wrong[0], &wrong[1..].join(" ")].join(" "))
            );
        }
        assert!(matches!(parse(args(&["secret"])), Command::Unknown(_)));
        assert!(matches!(
            parse(args(&["secret", "show"])),
            Command::Unknown(_)
        ));
        assert!(matches!(
            parse(args(&["secret", "rotate", "now"])),
            Command::Unknown(_)
        ));
    }

    #[test]
    fn db_reset_and_unknown_options() {
        assert_eq!(
            parse(args(&["db", "reset"])),
            Command::DbReset { demo: false }
        );
        assert_eq!(
            parse(args(&["db", "reset", "--demo"])),
            Command::DbReset { demo: true }
        );
        assert!(matches!(
            parse(args(&["db", "reset", "--yolo"])),
            Command::Unknown(_)
        ));
        assert_eq!(
            parse(args(&["--self-test", "a.json"])),
            Command::Check(args(&["--self-test", "a.json"]))
        );
        assert!(matches!(parse(args(&["db", "drop"])), Command::Unknown(_)));
    }
}
