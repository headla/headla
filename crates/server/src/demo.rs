//! Demo mode of the server (issue #102): where the demo passwords come from, who may reach a
//! demo, and how the logins are shown once in the terminal.
//!
//! A demo project holds three logins, one of them an administrator. Its passwords are random per
//! install (`headla_core::demo`), so there is no password to find in the source, the README or the
//! docs (CWE-1392, ETSI EN 303 645 provision 5.1, ASVS V6.3.2). A demo also listens on the local
//! machine only, unless the person says `--demo-public`: a project with demo logins on an open
//! address is the situation default credentials made dangerous.

use crate::output::say;
use crate::{stop, Config, StartError};
use headla_core::DemoPasswords;
use headla_services::Services;
use std::net::IpAddr;

/// What to do about a demo project that is only half made.
pub const START_OVER: &str =
    "To make the demo again, run `headla db reset --demo` with HEADLA_DEV=1. \
     It deletes everything in this database.";

/// The passwords the demo accounts get: `HEADLA_DEMO_PASSWORD` for all of them when it is set
/// (and passes the password policy), else a random one each.
pub fn passwords(cfg: &Config) -> Result<DemoPasswords, StartError> {
    match cfg.demo_password.as_deref() {
        Some(own) => DemoPasswords::same(own).map_err(StartError::DemoPassword),
        None => Ok(DemoPasswords::random()),
    }
}

/// Is `host` an address of this machine only?
fn is_loopback(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.eq_ignore_ascii_case("localhost") || bare.parse::<IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// What stops the server from listening on `host`: a demo (`demo`) on an address other machines
/// can reach, without `--demo-public`. None when nothing is wrong.
pub fn listen_problem(host: &str, demo: bool, public: bool) -> Option<String> {
    (demo && !public && !is_loopback(host)).then(|| {
        format!(
            "Refusing to serve a demo on {host}. A demo has logins, one of them an administrator, \
             and anyone who can reach this address could try them. A demo listens on 127.0.0.1 \
             only. To share it on purpose, add --demo-public."
        )
    })
}

/// Add the demo content with `passwords`. `show` gets them as soon as the administrator exists: from then on the project never gets
/// demo content again, also when the rest fails. For the same reason a stop waits for the end of it all (issue #1690). A demo that an
/// earlier start left half-made is refused: its accounts have other passwords (issue #1719).
pub(crate) async fn add(
    services: &Services,
    passwords: &DemoPasswords,
    (whole, show): (&stop::Whole, fn(&DemoPasswords)),
) -> Result<(), StartError> {
    let saved = || show(passwords);
    let adding = async {
        match services.seed(passwords, &saved).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(StartError::HalfDemo),
            Err(e) => Err(StartError::Seed(e.to_string())),
        }
    };
    whole.run(adding).await
}

/// Show the demo logins, once, in the terminal of the person who started the demo.
pub fn print_logins(passwords: &DemoPasswords) {
    say("Demo logins (shown once, only their hashes are kept):");
    for (role, email, password) in passwords.logins() {
        say(format_args!("  {role:<14} {email:<20} {password}"));
    }
    say("Use HEADLA_DEMO_PASSWORD to choose a password of your own for all three.");
}

#[cfg(test)]
#[path = "demo_tests.rs"]
mod tests;
