//! Which machine a database connection reaches (issue #1722) and which TLS mode its address names (issue #1761). The rules for
//! connections to another machine (TLS, the rights of the account) all ask here, and the answer comes from the options the driver
//! connects with, not from a second reading of the address: the driver also takes the machine from `hostaddr`, `PGHOSTADDR` and
//! `PGHOST`, and it reads `%61` in a name as `a`. Of several modes it takes the last one, and it knows `sslmode` as `ssl-mode` too.

use crate::DbError;
use headla_core::transport::{is_local_host, without_brackets};
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::ConnectOptions;

/// The IP that `options` connect to instead of looking the host up. The driver shows it only in the address it writes, so that is made
/// from a host and a user that fit in every address.
fn hostaddr(options: &PgConnectOptions) -> Option<String> {
    let plain = options.clone().host("localhost").username("headla");
    let address = plain.to_url_lossy();
    let mut parameters = address.query_pairs();
    parameters
        .find(|(name, _)| name == "hostaddr")
        .map(|(_, ip)| ip.into_owned())
}

/// The host that a connection with `options` reaches: the folder of a unix socket, the IP of `hostaddr`, or the host (an IPv6 address
/// without its brackets, as `HEADLA_ALLOW_PLAINTEXT` names it). A `hostaddr` on this
/// machine does not hide a host on another one: that is a tunnel, and what is at its end is judged by the name of the host.
pub(crate) fn reached(options: &PgConnectOptions) -> String {
    if let Some(socket) = options.get_socket() {
        return socket.display().to_string();
    }
    let host = options.get_host();
    if host.starts_with('/') {
        return host.to_string();
    }
    hostaddr(options)
        .filter(|ip| !is_local_host(ip))
        .unwrap_or_else(|| without_brackets(host).to_string())
}

/// What the rules for connections to another machine ask about the address `url`: the machine it reaches and the TLS mode
/// it names, as `reached` and `sslmode` read them.
pub fn target(url: &str) -> Result<(String, Option<&'static str>), DbError> {
    let options = crate::connect_options(url, None)?;
    Ok((reached(&options), sslmode(url)))
}

