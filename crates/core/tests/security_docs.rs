//! The security documents in `docs/security/` match the code (issues #79 and #87; ASVS 5.0.0 V14.1.1,
//! V16.1.1, V16.2.3, V6.1.3, V6.3.4): every table of the schema is classified, every security event and every
//! activity action is in the logging inventory, every authentication route is in the pathways table, no
//! other source sets a password, no log sink other than standard error is compiled in, and the pages are linked.

mod docs_common;

use docs_common::{read, root, rs_files};
use std::fs;

/// The names that follow `marker` up to the next quote, for each line that has the marker.
fn quoted_after(text: &str, marker: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.split_once(marker))
        .filter_map(|(_, rest)| rest.split('"').next().map(String::from))
        .collect()
}

#[test]
fn every_table_of_the_schema_is_classified() {
    let migration = read("migrations/0001_initial.sql");
    let doc = read("docs/security/data-protection.md");
    let tables: Vec<&str> = migration
        .lines()
        .filter_map(|l| l.strip_prefix("CREATE TABLE "))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|t| t.starts_with("headla_"))
        .collect();
    assert!(
        tables.len() >= 15,
        "the search found the tables: {tables:?}"
    );
    let missing: Vec<&&str> = tables
        .iter()
        .filter(|t| !doc.contains(&format!("`{t}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "not classified in docs/security/data-protection.md: {missing:?}"
    );
}

#[test]
fn every_class_has_every_requirement_filled_in() {
    let doc = read("docs/security/data-protection.md");
    let rows: Vec<Vec<&str>> = doc
        .lines()
        .filter(|l| l.starts_with("| **"))
        .map(|l| l.split('|').map(str::trim).collect())
        .collect();
    assert_eq!(rows.len(), 4, "the four classes: S1, S2, C and P");
    for row in rows {
        // `|`, class, what, at rest, in transit, retention, logged, access, `|`
        assert!(row.len() >= 9, "{row:?}");
        for (cell, name) in row[2..8].iter().zip([
            "what",
            "at rest",
            "in transit",
            "retention",
            "logged",
            "access",
        ]) {
            assert!(
                cell.len() > 10,
                "{}: {name} is empty or a few words",
                row[1]
            );
        }
    }
}

#[test]
fn every_event_and_every_action_of_the_code_is_in_the_logging_inventory() {
    let doc = read("docs/security/logging.md");
    let api = read("crates/api/src/http/middleware/events.rs");
    let process = read("crates/server/src/security.rs");
    let jobs = read("crates/server/src/jobs.rs");
    let cache = read("crates/cache/src/outage.rs");
    // Issue #853: the renewal limit's own warning carries an event name too.
    let renewal = read("crates/services/src/auth/renewal/gate.rs");
    // Review of #853: the browser renewal logs a fault of the race grace it tried after such a failed read.
    let browser = read("crates/services/src/auth/renewal.rs");
    // Issue #1466: a two-factor key that another server secret sealed.
    let codes = read("crates/services/src/auth/twofactor/verify.rs");
    let mut events: Vec<String> = quoted_after(&api, "=> \"");
    events.extend(quoted_after(&cache, "event = \""));
    events.extend(quoted_after(&process, "event = \""));
    events.extend(quoted_after(&jobs, "event = \""));
    events.extend(quoted_after(&renewal, "event = \""));
    events.extend(quoted_after(&browser, "event = \""));
    events.extend(quoted_after(&codes, "event = \""));
    let warnings = [
        "renewal_lookup_failed",
        "renewal_grace_failed",
        "two_factor_key_not_opened",
    ];
    for named in warnings {
        assert!(events.iter().any(|e| e == named), "{named}: {events:?}");
    }
    events.sort();
    events.dedup();
    assert!(
        events.len() >= 10,
        "the search found the events: {events:?}"
    );
    for e in &events {
        assert!(
            doc.contains(&format!("| `{e}` |")),
            "event {e} is not in docs/security/logging.md"
        );
    }
    let audit = read("crates/core/src/activity/audit.rs");
    let list = audit.split("pub const ACTIONS").nth(1).unwrap_or_default();
    let list = list.split("];").next().unwrap_or_default();
    let actions: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    assert!(
        actions.len() >= 20,
        "the search found the actions: {actions:?}"
    );
    for a in actions {
        assert!(
            doc.contains(&format!("`{a}`")),
            "action {a} is not in docs/security/logging.md"
        );
    }
}

/// The routes of a controller file: the path of each `.route("…"` line.
fn routes(file: &str) -> Vec<String> {
    quoted_after(&read(file), ".route(\"")
}

#[test]
fn every_authentication_route_is_in_the_pathways_table() {
    let doc = read("docs/security/authentication.md");
    let mut wanted: Vec<String> = vec![];
    for file in ["sign_in.rs", "account.rs", "email.rs"] {
        for r in routes(&format!("crates/api/src/auth/handlers/{file}")) {
            if r != "/" {
                wanted.push(format!("/auth{r}"));
            }
        }
    }
    wanted.extend(
        [
            "/users/invite",
            "/users/{id}/invite",
            "/users/{id}/2fa",
            "/tokens",
            "/setup",
        ]
        .map(String::from),
    );
    assert!(wanted.len() >= 15, "{wanted:?}");
    let missing: Vec<&String> = wanted
        .iter()
        .filter(|r| !doc.contains(r.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "not in docs/security/authentication.md: {missing:?}"
    );
}

/// Passwords arrive in a request body only at the routes the pathways table names: any other source file
/// of the API that talks about a password is a new pathway to document.
#[test]
fn every_route_that_sets_a_password_is_in_the_table() {
    let mut found = vec![];
    // The handlers and the bodies of every domain (the plumbing in `http/` is not a pathway).
    for domain in [
        "access", "activity", "auth", "items", "jobs", "model", "settings", "system", "users",
    ] {
        let mut files = vec![];
        rs_files(&root().join("crates/api/src").join(domain), &mut files);
        for path in files {
            let text = fs::read_to_string(&path).unwrap_or_default();
            let body: String = text
                .split("#[cfg(test)]")
                .next()
                .unwrap_or_default()
                .to_string();
            let name = path.to_string_lossy().into_owned();
            let lower = body.to_lowercase();
            // `ProofBody` / `proof_of` carry a password without the word (sessions end with a proof).
            let takes_password = ["password", "proofbody", "proof_of"]
                .iter()
                .any(|w| lower.contains(w));
            if !name.ends_with("_tests.rs") && takes_password {
                let rel = path.strip_prefix(root()).unwrap_or(&path);
                found.push(rel.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    let known = [
        "crates/api/src/auth/dto/account.rs",
        "crates/api/src/auth/dto/recovery.rs",
        "crates/api/src/auth/handlers/account.rs",
        "crates/api/src/auth/handlers/email.rs",
        "crates/api/src/auth/handlers/identities.rs",
        "crates/api/src/auth/handlers/setup.rs",
        "crates/api/src/auth/handlers/sign_in.rs",
        "crates/api/src/users/dto.rs",
        "crates/api/src/users/handlers.rs",
    ];
    assert_eq!(found, known, "a new file that handles passwords is a new pathway: document it in docs/security/authentication.md and add it here");
    let doc = read("docs/security/authentication.md");
    for pathway in [
        "`POST /users`",
        "`PATCH /users/{id}`",
        "`POST /setup`",
        "`POST /auth/password/set`",
        "`POST /auth/password/change`",
        "`POST /auth/login`",
        "`POST /auth/password/add`",
    ] {
        assert!(
            doc.contains(pathway),
            "{pathway} is not in the pathways table"
        );
    }
}

#[test]
fn no_log_sink_other_than_standard_error_is_compiled_in() {
    let mut manifests = read("Cargo.toml");
    for entry in fs::read_dir(root().join("crates"))
        .into_iter()
        .flatten()
        .flatten()
    {
        manifests
            .push_str(&fs::read_to_string(entry.path().join("Cargo.toml")).unwrap_or_default());
    }
    manifests.push_str(&read("admin/Cargo.toml"));
    assert!(
        manifests.contains("tracing-subscriber"),
        "the search found the manifests"
    );
    for sink in [
        "tracing-appender",
        "syslog",
        "sentry",
        "opentelemetry",
        "tracing-loki",
        "tracing-gelf",
        "logstash",
        "fluent",
        "tracing-journald",
        "log4rs",
        "flexi_logger",
    ] {
        assert!(
            !manifests.contains(sink),
            "{sink} is a log sink that docs/security/logging.md does not name"
        );
    }
    let logging = read("crates/server/src/logging.rs");
    assert!(
        logging.contains("std::io::stderr"),
        "the server log goes to standard error"
    );
}

#[test]
fn the_pages_are_linked_from_the_readme_and_from_every_asvs_row_they_answer() {
    let readme = read("README.md");
    assert!(
        readme.contains("docs/security/README.md") || readme.contains("docs/security/"),
        "README.md does not link docs/security"
    );
    let asvs = read("docs/asvs.md");
    for id in [
        "V14.1.1", "V14.1.2", "V16.1.1", "V6.1.3", "V6.3.4", "V6.4.4", "V7.1.2", "V8.1.1",
        "V11.1.1", "V11.1.2",
    ] {
        let row = asvs
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_default();
        assert!(
            row.contains("docs/security/"),
            "{id} does not point at docs/security: {row}"
        );
    }
    let index = read("docs/security/README.md");
    for page in [
        "data-protection.md",
        "logging.md",
        "authentication.md",
        "sessions-and-authorization.md",
        "operating.md",
        "cryptography.md",
    ] {
        assert!(index.contains(page), "{page} is not in the index");
    }
}
