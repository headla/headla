//! Outbound rule: every call to another machine goes through the one HTTPS client of `crates/net`. Nothing
//! else builds a hyper or rustls HTTPS connector, so the root certificates, the allow-list and the limits are
//! decided in one place. The files that build a client, a pool or a listener are found here too, for the test that holds the table of
//! `docs/connections.md` to them (issue #1508), place by place (issue #1769).

use crate::comments::without_rust_comments;
use crate::docs::connections_of_guide;
use crate::gated_code::{production, scanned, test_only};
use std::collections::BTreeMap;

/// The word that builds an HTTPS connector (`hyper_rustls`).
const CONNECTOR: &str = "HttpsConnectorBuilder";

/// The Rust files outside `crates/net/` (and this crate, which names the word) that build an HTTPS
/// connector themselves.
pub fn https_clients_outside_net(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, _)| !path.starts_with("crates/net/") && !path.starts_with("crates/arch/"))
        .filter(|(_, text)| text.contains(CONNECTOR))
        .map(|(path, _)| path.clone())
        .collect()
}

/// What opens a connection, or makes the client or the pool that opens it. The types given to a constructor are left out before the
/// words are looked for: `Pool::<Postgres>::connect` is read as `Pool::connect`.
const OPENS: &[&str] = &[
    // The HTTPS client of `crates/net`, also under another name, the client of `hyper-util` below it, and the client of Redis.
    "Client::new",
    "Client::default",
    "Client::with_lookup",
    "Client::open",
    "Client::builder(",
    "Client as ",
    // PostgreSQL.
    "PoolOptions::new",
    "PoolOptions::default",
    "Pool::connect",
    "PgConnection::connect",
    "PgListener::connect",
    // The mail server.
    "::relay(",
    "::starttls_relay(",
    "::builder_dangerous(",
    "::unencrypted_localhost(",
    "SmtpTransport::from_url(",
    "SmtpConnection::connect",
    // The look-up of a name, and plain sockets.
    "to_socket_addrs",
    "lookup_host",
    "TcpStream::connect",
    "TcpSocket::",
    "UnixStream::connect",
    "UdpSocket::bind",
];

/// What waits for the connections of others.
const LISTENS: &[&str] = &["TcpListener::bind", "UnixListener::bind"];

/// The one HTTPS client itself: what it is used for is said by the files that make one.
const CLIENT: &str = "crates/net/src/client.rs";

/// The crates that are not in the binary people run: the self-test and the helpers of tests.
const TOOLS: &[&str] = &["crates/check/", "crates/testkit/", "crates/testroot/"];

/// `code` without the types given to a function or a type in a path: `Pool::<Postgres>::connect` becomes `Pool::connect`. A list
/// that is never closed stays as it is.
fn without_type_arguments(code: &str) -> String {
    let mut parts = code.split("::<");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let mut depth = 1;
        let end = part.find(|c| {
            depth += i32::from(c == '<') - i32::from(c == '>');
            depth == 0
        });
        match end {
            Some(end) => out.push_str(&part[end + 1..]),
            None => {
                out.push_str("::<");
                out.push_str(part);
            }
        }
    }
    out
}

/// Files, each with a number of places in it that open a connection or listen for one.
pub type Places = BTreeMap<String, usize>;

/// The files of the product with one of `words` in their code, comments and tests left out, and how many places of each have one.
fn places_of(sources: &[(String, String)], words: &[&str]) -> Places {
    let tests = test_only(sources);
    sources
        .iter()
        .filter(|(path, _)| scanned(path, &tests, &[CLIENT]))
        .filter(|(path, _)| !TOOLS.iter().any(|tool| path.starts_with(tool)))
        .map(|(path, text)| {
            let code = without_type_arguments(&without_rust_comments(&production(text)));
            let places = words.iter().map(|word| code.matches(word).count()).sum();
            (path.clone(), places)
        })
        .filter(|(_, places)| *places > 0)
        .collect()
}

/// The files that open a connection to another machine.
pub fn connecting(sources: &[(String, String)]) -> Places {
    places_of(sources, OPENS)
}

/// The files that listen for connections.
pub fn listening(sources: &[(String, String)]) -> Places {
    places_of(sources, LISTENS)
}

/// The files that the last cell of a row names. A file stands for one place, or for as many as the text after it says:
/// `` `crates/db/src/pool.rs` (3 places) ``.
pub fn places_of_row(row: &[&str]) -> Places {
    let mut cell = row.last().unwrap_or(&"").split('`').skip(1);
    let mut places = Places::new();
    while let Some(file) = cell.next() {
        let after = cell.next().unwrap_or_default().trim_start();
        let number = after
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(" places)"))
            .and_then(|(number, _)| number.parse().ok());
        *places.entry(file.to_string()).or_default() += number.unwrap_or(1);
    }
    places
}

/// What is wrong between the table "Every connection" of `guide` (`docs/connections.md`) and the code of `sources`, one sentence each: a
/// row that says less than all seven things or names no file, and a file with more or fewer places than its rows name.
pub fn connection_faults(guide: &str, sources: &[(String, String)]) -> Vec<String> {
    let mut faults = vec![];
    // For each file the places that the rows name, and those that the code has.
    let mut files: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for row in connections_of_guide(guide) {
        let places = places_of_row(&row);
        if row.len() != 7 || row.iter().any(|cell| cell.is_empty()) {
            faults.push(format!("a row does not say all seven things: {row:?}"));
        } else if places.is_empty() {
            faults.push(format!("a row names no file: {row:?}"));
        }
        for (file, number) in places {
            files.entry(file).or_default().0 += number;
        }
    }
    for (file, number) in connecting(sources).into_iter().chain(listening(sources)) {
        files.entry(file).or_default().1 += number;
    }
    for (file, (named, made)) in files.iter().filter(|(_, (named, made))| named != made) {
        faults.push(format!(
            "{file}: the rows name {named} of its connections, the code makes {made}"
        ));
    }
    faults
}
