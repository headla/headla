//! The TCP connection of a client, which gives up on one that does not take in its answer (issue #1562; OWASP ASVS 5.0.0 V15.2.2).
//! TLS runs on top of it, so the bytes counted here are those that really leave, over plain HTTP and over TLS. The limit holds while a write
//! waits: the end of an answer that the system has already taken into its buffer is out of its reach ("Slow clients" of
//! `docs/connections.md`). All waits of one answer together have a limit too, which grows with what the client takes (issue #1859, `answer`).

use super::answer::{Answer, Pace};
use headla_api::http::edge::{ReadLimits, ANSWER_PAUSE_LIMIT};
use std::future::Future;
use std::io::{self, IoSlice, Write};
use std::pin::Pin;
use std::task::{ready, Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::OwnedSemaphorePermit;
use tokio::time::{sleep, Sleep};

/// What a connection answers that the runtime did not take back.
const GONE: io::ErrorKind = io::ErrorKind::NotConnected;

/// A client's connection. A write that waits for longer than the limit without a byte being taken fails, and the connection with it; so does
/// one whose answer waited too long in all.
#[derive(Debug)]
pub struct ClientStream {
    /// Gone only when the runtime did not take it back after a last try, which ends the connection.
    tcp: Option<TcpStream>,
    limit: Duration,
    pace: Pace,
    answer: Answer,
    /// Since when a write waits for room, and the end of its time.
    waiting: Option<(Instant, Pin<Box<Sleep>>)>,
    /// Its place among the connections of the server. Below `tcp`, so it is given back once the file of the connection is closed.
    _place: Option<OwnedSemaphorePermit>,
}

impl ClientStream {
    /// The connection with the limit of a real server.
    pub fn new(tcp: TcpStream) -> ClientStream {
        ClientStream {
            tcp: Some(tcp),
            limit: ANSWER_PAUSE_LIMIT,
            pace: Pace::default(),
            answer: Answer::default(),
            waiting: None,
            _place: None,
        }
    }

    /// Keep `place` for as long as the connection lives.
    pub fn in_place(mut self, place: Option<OwnedSemaphorePermit>) -> ClientStream {
        self._place = place;
        self
    }

    /// Give up after `limit` instead.
    pub fn give_up_after(&mut self, limit: Duration) {
        self.limit = limit;
    }

    /// Wait for the client as long as `limits` say.
    pub fn wait_within(&mut self, limits: &ReadLimits) {
        self.limit = limits.answer_pause;
        self.pace = Pace::of(limits);
    }

    /// What this connection knows of the answer it sends.
    pub fn answer(&self) -> Answer {
        self.answer.clone()
    }

    /// The write no longer waits.
    fn moved(&mut self) {
        if let Some((since, _)) = self.waiting.take() {
            self.answer.waited(since.elapsed());
        }
    }

    fn send(&mut self, cx: &mut Context<'_>, bytes: &[IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let tcp = self.tcp.as_mut().ok_or(GONE)?;
        let sent = Pin::new(tcp).poll_write_vectored(cx, bytes);
        if let Poll::Ready(result) = &sent {
            self.moved();
            self.answer.took(result.as_ref().map_or(0, |n| *n));
            return sent;
        }
        let limit = self.limit.min(self.answer.left(self.pace));
        let new = || (Instant::now(), Box::pin(sleep(limit)));
        let (_, end) = self.waiting.get_or_insert_with(new);
        ready!(end.as_mut().poll(cx));
        self.moved();
        Poll::Ready(self.last_try(cx, bytes))
    }

    /// The time is over. The system says that a connection has room only once about a third of its buffer is empty, which can be more than
    /// a megabyte, so a slow client that keeps reading may not have been noticed: write once without asking. When not even that takes a
    /// byte, or what it takes adds too little to the time of the answer, the connection is given up.
    ///
    /// The runtime writes only after the word of the system, so the socket leaves it for this one write, which never blocks. A second
    /// handle of the socket would need a free file descriptor, and a server full of slow clients has none (issue #1629).
    fn last_try(&mut self, cx: &mut Context<'_>, bytes: &[IoSlice<'_>]) -> io::Result<usize> {
        let tcp = self.tcp.take().ok_or(GONE)?;
        let mut tcp = tcp.into_std()?;
        let sent = tcp.write_vectored(bytes).map_err(why_it_ends);
        let sent = sent.and_then(|n| self.in_time(n));
        let tcp = TcpStream::from_std(tcp)?;
        if sent.is_err() {
            // What the system still holds of the answer is thrown away with the connection. That it cannot be is no news beside `sent`.
            let _ = tcp.set_zero_linger();
        }
        self.tcp = Some(tcp);
        // A read that waited on the socket was forgotten when the socket left the runtime: the task has to ask again.
        cx.waker().wake_by_ref();
        sent
    }

    /// `sent` bytes went out after the wait: an error when the time of the whole answer is over all the same.
    fn in_time(&self, sent: usize) -> io::Result<usize> {
        self.answer.took(sent);
        if self.answer.left(self.pace).is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the client reads its answer too slowly",
            ));
        }
        Ok(sent)
    }
}

