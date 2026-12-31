//! Outbound rules over the real tree: only `crates/net` builds an HTTPS client, and every place that opens a connection or listens for
//! one is named by a row of the table in `docs/connections.md` (issues #1508 and #1769; OWASP ASVS 5.0.0 V13.1.1). The rules are shown on planted
//! text too.

use headla_arch::docs::connections_of_guide;
use headla_arch::net::{
    connecting, connection_faults, https_clients_outside_net, listening, places_of_row, Places,
};
use headla_arch::source_scan::{root, rust_sources};

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn only_the_net_crate_builds_an_https_client() {
    assert_eq!(
        https_clients_outside_net(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_planted_second_client_is_found() {
    let sources = [
        pair("crates/net/src/client.rs", "HttpsConnectorBuilder::new()\n"),
        pair(
            "crates/server/src/pwned.rs",
            "HttpsConnectorBuilder::new()\n",
        ),
        pair("crates/services/src/ok.rs", "let c = net::Client::new();\n"),
        pair(
            "crates/arch/src/net.rs",
            "const C: &str = \"HttpsConnectorBuilder\";\n",
        ),
    ];
    assert_eq!(
        https_clients_outside_net(&sources),
        vec!["crates/server/src/pwned.rs"]
    );
}

/// Closest test: `only_the_net_crate_builds_an_https_client`; it finds a second connector, not who uses the one client, a database, Redis
/// or the mail server, and it reads no page.
#[test]
fn every_place_that_opens_a_connection_or_listens_is_in_the_table_of_connections() {
    let guide = std::fs::read_to_string(root().join("docs/connections.md")).unwrap_or_default();
    let sources = rust_sources();
    assert_eq!(
        connection_faults(&guide, &sources),
        Vec::<String>::new(),
        "docs/connections.md, \"Every connection\""
    );
    // The port of the server is all that listens, and one row says so.
    let ports: Vec<_> = connections_of_guide(&guide)
        .iter()
        .filter(|row| row[0].starts_with("**In:**"))
        .map(|row| places_of_row(row))
        .collect();
    assert_eq!(ports, vec![listening(&sources)]);
}

/// Closest test: `a_planted_second_client_is_found`; it plants the word of one connector.
#[test]
fn a_planted_connection_of_each_kind_is_found() {
    for code in [
        "let c = headla_net::Client::new();",
        "let c = Client::with_lookup(lookup);",
        "let c = Client::default();",
        "let c = cell.get_or_init(Client::new);",
        "use headla_net::Client as Http;",
        "let c = redis::Client::open(url);",
        "let c = Client::builder(TokioExecutor::new()).build_http();",
        "let p = PgPoolOptions::new().max_connections(2);",
        "let p = PgPoolOptions::default().max_connections(2);",
        "let p = PoolOptions::<Postgres>::new().max_connections(2);",
        "let p = PgPool::connect_lazy(url);",
        "let p = Pool::<Postgres>::connect(url).await;",
        "let c = sqlx::PgConnection::connect_with(&options).await;",
        "let l = PgListener::connect(url).await;",
        "let m = AsyncSmtpTransport::<Tokio1Executor>::relay(host);",
        "let m = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host);",
        "let m = AsyncSmtpTransport::<Tokio1Executor>::from_url(url);",
        "let m = AsyncSmtpTransport::<Tokio1Executor>::unencrypted_localhost();",
        "let m = SmtpTransport::from_url(url);",
        "let m = lettre::SmtpTransport::builder_dangerous(host);",
        "let m = AsyncSmtpConnection::connect_tokio1(addresses, limit, &hello, None, None);",
        "let s = TcpStream::connect(address).await;",
        "let s = TcpSocket::new_v4();",
        "let s = UnixStream::connect(path).await;",
        "let s = UdpSocket::bind(address).await;",
        "let a = (host, 0).to_socket_addrs();",
        "let a = tokio::net::lookup_host(name).await;",
    ] {
        let planted = [pair("crates/services/src/new.rs", code)];
        let found = connecting(&planted);
        assert!(found.contains_key("crates/services/src/new.rs"), "{code}");
        assert!(listening(&planted).is_empty(), "{code}");
    }
    for code in [
        "let l = TcpListener::bind(address).await;",
        "let l = UnixListener::bind(path);",
    ] {
        let planted = [pair("crates/server/src/new.rs", code)];
        assert!(
            listening(&planted).contains_key("crates/server/src/new.rs"),
            "{code}"
        );
        assert!(connecting(&planted).is_empty(), "{code}");
    }
}

/// Closest test: `a_planted_second_client_is_found`, as above.
#[test]
fn a_test_a_comment_a_development_tool_and_the_client_itself_are_no_connection() {
    let new = "let c = Client::new();\nlet l = TcpListener::bind(a);\n";
    let gated = format!("#[cfg(test)]\nmod tests {{\n{new}}}\n");
    let sources = [
        pair("crates/services/src/a.rs", &gated),
        pair(
            "crates/services/src/b.rs",
            "// Client::new() and TcpListener::bind(a)\nfn f(client: &Client) {}\n",
        ),
        pair("crates/services/tests/c.rs", new),
        pair("crates/check/src/d.rs", new),
        pair("crates/testkit/src/e.rs", new),
        pair("crates/testroot/src/f.rs", new),
        pair("crates/net/src/client.rs", "Client::new()\n"),
    ];
    assert_eq!(connecting(&sources), Places::new());
    assert_eq!(listening(&sources), Places::new());
    // Only that one file of the crate is the client: another one that opens a connection is found.
    let beside = [pair("crates/net/src/other.rs", new)];
    assert_eq!(connecting(&beside).len(), 1);
}

/// A page with one row for each last cell of `cells`.
fn guide(cells: &[&str]) -> String {
    let rows: String = cells
        .iter()
        .map(|cell| format!("| **Out:** a service | b | c | d | e | f | {cell} |\n"))
        .collect();
    format!("### Every connection\n\n| What for | B | C | D | E | F | In the code |\n|---|---|---|---|---|---|---|\n{rows}")
}

/// Closest test: `every_place_that_opens_a_connection_or_listens_is_in_the_table_of_connections`; it reads the real page and the real
/// code, which agree, so it cannot show that a second place in a file that a row names is a fault.
#[test]
fn a_planted_second_place_in_a_file_that_a_row_names_is_a_fault() {
    let one = "let p = PgPoolOptions::new().connect_lazy(url);\n";
    let other = "let c = PgConnection::connect(url).await;\n";
    let (a, b) = ("crates/db/src/a.rs", "crates/db/src/b.rs");
    let row = |cell: &str, code: &str| connection_faults(&guide(&[cell]), &[pair(a, code)]);
    let (two, twice) = (format!("{one}{other}"), format!("{one}{one}"));
    assert_eq!(row("`crates/db/src/a.rs`", one), Vec::<String>::new());
    for code in [&two, &twice] {
        assert_eq!(
            row("`crates/db/src/a.rs`", code),
            ["crates/db/src/a.rs: the rows name 1 of its connections, the code makes 2"]
        );
        assert_eq!(
            row("`crates/db/src/a.rs` (2 places)", code),
            Vec::<String>::new()
        );
    }
    assert_eq!(
        row("`crates/db/src/a.rs` (2 places)", one),
        ["crates/db/src/a.rs: the rows name 2 of its connections, the code makes 1"]
    );
    // The number belongs to the file before it, and the rows of one file add up.
    let cells = guide(&[
        "`crates/db/src/a.rs` (2 places), `crates/db/src/b.rs`",
        "`crates/db/src/b.rs`",
    ]);
    let listens = "let c = Client::open(url);\nlet l = TcpListener::bind(address).await;\n";
    let sources = [pair(a, &two), pair(b, listens)];
    assert_eq!(connection_faults(&cells, &sources), Vec::<String>::new());
    // A place that no row names, and a row whose file makes no connection.
    assert_eq!(
        connection_faults(&guide(&["`crates/db/src/a.rs`"]), &[pair(b, one)]),
        [
            "crates/db/src/a.rs: the rows name 1 of its connections, the code makes 0",
            "crates/db/src/b.rs: the rows name 0 of its connections, the code makes 1"
        ]
    );
}

/// Closest test: `a_planted_second_place_in_a_file_that_a_row_names_is_a_fault`; its rows all name a file.
#[test]
fn a_planted_row_that_names_no_file_or_leaves_a_cell_empty_is_a_fault() {
    let file = "`crates/db/src/a.rs`";
    let sources = [pair("crates/db/src/a.rs", "let c = Client::new();")];
    for (bad, fault) in [
        ("crates/db/src/a.rs", "a row names no file: "),
        ("the pool (2 places)", "a row names no file: "),
        ("", "a row does not say all seven things: "),
        (
            "`crates/db/src/a.rs` | g",
            "a row does not say all seven things: ",
        ),
    ] {
        let faults = connection_faults(&guide(&[file, bad]), &sources);
        assert!(
            faults.iter().any(|f| f.starts_with(fault)),
            "{bad}: {faults:?}"
        );
    }
}

/// Closest test: `a_planted_connection_of_each_kind_is_found`; it says that a constructor is found, not which code is none.
#[test]
fn types_given_in_a_path_hide_no_connection_and_make_none() {
    let count = |code: &str| connecting(&[pair("crates/db/src/a.rs", code)]).len();
    assert_eq!(
        count("let p = Pool::<Vec<Option<Postgres>>>::connect(url).await;"),
        1
    );
    assert_eq!(count("let o = PgConnectOptions::from_url(&address);"), 0);
    assert_eq!(count("let p = Pool::<Postgres::connect(url);"), 0);
    assert_eq!(
        count("let v = Pool::<A>::size();\nlet c = Vec::<u8>::connect();"),
        0
    );
}
