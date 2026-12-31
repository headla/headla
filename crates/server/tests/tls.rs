//! The TLS listener (issue #72; RFC 8446, RFC 9325, OWASP ASVS 5.0.0 V12.1.1 and V12.2.1): the real
//! app served over TLS with a certificate made in the test, reached with a rustls client. TLS 1.3 is
//! used when both sides can, TLS 1.2 when the client asks for no more, nothing older exists, a plain
//! HTTP client gets no answer, every answer carries `Strict-Transport-Security`, and a new
//! certificate is taken without a restart. The key exchange is the hybrid post-quantum group X25519MLKEM768 when the
//! client offers it, and a client that offers only a classical group still connects (issue #951). A client that stops in its
//! headers is closed (issue #1487), and so is one that does not read its answer (issue #1562).
//! A stop answers the requests that are open and the clients that had connected (issues #1529 and #1721, `stopping`).

use headla::tls::{Tls, TlsListener};
use headla_api::http::edge::ReadLimits;
use headla_api::Edge;
use headla_testkit::with_env;
use rustls::crypto::{aws_lc_rs, SupportedKxGroup};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, NamedGroup, ProtocolVersion, RootCertStore, SupportedProtocolVersion};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

mod common;
#[path = "tls/room.rs"]
mod room;
#[path = "tls/stopping.rs"]
mod stopping;
#[path = "common/tls_pair.rs"]
mod tls_pair;
use common::large_file::{large_file, read_after};
use common::Services;
use tls_pair::pair;

/// Serve the app of `env` over TLS on a free port; the address.
async fn serve(env: &headla_testkit::Env, tls: Arc<Tls>) -> SocketAddr {
    let services = Arc::new(env.offline_services());
    serve_within(services, tls, ReadLimits::default()).await
}

/// The same with other limits for a slow client.
async fn serve_within(services: Services, tls: Arc<Tls>, limits: ReadLimits) -> SocketAddr {
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = tcp.local_addr().unwrap();
    let listener = TlsListener::start(tcp, tls, None).unwrap();
    let mut edge = Edge::standard(&services).with_tls(true);
    edge.read_limits = limits;
    tokio::spawn(headla::connections::serve(listener, services, edge));
    addr
}

/// A client that trusts only `pem`, speaks only `versions` and offers rustls's default key-exchange groups.
fn client(pem: &str, versions: &[&'static SupportedProtocolVersion]) -> TlsConnector {
    offering(pem, versions, aws_lc_rs::DEFAULT_KX_GROUPS)
}

/// A client that trusts only `pem`, speaks only `versions` and offers only the key-exchange `groups`.
fn offering(
    pem: &str,
    versions: &[&'static SupportedProtocolVersion],
    groups: &[&'static dyn SupportedKxGroup],
) -> TlsConnector {
    let mut roots = RootCertStore::empty();
    for cert in CertificateDer::pem_slice_iter(pem.as_bytes()) {
        roots.add(cert.unwrap()).unwrap();
    }
    let provider = Arc::new(rustls::crypto::CryptoProvider {
        kx_groups: groups.to_vec(),
        ..aws_lc_rs::default_provider()
    });
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(versions)
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
}

/// `GET path` over TLS: the version and the key-exchange group negotiated, and the whole answer.
/// Not checked against the OpenAPI document on purpose: these tests read the TLS version, the group, the status line
/// and the headers, never the fields of a body.
async fn get(
    addr: SocketAddr,
    connector: &TlsConnector,
    path: &str,
) -> (ProtocolVersion, NamedGroup, String) {
    let tcp = TcpStream::connect(addr).await.unwrap();
    let mut stream = connector
        .connect(ServerName::try_from("localhost").unwrap(), tcp)
        .await
        .unwrap();
    let version = stream.get_ref().1.protocol_version().unwrap();
    let group = stream
        .get_ref()
        .1
        .negotiated_key_exchange_group()
        .unwrap()
        .name();
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer).await;
    (version, group, answer)
}

#[tokio::test]
async fn the_app_is_served_over_tls_13_or_12_with_hsts_and_nothing_older() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("serve");
        let addr = serve(&env, Tls::load(&cert, &key).unwrap()).await;
        let both = [&rustls::version::TLS13, &rustls::version::TLS12];
        let (version, group, answer) = get(addr, &client(&pem, &both), "/server/health").await;
        assert_eq!(version, ProtocolVersion::TLSv1_3, "1.3 is preferred");
        assert_eq!(
            group,
            NamedGroup::X25519MLKEM768,
            "post-quantum key exchange"
        );
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        let lower = answer.to_ascii_lowercase();
        assert!(
            lower.contains("strict-transport-security: max-age=31536000; includesubdomains"),
            "{answer}"
        );
        let classical = offering(&pem, &both, &[aws_lc_rs::kx_group::X25519]);
        let (version, group, answer) = get(addr, &classical, "/server/health").await;
        assert_eq!(
            (version, group),
            (ProtocolVersion::TLSv1_3, NamedGroup::X25519)
        );
        assert!(
            answer.starts_with("HTTP/1.1 200"),
            "a classical client still connects"
        );
        let (version, _, answer) =
            get(addr, &client(&pem, &[&rustls::version::TLS12]), "/admin/").await;
        assert_eq!(version, ProtocolVersion::TLSv1_2, "1.2 is accepted");
        assert!(
            answer
                .to_ascii_lowercase()
                .contains("strict-transport-security"),
            "{answer}"
        );
    })
    .await;
}

