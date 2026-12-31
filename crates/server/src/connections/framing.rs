//! Where in its requests a client stands: before one, or inside one. The HTTP library knows it, but does not tell why a connection
//! that ran out of time was still waiting, so the bytes are followed here (RFC 9112 sections 2.2, 6.3 and 7.1). Nothing is decided
//! about a request with this, and nothing is refused: the library reads the same bytes, and it closes a connection whose framing is
//! wrong. What stands here therefore only has to be right for requests that the library accepts.

/// The part of a request that the next byte belongs to.
#[derive(Debug, Default, PartialEq)]
enum At {
    /// No byte of a further request came yet.
    #[default]
    Between,
    Head,
    /// So many bytes of a body with a length are missing, or of a chunk with the line end after it.
    Data {
        missing: u64,
        chunked: bool,
    },
    ChunkSize,
    Trailers,
}

/// How long the body is, as the head says so far.
#[derive(Debug, Default, Clone, Copy)]
enum Body {
    #[default]
    None,
    Length(u64),
    Chunked,
}

/// Follows the bytes of one connection.
#[derive(Debug, Default)]
pub struct Framing {
    at: At,
    body: Body,
    /// The line that has not ended yet. The library limits a head, the extensions of a chunk and the trailers, and with them this.
    line: Vec<u8>,
    served: bool,
}

impl Framing {
    /// A whole request came, and no byte of a further one.
    pub fn is_idle(&self) -> bool {
        self.served && self.at == At::Between
    }

    /// Nothing of a request came yet, also not of one before.
    pub fn is_silent(&self) -> bool {
        !self.served && self.at == At::Between
    }

    /// The next bytes that came, in pieces of any size.
    pub fn feed(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let taken = self.take(bytes);
            // Every piece takes at least one byte; one that did not would be asked for ever.
            if taken == 0 {
                return;
            }
            bytes = bytes.get(taken..).unwrap_or_default();
        }
    }

    /// Read the first part of `bytes`: the rest of a body or chunk, or the rest of a line. How many bytes that were.
    fn take(&mut self, bytes: &[u8]) -> usize {
        if let At::Data { missing, chunked } = self.at {
            let here = usize::try_from(missing).map_or(bytes.len(), |n| n.min(bytes.len()));
            self.at = match (missing.saturating_sub(here as u64), chunked) {
                (0, true) => At::ChunkSize,
                (0, false) => self.end(),
                (missing, chunked) => At::Data { missing, chunked },
            };
            return here;
        }
        // Empty lines before a request are no part of it.
        if self.at == At::Between {
            if matches!(bytes.first(), Some(b'\r' | b'\n')) {
                return 1;
            }
            self.at = At::Head;
        }
        let Some(end) = bytes.iter().position(|b| *b == b'\n') else {
            self.line.extend_from_slice(bytes);
            return bytes.len();
        };
        self.line.extend_from_slice(&bytes[..end]);
        let line = std::mem::take(&mut self.line);
        self.at = self.after(line.trim_ascii_end());
        end + 1
    }

    /// Where the client stands after this line of a head, of the chunk sizes or of the trailers.
    fn after(&mut self, line: &[u8]) -> At {
        match self.at {
            At::ChunkSize => match chunk_size(line) {
                0 => At::Trailers,
                size => At::Data {
                    missing: size.saturating_add(2),
                    chunked: true,
                },
            },
            At::Trailers if line.is_empty() => self.end(),
            At::Trailers => At::Trailers,
            _ if line.is_empty() => match std::mem::take(&mut self.body) {
                Body::Chunked => At::ChunkSize,
                Body::Length(missing) if missing > 0 => At::Data {
                    missing,
                    chunked: false,
                },
                _ => self.end(),
            },
            _ => {
                self.body = body_after(self.body, line);
                At::Head
            }
        }
    }

    /// The request is whole.
    fn end(&mut self) -> At {
        self.served = true;
        At::Between
    }
}

