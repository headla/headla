//! What a connection has heard from its client. The HTTP library closes a connection for the same reason in two cases, which only
//! this can tell apart: a client that is slow with its headers (a security event, issue #1570), and one that simply has no further
//! request, as every browser and proxy leaves its connections.

use super::framing::Framing;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Shared by the stream of a connection, which notes the bytes, and by whoever asks when the connection has ended.
#[derive(Debug, Clone, Default)]
pub struct Heard(Arc<Mutex<Framing>>);

impl Heard {
    /// These bytes came.
    pub fn bytes(&self, bytes: &[u8]) {
        if let Ok(mut framing) = self.0.lock() {
            framing.feed(bytes);
        }
    }

    /// No byte came yet.
    pub fn is_silent(&self) -> bool {
        self.0.lock().is_ok_and(|framing| framing.is_silent())
    }

    /// For a connection that was closed while it waited for headers: did the client leave it after a whole request, without a byte of
    /// a further one? It does not matter when such a byte came: also one that came together with the request before is a header that is
    /// not complete. A client that never sent a whole request is not idle, also when it sent nothing.
    pub fn was_idle(&self) -> bool {
        self.0.lock().is_ok_and(|framing| framing.is_idle())
    }
}

/// `io` with an ear: the same stream, and what it hears from now on.
pub fn listen<T: AsyncRead + AsyncWrite>(io: T) -> (impl AsyncRead + AsyncWrite + use<T>, Heard) {
    let (read, write) = tokio::io::split(io);
    let heard = Heard::default();
    let listening = Listening {
        io: read,
        heard: heard.clone(),
    };
    (tokio::io::join(listening, write), heard)
}

/// The side of a stream that is read, which notes in `heard` the bytes that arrive.
struct Listening<T> {
    io: T,
    heard: Heard,
}

impl<T: AsyncRead + Unpin> AsyncRead for Listening<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.io).poll_read(cx, buf);
        if let Some(new) = buf.filled().get(before..) {
            self.heard.bytes(new);
        }
        read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    /// Closest test: `a_client_is_idle_only_after_a_whole_request_and_before_the_next_byte` of the framing, which has no stream.
    #[tokio::test]
    async fn the_stream_notes_each_byte_once_also_when_a_reader_already_holds_some() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap());
        let (client, accepted) = tokio::join!(client, listener.accept());
        let mut client = client.unwrap();
        let (mut server, heard) = listen(accepted.unwrap().0);
        // The answer still goes out in one write of several pieces, without a copy of the body.
        assert!(server.is_write_vectored());
        assert!(!heard.was_idle(), "it never sent a byte");
        assert!(heard.is_silent());
        let asked = b"POST / HTTP/1.1\r\nContent-Length: 4\r\n\r\nbody";
        // One buffer that fills up over several reads: what it held before a read is not heard again.
        let mut held = [0; 64];
        let mut held = ReadBuf::new(&mut held);
        for piece in asked.chunks(5) {
            assert!(!heard.was_idle(), "{:?}", held.filled());
            client.write_all(piece).await.unwrap();
            let read = std::future::poll_fn(|cx| Pin::new(&mut server).poll_read(cx, &mut held));
            read.await.unwrap();
            assert!(!heard.is_silent(), "{:?}", held.filled());
        }
        assert!(heard.was_idle());
        // The end of the stream is no byte.
        client.shutdown().await.unwrap();
        assert_eq!(server.read(&mut [0; 3]).await.unwrap(), 0);
        assert!(heard.was_idle());
    }
}