/// The error of a connection whose last try failed: a socket without room says that the client does not read, any other error is its own.
fn why_it_ends(error: io::Error) -> io::Error {
    if error.kind() != io::ErrorKind::WouldBlock {
        return error;
    }
    io::Error::new(
        io::ErrorKind::TimedOut,
        "the client does not read its answer",
    )
}

impl AsyncRead for ClientStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let tcp = self.get_mut().tcp.as_mut().ok_or(GONE)?;
        Pin::new(tcp).poll_read(cx, buf)
    }
}

impl AsyncWrite for ClientStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.get_mut().send(cx, &[IoSlice::new(bytes)])
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.get_mut().send(cx, bytes)
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    /// Nothing is kept back here: what TCP took is on its way.
    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.answer.is_through();
        Poll::from(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let tcp = self.get_mut().tcp.as_mut().ok_or(GONE)?;
        Pin::new(tcp).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::time::timeout;

    /// The HTTP library sends a head and a body in one packet only over a stream that takes several pieces at once, and ends its side of a
    /// connection before it lets go of it. Closest tests: those of `crates/server/tests/slow_clients.rs`, whose clients see the same bytes
    /// in either case.
    #[tokio::test]
    async fn a_client_stream_takes_several_pieces_at_once_and_ends_its_side() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let mut stream = ClientStream::new(listener.accept().await.unwrap().0);
        assert!(stream.is_write_vectored());
        let pieces = [IoSlice::new(b"head "), IoSlice::new(b"body")];
        assert_eq!(stream.write_vectored(&pieces).await.unwrap(), 9);
        stream.write_all(b" end").await.unwrap();
        stream.shutdown().await.unwrap();
        let mut got = String::new();
        let end = timeout(Duration::from_secs(20), client.read_to_string(&mut got)).await;
        assert!(end.is_ok(), "the client still waits for more");
        assert_eq!(got, "head body end");
    }

    /// Closest test: `a_client_that_does_not_read_its_answer_is_disconnected` of `crates/server/tests/slow_clients.rs`, whose last try can
    /// only find a full socket: an error of the connection itself reaches the write before its time is over.
    #[test]
    fn only_a_full_socket_is_told_as_a_client_that_does_not_read() {
        let full = why_it_ends(io::ErrorKind::WouldBlock.into());
        assert_eq!(full.kind(), io::ErrorKind::TimedOut);
        assert_eq!(full.to_string(), "the client does not read its answer");
        let gone = why_it_ends(io::ErrorKind::ConnectionReset.into());
        assert_eq!(gone.kind(), io::ErrorKind::ConnectionReset);
    }
}
