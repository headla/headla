//! Serving the connections of a listener, plain or TLS alike, with a limit on how long a client may take to send its headers
//! (issue #1487; OWASP ASVS 5.0.0 V15.2.2) and to take in its answer (issue #1562). `axum::serve` gives the HTTP library no timer,
//! and without one the library waits for ever, so the connections are served with the library's own builder here. The limit on the body
//! is a layer of the API (`headla_api::http::middleware::limit_pauses`); all limits stand in `headla_api::http::edge`.
//! The connections that are open at once have a limit too (issue #1859, `capacity`), and each knows of the answer it sends (`answer`).
//! A client that meets the limit on the headers is a security event (issue #1570), one that is idle between two requests is not.
//! An ordered stop lets the open requests finish within a limit of its own (issue #1529).

mod answer;
mod arrival;
mod backlog;
mod capacity;
mod framing;
mod heard;
mod stream;

pub use arrival::until_stop;
pub use backlog::{close, BACKLOG};
pub use capacity::{place, room, Room};
pub use stream::ClientStream;

use crate::tls::TlsListener;
use crate::{service_with, AppService};
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{ConnectInfo, Request};
use axum::serve::Listener;
use axum::BoxError;
use headla_api::http::edge::ReadLimits;
use headla_api::http::middleware::headers_too_slow;
use headla_api::Edge;
use headla_services::Services;
use heard::{listen, Heard};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use hyper_util::service::TowerToHyperService;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tokio_rustls::server::TlsStream;
use tower::ServiceExt;

/// A listener whose connections are a [`ClientStream`], bare or below TLS, so none is served without the limit on an unread answer.
pub trait Clients: Send + 'static {
    /// The connection the HTTP library reads and writes.
    type Io: AsyncRead + AsyncWrite + Unpin + Send + 'static;

    /// The next client and its address, once it has a place in `room`. A listener that takes clients ahead of this call, as the one of TLS
    /// does for their handshakes, was given its room when it started and counts them there.
    fn next(&mut self, room: &Room) -> impl Future<Output = (Self::Io, SocketAddr)> + Send;

    /// Close the port. The clients that had connected and were not handed over yet come from the receiver, which ends after the last.
    fn close(self) -> mpsc::Receiver<(Self::Io, SocketAddr)>;

    /// The connection of the client below it.
    fn stream(io: &mut Self::Io) -> &mut ClientStream;
}

impl Clients for TcpListener {
    type Io = ClientStream;

    async fn next(&mut self, room: &Room) -> (ClientStream, SocketAddr) {
        let place = place(room).await;
        let (tcp, peer) = Listener::accept(self).await;
        (ClientStream::new(tcp).in_place(place), peer)
    }

    fn close(self) -> mpsc::Receiver<(ClientStream, SocketAddr)> {
        let (send, last) = mpsc::channel(BACKLOG);
        for (tcp, peer) in close(self) {
            // There is room for all of them, and the receiver is right here.
            let _ = send.try_send((ClientStream::new(tcp), peer));
        }
        last
    }

    fn stream(io: &mut ClientStream) -> &mut ClientStream {
        io
    }
}

impl Clients for TlsListener {
    type Io = TlsStream<ClientStream>;

    async fn next(&mut self, _: &Room) -> (Self::Io, SocketAddr) {
        self.accept().await
    }

    fn close(self) -> mpsc::Receiver<(Self::Io, SocketAddr)> {
        self.last()
    }

    fn stream(io: &mut Self::Io) -> &mut ClientStream {
        io.get_mut().0
    }
}

/// The request as the app reads it: with the address of the connection it came over (`ConnectInfo<SocketAddr>`).
fn from_peer<B>(peer: SocketAddr, mut req: Request<B>) -> Request
where
    B: HttpBody<Data = Bytes> + Send + 'static,
    B::Error: Into<BoxError>,
{
    req.extensions_mut().insert(ConnectInfo(peer));
    req.map(Body::new)
}

/// How the HTTP library names the end of a connection whose headers did not arrive in time. It reaches this crate as a boxed error
/// whose type only the library itself can name; the tests of `crates/server/tests/slow_clients.rs` hold the text to its version.
const HEADERS_TIMED_OUT: &str = "read header from client timeout";

/// Tell of a connection that ended with an error: a security event when the client was slow with its headers.
fn ended_early(peer: SocketAddr, error: &str, heard: &Heard) {
    if error == HEADERS_TIMED_OUT && !heard.was_idle() {
        headers_too_slow(peer.ip());
    } else {
        tracing::debug!(%peer, error, "a connection ended early");
    }
}

/// Serve the app on every connection of `listener`, until the task is dropped, and the open connections with it.
pub async fn serve<L: Clients>(listener: L, services: Arc<Services>, edge: Edge) {
    let never = std::future::pending();
    serve_until(listener, services, edge, (never, Duration::ZERO)).await;
}

