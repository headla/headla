//! A throw-away PostgreSQL (`headla_testroot::cluster`) with a certificate signed by a throw-away CA.

use headla_testroot::cluster::{run, Cluster};
use std::path::Path;
use std::process::Command;

/// Run openssl with `args`.
fn openssl(args: &[&str]) -> Result<(), String> {
    run(Command::new("openssl").args(args))
}

/// The path of `file` in `dir`, as text for a command line.
fn at(dir: &Path, file: &str) -> String {
    dir.join(file).display().to_string()
}

/// openssl: a CA, and a server certificate for `localhost` and 127.0.0.1 signed by it. Returns the settings that use them.
fn certificates(dir: &Path) -> Result<String, String> {
    ca(dir)?;
    server_certificate(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let key = dir.join("server.key");
        std::fs::set_permissions(key, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "ssl = on\nssl_cert_file = '{}'\nssl_key_file = '{}'\n",
        at(dir, "server.crt"),
        at(dir, "server.key")
    ))
}

/// A throw-away certificate authority (`ca.key`, `ca.crt`).
fn ca(dir: &Path) -> Result<(), String> {
    openssl(&[
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "2",
        "-keyout",
        &at(dir, "ca.key"),
        "-out",
        &at(dir, "ca.crt"),
        "-subj",
        "/CN=Headla test CA",
    ])
}

/// The server's key and a certificate for it, signed by the CA.
fn server_certificate(dir: &Path) -> Result<(), String> {
    let at = |f: &str| at(dir, f);
    openssl(&[
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        &at("server.key"),
        "-out",
        &at("server.csr"),
        "-subj",
        "/CN=localhost",
    ])?;
    std::fs::write(
        dir.join("ext.cnf"),
        "subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\n",
    )
    .map_err(|e| e.to_string())?;
    openssl(&[
        "x509",
        "-req",
        "-in",
        &at("server.csr"),
        "-CA",
        &at("ca.crt"),
        "-CAkey",
        &at("ca.key"),
        "-CAcreateserial",
        "-days",
        "2",
        "-out",
        &at("server.crt"),
        "-extfile",
        &at("ext.cnf"),
    ])
}

pub struct TlsServer(Cluster);

impl TlsServer {
    /// Start the server, or None when this machine can't: the test then says so and passes.
    pub fn start(name: &str) -> Option<TlsServer> {
        let cluster = Cluster::start(&format!("tls-{name}"), certificates)?;
        let made = cluster.psql(&["CREATE DATABASE headla_tls"]);
        assert_eq!(made, Ok(()), "the database of the test");
        Some(TlsServer(cluster))
    }

    /// The CA certificate, to trust.
    pub fn ca_file(&self) -> String {
        self.0.file("ca.crt").display().to_string()
    }

    /// A URL of the server with `query` (such as `sslmode=require`) and `host`.
    pub fn url(&self, host: &str, query: &str) -> String {
        format!("{}?{query}", self.0.url("postgres", host, "headla_tls"))
    }
}