/// How long the body is, now that this line of the head is known. The library accepts no other transfer coding than one that ends
/// with `chunked`, and takes it before a length.
fn body_after(before: Body, line: &[u8]) -> Body {
    let mut parts = line.splitn(2, |b| *b == b':');
    let name = parts.next().unwrap_or_default();
    let value = parts.next().unwrap_or_default().trim_ascii();
    if name.eq_ignore_ascii_case(b"transfer-encoding") {
        return Body::Chunked;
    }
    match before {
        Body::Chunked => Body::Chunked,
        _ if name.eq_ignore_ascii_case(b"content-length") => Body::Length(number(value, 10)),
        other => other,
    }
}

/// The size in front of a chunk, without its extensions.
fn chunk_size(line: &[u8]) -> u64 {
    let size = line.split(|b| *b == b';').next().unwrap_or_default();
    number(size.trim_ascii(), 16)
}

/// The number that these digits write; 0 for what is none, which the library refuses.
fn number(digits: &[u8], radix: u32) -> u64 {
    std::str::from_utf8(digits)
        .ok()
        .and_then(|digits| u64::from_str_radix(digits, radix).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PING: &str = "GET /server/ping HTTP/1.1\r\nHost: x\r\n\r\n";

    /// Whether a client that sent `sent` is idle; the same must come out for the whole at once and for one byte at a time.
    fn idle(sent: &str) -> bool {
        let mut whole = Framing::default();
        whole.feed(sent.as_bytes());
        let mut dripped = Framing::default();
        for byte in sent.as_bytes().chunks(1) {
            dripped.feed(byte);
        }
        assert_eq!(whole.is_idle(), dripped.is_idle(), "{sent:?}");
        whole.is_idle()
    }

    /// Closest test: `a_further_request_that_stops_half_way_is_an_event_however_its_first_bytes_came` of
    /// `crates/server/tests/slow_clients.rs`, which waits for the limit of the server in every case.
    #[test]
    fn a_client_is_idle_only_after_a_whole_request_and_before_the_next_byte() {
        for whole in [
            PING,
            "GET / HTTP/1.1\nHost: x\n\n",
            "POST / HTTP/1.1\r\nContent-Length: 0\r\n\r\n",
            "POST / HTTP/1.1\r\ncontent-LENGTH:  0012 \r\nHost: x\r\n\r\n{\"a\":\r\n\r\n10}",
            "POST / HTTP/1.1\r\nContent-Length: 3\r\nContent-Length: 3\r\n\r\nabc",
            "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\nContent-Length: 1\r\n\r\n3\r\nabc\r\n0\r\n\r\n",
            "POST / HTTP/1.1\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n",
            // Chunks with line ends inside, a size in hexadecimal digits, an extension, and trailers, which set no length.
            "POST / HTTP/1.1\r\ntransfer-encoding: Chunked\r\n\r\n4\r\n\r\n\r\n\r\n1A ; a=b\r\nabcdefghijklmnopqrstuvwxyz\r\n0\r\nX-Sum: 1\r\nContent-Length: 9\r\n\r\n",
        ] {
            assert!(idle(whole), "{whole:?}");
            assert!(idle(&format!("\r\n{whole}\r\n")), "{whole:?}: empty lines");
            assert!(idle(&format!("{whole}{PING}")), "{whole:?}: and another");
            assert!(!idle(&format!("{whole}G")), "{whole:?}: and one more byte");
            assert!(!idle(&format!("{whole}\r\nGET / HTTP/1.1\r\n")), "{whole:?}");
            // At no byte before its end is it whole.
            for end in 0..whole.len() {
                assert!(!idle(&whole[..end]), "{:?}", &whole[..end]);
            }
        }
        assert!(!idle(""), "it never sent a byte");
        assert!(!idle("\r\n"), "it never sent a request");
    }

    /// The longest length there is: such a request never ends, and nothing overflows.
    #[test]
    fn a_body_of_the_greatest_length_does_not_end() {
        let head = "POST / HTTP/1.1\r\n";
        assert!(!idle(&format!(
            "{head}Content-Length: {}\r\n\r\nab{PING}",
            u64::MAX
        )));
        assert!(!idle(&format!(
            "{head}Transfer-Encoding: chunked\r\n\r\n{:x}\r\nab{PING}",
            u64::MAX
        )));
    }
}
