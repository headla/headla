//! How long a stop of the server waits for a client that has connected and sent nothing (issue #1721): the same for a plain connection and
//! for one whose TLS handshake has not begun.

use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::timeout;

/// How long a connection on which nothing arrived yet may take for its first bytes when the server stops: a client sends its request right
/// after it has connected, so the request can be on its way.
const FIRST_BYTES: Duration = Duration::from_secs(2);

/// Drive `work` of one client to its end, and answer that. When the server stops before (`stopping` changes or loses its sender), it goes on
/// only while the client `is_silent`, for at most [`FIRST_BYTES`], and the answer is `None`: the caller decides what becomes of the client.
pub async fn until_stop<F: Future>(
    mut work: Pin<&mut F>,
    is_silent: impl Fn() -> bool,
    stopping: &mut watch::Receiver<()>,
) -> Option<F::Output> {
    tokio::select! {
        // The work first: what has arrived counts, also when the stop comes at the same moment.
        biased;
        ended = work.as_mut() => Some(ended),
        _ = stopping.changed() => first_bytes(work, is_silent).await,
    }
}

/// Drive `work` until its client has sent something, for at most [`FIRST_BYTES`]; how it ended, when it did.
async fn first_bytes<F: Future>(
    mut work: Pin<&mut F>,
    is_silent: impl Fn() -> bool,
) -> Option<F::Output> {
    let sent = poll_fn(|cx| match work.as_mut().poll(cx) {
        Poll::Ready(ended) => Poll::Ready(Some(ended)),
        Poll::Pending if is_silent() => Poll::Pending,
        Poll::Pending => Poll::Ready(None),
    });
    timeout(FIRST_BYTES, sent).await.unwrap_or(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;

    /// Closest tests: `a_stop_does_not_wait_for_a_connection_without_a_request` and
    /// `a_stop_serves_the_clients_that_had_connected_and_were_not_taken_yet` of `crates/server/tests/slow_clients/stopping.rs`: over a socket
    /// only the time tells whether a used connection was waited for, and a busy machine takes as long.
    #[tokio::test]
    async fn only_a_connection_on_which_nothing_arrived_is_waited_for_at_a_stop() {
        let (running, mut stopping) = watch::channel(());
        drop(running);
        let mut open = pin!(std::future::pending::<()>());
        // A limit that is over at once still looks once.
        let silent = until_stop(open.as_mut(), || true, &mut stopping);
        let looked = timeout(Duration::ZERO, silent).await;
        assert!(looked.is_err(), "its request can be on its way");
        let used = until_stop(open.as_mut(), || false, &mut stopping);
        let looked = timeout(Duration::ZERO, used).await;
        assert_eq!(looked, Ok(None), "it waits between two requests");
    }
}
