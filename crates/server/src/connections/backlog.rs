//! The clients that wait in the system when the port closes (issue #1721). For a client a connection stands once the system has answered it,
//! which is before the server takes it, so its request may already have arrived. The system cuts whoever still waits when the port closes.

use std::io;
use std::net::SocketAddr;
use tokio::net::{TcpListener, TcpStream};

#[cfg(test)]
#[path = "../../tests/common/capture.rs"]
mod capture;

/// The most clients taken while the port closes: as many as the system lets wait (the runtime asks it for 1024, and Linux holds one more).
/// A flood of new clients can therefore not hold the port open.
pub const BACKLOG: usize = 1025;

/// Close the port of `listener`; the clients that waited, in the order in which they came. It does not wait for anything.
pub fn close(listener: TcpListener) -> Vec<(TcpStream, SocketAddr)> {
    // Asked directly: the runtime learns of a waiting client only when it next looks for news of its sockets.
    let listener = match listener.into_std() {
        Ok(listener) => listener,
        Err(e) => {
            not_taken(&e);
            return Vec::new();
        }
    };
    taken(|| {
        let (tcp, peer) = listener.accept()?;
        tcp.set_nonblocking(true)?;
        Ok((TcpStream::from_std(tcp)?, peer))
    })
}

/// What `accept` gives until nobody waits any more, in at most [`BACKLOG`] tries.
fn taken<T>(mut accept: impl FnMut() -> io::Result<T>) -> Vec<T> {
    let mut clients = Vec::new();
    for _ in 0..BACKLOG {
        match accept() {
            Ok(client) => clients.push(client),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            // It counts as a try, and those behind it are still there.
            Err(e) if of_one_client(&e) => {}
            Err(e) => {
                not_taken(&e);
                break;
            }
        }
    }
    clients
}

/// Whether an error of `accept` is that of the one client it would have given: the client gave up, or its network failed. Linux answers the
/// network errors that wait on the new socket this way (`man 2 accept`). Any other error, such as too many open files, would come again.
fn of_one_client(error: &io::Error) -> bool {
    use io::ErrorKind as Kind;
    // Those without a kind: ENONET, EPROTO, ENOPROTOOPT, EOPNOTSUPP and EHOSTDOWN.
    let on_linux = matches!(error.raw_os_error(), Some(64 | 71 | 92 | 95 | 112));
    let kind = matches!(
        error.kind(),
        Kind::ConnectionAborted
            | Kind::ConnectionReset
            | Kind::ConnectionRefused
            | Kind::TimedOut
            | Kind::HostUnreachable
            | Kind::NetworkUnreachable
            | Kind::NetworkDown
            // A firewall rule forbids this client.
            | Kind::PermissionDenied
    );
    kind || (cfg!(target_os = "linux") && on_linux)
}

/// Tell that the clients that still waited are cut.
fn not_taken(error: &io::Error) {
    tracing::warn!(%error, "could not take the clients that still waited when the port closed");
}

#[cfg(test)]
mod tests {
    use super::capture::capture;
    use super::*;
    use std::io::ErrorKind;

    /// Closest test: `a_stop_serves_the_clients_that_had_connected_and_were_not_taken_yet` of `crates/server/tests/slow_clients/stopping.rs`:
    /// Linux hands over a client of this machine that gave up as if it were there, so no test over a socket meets these errors.
    #[tokio::test]
    async fn a_client_that_gave_up_does_not_end_the_taking_of_those_behind_it() {
        let (log, _guard) = capture().await;
        let mut waiting = vec![
            Ok(1),
            Err(ErrorKind::ConnectionAborted.into()),
            Ok(2),
            Err(ErrorKind::ConnectionReset.into()),
            Err(ErrorKind::HostUnreachable.into()),
            Ok(3),
        ];
        // A "protocol error", which has no kind of its own.
        #[cfg(target_os = "linux")]
        waiting.extend([Err(io::Error::from_raw_os_error(71)), Ok(4)]);
        let all = waiting.iter().flatten().copied().collect::<Vec<_>>();
        waiting.extend([Err(ErrorKind::WouldBlock.into()), Ok(9)]);
        let mut waiting = waiting.into_iter();
        assert_eq!(taken(|| waiting.next().unwrap()), all);
        assert_eq!(log.text(), "", "nothing went wrong");
    }

    /// Closest test: the one above, whose errors each concern one client only.
    #[tokio::test]
    async fn an_error_that_lasts_ends_the_taking_and_is_logged_once() {
        let (log, _guard) = capture().await;
        // Too many open files.
        let mut waiting = [Ok(1), Err(io::Error::from_raw_os_error(24)), Ok(2)].into_iter();
        assert_eq!(taken(|| waiting.next().unwrap()), [1]);
        let text = log.text();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(
            text.contains("WARN") && text.contains("os error 24"),
            "{text}"
        );
    }

    /// Closest test: the first one above, whose clients come to an end.
    #[test]
    fn a_flood_of_clients_does_not_hold_the_port_open() {
        assert_eq!(taken(|| Ok(())).len(), BACKLOG);
        let mut tries = 0;
        let gave_up = taken(|| {
            tries += 1;
            // Not without an end, so that a missing limit fails this test instead of holding it.
            let kind = if tries > 2 * BACKLOG {
                ErrorKind::WouldBlock
            } else {
                ErrorKind::ConnectionAborted
            };
            Err::<(), _>(kind.into())
        });
        assert_eq!((gave_up.len(), tries), (0, BACKLOG));
    }
}
