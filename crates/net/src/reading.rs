//! How much of the body of an answer is read and kept (issue #1838): the whole body up to a limit, or a part of it. A part is cut out while the
//! body arrives, so it never takes the memory of the whole body.

use bytes::Bytes;
use http_body_util::{BodyExt, Limited};
use std::pin::pin;

/// What to read of the body of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// The whole body; one of more than this many bytes is an error.
    Whole(usize),
    /// The bytes after the first `skip`, at most `len` of them (fewer when the body ends before). The skipped bytes are dropped as they arrive,
    /// and nothing is read after the part. Memory for `len` bytes is taken at once, so the caller limits it.
    Part { skip: u64, len: usize },
}

impl Reading {
    /// Read `body` this far.
    pub(crate) async fn read<B>(self, body: B) -> Result<Vec<u8>, String>
    where
        B: BodyExt<Data = Bytes>,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let (skip, len) = match self {
            Reading::Whole(most) => {
                let whole = Limited::new(body, most).collect().await;
                return whole
                    .map(|b| b.to_bytes().to_vec())
                    .map_err(|e| e.to_string());
            }
            Reading::Part { skip, len } => (skip, len),
        };
        let mut body = pin!(body);
        let mut cut = Cut::new(skip, len);
        while !cut.is_full() {
            let Some(frame) = body.frame().await else {
                break;
            };
            let frame = frame.map_err(|e| e.into().to_string())?;
            if let Some(data) = frame.data_ref() {
                cut.take(data);
            }
        }
        Ok(cut.kept)
    }
}

/// A part that is cut out of a body piece by piece: it holds the bytes of the part and nothing else.
struct Cut {
    /// The bytes still to drop before the part begins.
    skip: u64,
    len: usize,
    kept: Vec<u8>,
}

impl Cut {
    fn new(skip: u64, len: usize) -> Cut {
        Cut {
            skip,
            len,
            kept: Vec::with_capacity(len),
        }
    }

    /// Is the part whole?
    fn is_full(&self) -> bool {
        self.kept.len() == self.len
    }

    /// Copy what belongs to the part out of the next bytes of the body.
    fn take(&mut self, data: &[u8]) {
        let before = usize::try_from(self.skip)
            .unwrap_or(usize::MAX)
            .min(data.len());
        self.skip -= before as u64;
        let missing = self.len - self.kept.len();
        let rest = &data[before..];
        self.kept
            .extend_from_slice(&rest[..rest.len().min(missing)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Extends no test: `a_part_of_a_body_is_read_and_nothing_after_it` (`tests/part_of_a_body.rs`) sees what comes out of a real
    /// connection, not what is held while the body arrives.
    #[test]
    fn a_part_of_a_large_body_never_takes_more_memory_than_the_part() {
        let body: Vec<u8> = (0..10_000_000_u32).map(|n| (n % 251) as u8).collect();
        for (skip, len) in [
            (0, 1000),
            (5_000_000, 262_144),
            (9_999_500, 1000),
            (10_000_000, 10),
            (u64::MAX, 10),
            (7, 0),
        ] {
            let mut cut = Cut::new(skip, len);
            for piece in body.chunks(16 * 1024) {
                cut.take(piece);
                assert!(cut.kept.capacity() <= len, "{skip} {len}");
            }
            let from = usize::try_from(skip).unwrap().min(body.len());
            let wanted = &body[from..(from + len).min(body.len())];
            assert!(cut.kept == wanted, "{skip} {len}");
            assert_eq!(cut.is_full(), wanted.len() == len, "{skip} {len}");
        }
    }
}
