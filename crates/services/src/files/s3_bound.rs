//! How much of an answer of an S3-compatible store is read (issue #1235). What a store says of an object in one answer binds no other: the
//! object may be replaced in between. So the size that bounds a read comes from the answer that is read, and an answer that gives none (one sent in
//! chunks, for example through a proxy) is read within the limit of its caller (issue #1839).

use headla_net::{HeaderMap, Reading, StatusCode};

/// The most of an answer that is read.
#[derive(Debug, Clone, Copy)]
pub(super) enum Most {
    /// This many bytes, whatever the answer says.
    Bytes(usize),
    /// The whole object, as long as the answer says it is, when it has at most this many bytes. One that comes without its length is read up to that.
    Whole(u64),
    /// The `len` bytes from `start` on that a `Range` asks for. A store that ignores `Range` sends the whole object: the part is cut out of it while
    /// it arrives (issue #1838), when the object has at most `whole` bytes; when it comes without its length, the part has to end within them.
    Part { start: u64, len: u64, whole: u64 },
}

impl Most {
    /// What to read of an answer with this status and these headers.
    pub fn of(self, status: StatusCode, headers: &HeaderMap) -> Reading {
        let ok = status == StatusCode::OK;
        match (self, length(headers)) {
            (Most::Bytes(most), _) => Reading::Whole(most),
            (Most::Whole(most), size) if ok && size.is_none_or(|size| size <= most) => {
                Reading::Whole(in_memory(size.unwrap_or(most)))
            }
            (Most::Part { len, .. }, _) if !ok => Reading::Whole(in_memory(len)),
            // Never more than the object has after `start`, so a part past its end reads nothing.
            (Most::Part { start, len, whole }, Some(size)) if size <= whole => Reading::Part {
                skip: start,
                len: in_memory(len.min(size.saturating_sub(start))),
            },
            // Its end is not known, so a part that would go past the limit is refused, never cut short.
            (Most::Part { start, len, whole }, None) if start.saturating_add(len) <= whole => {
                Reading::Part {
                    skip: start,
                    len: in_memory(len),
                }
            }
            (Most::Whole(_) | Most::Part { .. }, _) => Reading::Whole(0),
        }
    }
}

/// `bytes` as a length in memory.
fn in_memory(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(usize::MAX)
}

/// The `Content-Length` of an answer.
pub(super) fn length(headers: &HeaderMap) -> Option<u64> {
    headers.get("content-length")?.to_str().ok()?.parse().ok()
}

/// The first byte of the part in a 206 answer, as its `Content-Range` (`bytes 5-9/20`) says.
pub(super) fn part_start(headers: &HeaderMap) -> Option<u64> {
    let range = headers.get("content-range")?.to_str().ok()?;
    let (start, _) = range.strip_prefix("bytes ")?.split_once('-')?;
    start.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Extends no test: the tests of `s3_tests.rs` read from a store whose server always gives a length, and none of its objects is as large
    /// as the driver reads.
    #[test]
    fn an_answer_is_read_up_to_the_size_it_gives_itself() {
        let sized = |size: &str| {
            let mut headers = HeaderMap::new();
            headers.insert("content-length", size.parse().unwrap());
            headers
        };
        let part = |start| Most::Part {
            start,
            len: 5,
            whole: 90,
        };
        let object = Most::Whole(100);
        let whole = Reading::Whole;
        let cut = |skip, len| Reading::Part { skip, len };
        for (most, status, headers, wanted) in [
            (Most::Bytes(7), StatusCode::OK, sized("100"), whole(7)),
            (object, StatusCode::OK, sized("90"), whole(90)),
            (object, StatusCode::OK, sized("100"), whole(100)),
            (object, StatusCode::OK, sized("101"), whole(0)),
            // Without a length, or with one that is no number, the limit of the caller holds (issue #1839).
            (object, StatusCode::OK, sized("many"), whole(100)),
            (object, StatusCode::OK, HeaderMap::new(), whole(100)),
            (object, StatusCode::FORBIDDEN, sized("100"), whole(0)),
            (object, StatusCode::FORBIDDEN, HeaderMap::new(), whole(0)),
            (
                part(20),
                StatusCode::PARTIAL_CONTENT,
                sized("100"),
                whole(5),
            ),
            (part(20), StatusCode::OK, sized("90"), cut(20, 5)),
            // It ends past the end of the object, and it starts there or past it.
            (part(87), StatusCode::OK, sized("90"), cut(87, 3)),
            (part(90), StatusCode::OK, sized("90"), cut(90, 0)),
            (part(99), StatusCode::OK, sized("90"), cut(99, 0)),
            (part(20), StatusCode::OK, sized("91"), whole(0)),
            (part(20), StatusCode::OK, HeaderMap::new(), cut(20, 5)),
            (part(85), StatusCode::OK, HeaderMap::new(), cut(85, 5)),
            (part(86), StatusCode::OK, HeaderMap::new(), whole(0)),
            (part(u64::MAX), StatusCode::OK, HeaderMap::new(), whole(0)),
        ] {
            let read = most.of(status, &headers);
            assert_eq!(read, wanted, "{most:?} of {status} {headers:?}");
        }
    }
}