#[tokio::test]
async fn a_plain_http_client_gets_no_answer_and_the_listener_goes_on() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("plain");
        let addr = serve(&env, Tls::load(&cert, &key).unwrap()).await;
        let mut plain = TcpStream::connect(addr).await.unwrap();
        plain
            .write_all(b"GET /server/health HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut got = Vec::new();
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            plain.read_to_end(&mut got),
        )
        .await;
        assert!(
            !String::from_utf8_lossy(&got).contains("HTTP/1.1 200"),
            "no clear-text answer"
        );
        let both = [&rustls::version::TLS13, &rustls::version::TLS12];
        let (_, _, answer) = get(addr, &client(&pem, &both), "/server/health").await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    })
    .await;
}

#[tokio::test]
async fn a_client_that_does_not_trust_the_certificate_is_refused_and_a_reload_takes_a_new_one() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("reload");
        let tls = Tls::load(&cert, &key).unwrap();
        let addr = serve(&env, tls.clone()).await;
        let (_, _, stranger) = pair("stranger");
        let both = [&rustls::version::TLS13, &rustls::version::TLS12];
        let tcp = TcpStream::connect(addr).await.unwrap();
        let refused = client(&stranger, &both)
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await;
        assert!(refused.is_err(), "an untrusted certificate is refused");
        // The files change and the server is told (SIGHUP does this): new connections use them.
        let (new_cert, new_key, new_pem) = pair("reload-new");
        std::fs::copy(&new_cert, &cert).unwrap();
        std::fs::copy(&new_key, &key).unwrap();
        tls.reload().unwrap();
        let (_, _, answer) = get(addr, &client(&new_pem, &both), "/server/health").await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        let old = TcpStream::connect(addr).await.unwrap();
        let by_old = client(&pem, &both)
            .connect(ServerName::try_from("localhost").unwrap(), old)
            .await;
        assert!(by_old.is_err(), "the old certificate is no longer served");
    })
    .await;
}

/// Issue #1487. Closest test: `a_plain_http_client_gets_no_answer_and_the_listener_goes_on`, whose client never finishes the
/// handshake; this one finishes it and then stops in the middle of its headers, on a server with a short limit.
#[tokio::test]
async fn a_client_that_stops_in_its_headers_is_closed_over_tls_too() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("slow");
        let headers = Duration::from_secs(1);
        let limits = ReadLimits {
            headers,
            ..ReadLimits::default()
        };
        let services = Arc::new(env.offline_services());
        let addr = serve_within(services, Tls::load(&cert, &key).unwrap(), limits).await;
        let tcp = TcpStream::connect(addr).await.unwrap();
        let mut stream = client(&pem, &[&rustls::version::TLS13])
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .unwrap();
        let since = Instant::now();
        stream
            .write_all(b"GET /server/health HTTP/1.1\r\nHost: loc")
            .await
            .unwrap();
        let mut got = Vec::new();
        // A close without a goodbye of TLS is an error of the read; only a read that is still waiting is a failure.
        let closed = timeout(Duration::from_secs(15), stream.read_to_end(&mut got)).await;
        assert!(closed.is_ok(), "the connection is still open");
        assert!(since.elapsed() >= headers / 2, "closed before the limit");
        assert!(got.is_empty(), "{}", String::from_utf8_lossy(&got));
    })
    .await;
}

/// Issue #1562. Closest test: `a_client_that_stops_in_its_headers_is_closed_over_tls_too`, which stops sending and never gets an answer;
/// this one asks for a file larger than the sockets hold and does not read it.
#[tokio::test]
async fn a_client_that_does_not_read_its_answer_is_disconnected_over_tls_too() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("unread");
        let file = large_file(&env).await;
        let limits = ReadLimits {
            answer_pause: Duration::from_secs(1),
            ..ReadLimits::default()
        };
        let tls = Tls::load(&cert, &key).unwrap();
        let addr = serve_within(file.services.clone(), tls, limits).await;
        let tcp = TcpStream::connect(addr).await.unwrap();
        let stream = client(&pem, &[&rustls::version::TLS13])
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .unwrap();
        let (got, _) = read_after(stream, &file.request, limits.answer_pause * 4).await;
        assert!(got < file.bytes.len(), "the whole file came: {got}");
    })
    .await;
}