/// Serve the app on every connection of `listener`, until `asked` ends. Then the port is closed and no new connection is taken, but the clients
/// that had connected before are still served, also when their handshake is under way (issue #1721). A connection with no request on it is
/// closed. The open requests and those last clients have `limit` to finish; what is left after that is cut, so no client can hold the stop.
/// A connection whose next request has not sent all of its headers within `edge.read_limits.headers` is closed, also one that sends nothing,
/// and so is one whose client takes in nothing of its answer for `edge.read_limits.answer_pause`.
pub async fn serve_until<L: Clients>(
    mut listener: L,
    services: Arc<Services>,
    edge: Edge,
    (asked, limit): (impl Future<Output = ()> + Send, Duration),
) {
    // Every connection holds a receiver; dropping the sender tells them all to stop.
    let (running, stopping) = watch::channel(());
    let room = room(edge.holds.connections);
    let mut server = Server::new(services, edge, stopping);
    let mut open = JoinSet::new();
    let mut asked = pin!(asked);
    loop {
        tokio::select! {
            // The stop first: whoever is taken after it is one of the last clients.
            biased;
            () = &mut asked => break,
            // A connection that ended is forgotten.
            Some(_) = open.join_next() => {}
            client = listener.next(&room) => {
                open.spawn(server.connection::<L>(client));
            }
        }
    }
    let mut last = listener.close();
    drop(running);
    // The last clients get one answer each, which says that the connection ends.
    server.http.http1().keep_alive(false);
    let all = async {
        while let Some(client) = last.recv().await {
            open.spawn(server.connection::<L>(client));
        }
        while open.join_next().await.is_some() {}
    };
    if timeout(limit, all).await.is_err() {
        // Those that ended while the last clients were waited for are not cut.
        while open.try_join_next().is_some() {}
        // Clients in a TLS handshake or waiting for one, and those whose handshake is done but who were not taken.
        let still_connecting = !(last.is_closed() && last.is_empty());
        tracing::warn!(
            open = open.len(),
            still_connecting,
            "clients that did not finish in time were cut"
        );
    }
}

/// What every connection is served with.
struct Server {
    http: Builder<TokioExecutor>,
    app: AppService,
    limits: ReadLimits,
    /// Changes, by the end of its sender, when the server stops.
    stopping: watch::Receiver<()>,
}

impl Server {
    fn new(services: Arc<Services>, edge: Edge, stopping: watch::Receiver<()>) -> Server {
        // HTTP/1.1 only: a builder that guesses the version waits for the first bytes with no limit.
        let mut http = Builder::new(TokioExecutor::new()).http1_only();
        http.http1()
            .timer(TokioTimer::new())
            .header_read_timeout(edge.read_limits.headers);
        Server {
            http,
            limits: edge.read_limits,
            app: service_with(services, edge),
            stopping,
        }
    }

    /// Serve one client until its connection ends, or until its open request has its answer when the server stops.
    fn connection<L: Clients>(
        &self,
        (mut io, peer): (L::Io, SocketAddr),
    ) -> impl Future<Output = ()> + Send + use<L> {
        let stream = L::stream(&mut io);
        stream.wait_within(&self.limits);
        let answer = stream.answer();
        let (io, heard) = listen(io);
        let app = self.app.clone();
        let app = app.map_request(move |req| from_peer(peer, req));
        let app = app.map_response(move |response| answer.begins(response));
        let (http, mut stopping) = (self.http.clone(), self.stopping.clone());
        async move {
            let service = TowerToHyperService::new(app);
            let mut connection = pin!(http.serve_connection(TokioIo::new(io), service));
            let is_silent = || heard.is_silent();
            let ended = match until_stop(connection.as_mut(), is_silent, &mut stopping).await {
                Some(ended) => ended,
                // Without the wait for the first bytes the HTTP library would close the connection at once, and with it a request that is on
                // its way.
                None => {
                    connection.as_mut().graceful_shutdown();
                    connection.await
                }
            };
            if let Err(e) = ended {
                ended_early(peer, &e.to_string(), &heard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rate limits and the sign-in locks count by this address. No test over a socket can tell a lost one: every client of a
    /// test comes from this machine.
    #[test]
    fn a_request_keeps_what_it_is_and_gets_the_address_of_its_connection() {
        let peer = SocketAddr::from(([203, 0, 113, 9], 5000));
        let asked = Request::builder()
            .uri("/server/ping")
            .body(Body::empty())
            .unwrap();
        let read = from_peer(peer, asked);
        assert_eq!(read.uri(), "/server/ping");
        let known = read.extensions().get::<ConnectInfo<SocketAddr>>();
        assert_eq!(known.map(|c| c.0), Some(peer));
    }
}