/// The TLS mode that the driver connects with when `url` names one, and None when it names none (or cannot be read): the driver then takes
/// `PGSSLMODE` or its default. Whether there is a name at all is read from the address with the parser of the driver; which mode it means,
/// the driver says.
pub(crate) fn sslmode(url: &str) -> Option<&'static str> {
    let address = url.parse().ok()?;
    let options = PgConnectOptions::from_url(&address).ok()?;
    let mut names = address.query_pairs().map(|(name, _)| name);
    if !names.any(|name| matches!(&*name, "sslmode" | "ssl-mode")) {
        return None;
    }
    Some(match options.get_ssl_mode() {
        PgSslMode::Disable => "disable",
        PgSslMode::Allow => "allow",
        PgSslMode::Prefer => "prefer",
        PgSslMode::Require => "require",
        PgSslMode::VerifyCa => "verify-ca",
        PgSslMode::VerifyFull => "verify-full",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The closest test, `a_remote_database_that_may_be_plain_stops_the_start_with_a_clear_message` of the server, sees only the modes that
    /// stop a start; the others lead to a connection.
    #[test]
    fn the_mode_is_the_one_the_driver_connects_with_and_none_without_a_name() {
        let named = [
            ("sslmode=disable", Some("disable")),
            ("sslmode=allow", Some("allow")),
            ("sslmode=prefer", Some("prefer")),
            ("sslmode=require", Some("require")),
            ("sslmode=verify-ca", Some("verify-ca")),
            ("sslmode=verify-full", Some("verify-full")),
            ("sslmode=DISABLE", Some("disable")),
            ("sslmode=verify-full&sslmode=disable", Some("disable")),
            ("sslmode=disable&ssl-mode=verify-full", Some("verify-full")),
            ("ssl-mode=require", Some("require")),
            ("%73slmode=allow", Some("allow")),
            // Only the mode may be in capitals: the driver does not know the name in them (issue #1821).
            ("SSLMODE=verify-full", None),
            ("a=b", None),
            ("application_name=sslmode=disable", None),
            ("a=b#&sslmode=verify-full", None),
            ("sslmode=nonsense", None),
        ];
        for (query, mode) in named {
            let url = format!("postgres://u@db.example.com/h?{query}");
            assert_eq!(sslmode(&url), mode, "{query}");
        }
        assert_eq!(sslmode("postgres://u@db.example.com/h"), None);
        assert_eq!(sslmode("no address"), None);
        // The server asks for the machine and the mode at once; an address that cannot be read is an error there.
        let both = target("postgres://u@localhost/h?hostaddr=10.0.0.5&sslmode=allow");
        assert_eq!(both.unwrap(), ("10.0.0.5".into(), Some("allow")));
        assert!(target("postgres://u@localhost/h?sslmode=nonsense").is_err());
    }

    /// The closest test, `a_ca_file_alone_turns_on_full_verification`, connects to a server, where a weaker mode connects as well.
    #[test]
    fn a_ca_file_verifies_fully_unless_the_address_names_a_mode() {
        for (query, mode) in [
            ("a=b", PgSslMode::VerifyFull),
            ("application_name=sslmode=disable", PgSslMode::VerifyFull),
            ("ssl-mode=verify-ca", PgSslMode::VerifyCa),
            ("%73slmode=disable", PgSslMode::Disable),
        ] {
            let url = format!("postgres://u@localhost/h?{query}");
            let options = crate::connect_options(&url, Some("/ca.pem")).unwrap();
            let used = options.get_ssl_mode();
            assert_eq!(format!("{used:?}"), format!("{mode:?}"), "{query}");
        }
    }

    /// The closest test, `a_start_judges_the_machine_that_hostaddr_names_not_the_host` of the server, starts Headla and sees one address.
    #[test]
    fn the_machine_reached_is_the_socket_then_hostaddr_then_the_host() {
        for (address, machine) in [
            ("postgres://u@db.example.com/h", "db.example.com"),
            (
                "postgres://u@localhost/h?host=db.example.com",
                "db.example.com",
            ),
            // The driver keeps the brackets of an IPv6 host; the operator is told the address without them.
            ("postgres://u@[2001:db8::1]/h", "2001:db8::1"),
            ("postgres://u@localhost/h?host=[2001:db8::1]", "2001:db8::1"),
            ("postgres://u@localhost/h?hostaddr=10.0.0.5", "10.0.0.5"),
            ("postgres://u@localhost/h?host%61ddr=10.0.0.5", "10.0.0.5"),
            (
                "postgres://u@localhost/h?hostaddr=2001:db8::1",
                "2001:db8::1",
            ),
            // The last one counts, as in the driver.
            (
                "postgres://u@localhost/h?hostaddr=127.0.0.1&hostaddr=10.0.0.5",
                "10.0.0.5",
            ),
            // A user and a password that do not fit in an address as they are.
            (
                "postgres://a%2Fb%3Ac%40d:p%2F%40@localhost/h?hostaddr=10.0.0.5",
                "10.0.0.5",
            ),
            // A tunnel on this machine to a named one.
            (
                "postgres://u@db.example.com/h?hostaddr=127.0.0.1",
                "db.example.com",
            ),
            ("postgres://u@localhost/h?hostaddr=::1", "localhost"),
            // A socket is used whatever `hostaddr` says.
            ("postgres://u@%2Frun%2Fpg/h?hostaddr=10.0.0.5", "/run/pg"),
            (
                "postgres://u@localhost/h?host=/run/pg&hostaddr=10.0.0.5",
                "/run/pg",
            ),
        ] {
            let options: PgConnectOptions = address.parse().unwrap();
            assert_eq!(reached(&options), machine, "{address}");
        }
        // `PGHOST` may name the folder of a socket; the driver keeps it as the host.
        let folder = PgConnectOptions::new_without_pgpass().host("/run/pg");
        let ip = std::net::Ipv4Addr::new(10, 0, 0, 5);
        assert_eq!(reached(&folder.hostaddr(ip)), "/run/pg");
    }
}
