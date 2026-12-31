//! The listener of the TLS server: it takes connections, does their handshakes side by side, and hands over those that succeeded.

use super::Tls;
use crate::connections::{close, place, room, until_stop, ClientStream, Room};
use axum::serve::Listener;
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch, OwnedSemaphorePermit};
use tokio_rustls::server::TlsStream;

/// Longest a client may take to finish the handshake.
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
/// Most handshakes under way at once.
const HANDSHAKES: usize = 256;

/// A client whose handshake succeeded, and its address.
type Secured = (TlsStream<ClientStream>, SocketAddr);
/// The place of a client among the handshakes, and the one among the connections.
type Places = (Option<OwnedSemaphorePermit>, Option<OwnedSemaphorePermit>);

/// Accepts TCP connections, finishes their TLS handshake in the background and hands over the
/// ones that succeeded. A failed handshake (a plain-HTTP client, an old protocol, a timeout) only
/// costs that connection.
pub struct TlsListener {
    ready: mpsc::Receiver<Secured>,
    /// The port is open as long as this lives.
    port: watch::Sender<()>,
    local: SocketAddr,
}

impl std::fmt::Debug for TlsListener {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TlsListener").finish_non_exhaustive()
    }
}

impl TlsListener {
    /// Take clients from `tcp`, as many at once as `connections` says (`Holds::connections`). A client counts from before its handshake until
    /// its connection ends (issue #1959), so those that never finish the handshake cannot use up the open files.
    pub fn start(
        tcp: TcpListener,
        tls: Arc<Tls>,
        connections: Option<usize>,
    ) -> io::Result<TlsListener> {
        let local = tcp.local_addr()?;
        let (send, ready) = mpsc::channel(64);
        let (port, closed) = watch::channel(());
        let shaking = Shaking {
            send,
            tls,
            closed,
            handshakes: room(Some(HANDSHAKES)),
            connections: room(connections),
        };
        tokio::spawn(shaking.run(tcp));
        Ok(TlsListener { ready, port, local })
    }

    /// Close the port; the clients that had connected before still finish their handshake and come from the receiver, which ends after the
    /// last of them (issue #1721). Dropping the receiver gives them up.
    pub fn last(self) -> mpsc::Receiver<Secured> {
        drop(self.port);
        self.ready
    }
}

/// The side of the listener that runs in the background.
struct Shaking {
    send: mpsc::Sender<Secured>,
    tls: Arc<Tls>,
    /// Changes, by the end of its sender, when the port closes.
    closed: watch::Receiver<()>,
    /// For each handshake under way, also until the server takes the client.
    handshakes: Room,
    /// For each client, from before its handshake until its connection ends.
    connections: Room,
}

impl Shaking {
    /// Take clients until the port closes (also by dropping the listener), then those that still waited in the system.
    async fn run(self, tcp: TcpListener) {
        let mut closed = self.closed.clone();
        loop {
            let accepted = tokio::select! {
                // First: the port closes at once, not after one more client.
                biased;
                _ = closed.changed() => break,
                accepted = self.next(&tcp) => accepted,
            };
            match accepted {
                Ok((client, permits)) => self.shake(client, permits),
                Err(e) => {
                    tracing::warn!(error = %e, "could not accept a connection");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
        // They are open already, so they need no place among the connections.
        for client in close(tcp) {
            tokio::select! {
                // Nobody takes them any more.
                () = self.send.closed() => return,
                handshake = place(&self.handshakes) => self.shake(client, (handshake, None)),
            }
        }
    }

    /// The next client, once there is room for one more connection and one more handshake, with its places among them.
    async fn next(&self, tcp: &TcpListener) -> io::Result<((TcpStream, SocketAddr), Places)> {
        let connection = place(&self.connections).await;
        let handshake = place(&self.handshakes).await;
        Ok((tcp.accept().await?, (handshake, connection)))
    }

    /// Do the handshake of one client in the background and hand it over.
    fn shake(&self, (stream, peer): (TcpStream, SocketAddr), (handshake, connection): Places) {
        let Some(acceptor) = self.tls.acceptor() else {
            return;
        };
        let (send, mut closed) = (self.send.clone(), self.closed.clone());
        tokio::spawn(async move {
            let shaken = async {
                begun(&stream, &mut closed).await?;
                let client = ClientStream::new(stream).in_place(connection);
                Some(acceptor.accept(client).await)
            };
            match tokio::time::timeout(HANDSHAKE_LIMIT, shaken).await {
                Ok(None) => tracing::debug!(%peer, "a client sent nothing before the stop"),
                Ok(Some(Ok(secured))) => {
                    let _ = send.send((secured, peer)).await;
                }
                Ok(Some(Err(e))) => crate::security::handshake_failed(&peer, &e.to_string()),
                Err(_) => crate::security::handshake_failed(&peer, "timed out"),
            }
            drop(handshake);
        });
    }
}

/// Wait until something has arrived from the client, its end or an error too; `None` when the port `closed` and still nothing came.
async fn begun(stream: &TcpStream, closed: &mut watch::Receiver<()>) -> Option<()> {
    let arrived = pin!(async {
        // Only looked at: the handshake reads the byte, and meets the error, itself.
        let _ = stream.peek(&mut [0; 1]).await;
    });
    until_stop(arrived, || true, closed).await
}

impl Listener for TlsListener {
    type Io = TlsStream<ClientStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            if let Some(accepted) = self.ready.recv().await {
                return accepted;
            }
            // The accept task ended (it only does when the port was closed): wait for ever.
            std::future::pending::<()>().await;
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(self.local)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tls_pair::pair;
    use super::*;

    /// Closest tests: those of `crates/server/tests/tls.rs`, which give the listener away to the server and so cannot ask it anything.
    #[tokio::test]
    async fn a_listener_knows_its_address_and_writes_only_its_name() {
        let (cert, key, _) = pair("listener");
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = tcp.local_addr().unwrap();
        let listener = TlsListener::start(tcp, Tls::load(&cert, &key).unwrap(), None).unwrap();
        assert_eq!(listener.local_addr().unwrap(), addr);
        assert_eq!(format!("{listener:?}"), "TlsListener { .. }");
    }
}
