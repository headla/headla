//! What the reader of an upload form holds before it finds a part of the form (issue #1489). It keeps every byte until then, so a form that never
//! has a part would fill the memory, whatever the budget for files (`super::intake`). [`Ahead`] ends such a form.

use super::intake::AHEAD;
use futures::stream::{self, BoxStream, Stream, StreamExt};
use std::io::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{ready, Poll};

/// The bytes that came in since the reader last found something in them.
#[derive(Debug, Clone, Default)]
pub struct Ahead(Arc<AtomicUsize>);

impl Ahead {
    /// The reader found something: a field, or bytes of one.
    pub fn found(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    /// The pieces of a body. They end with an error when the reader found nothing in more than [`AHEAD`] bytes. After each piece the reader is told
    /// to wait, once: it would take all that is there before it looks at any of it.
    pub fn of<S, T, E>(&self, body: S) -> BoxStream<'static, Result<T, Error>>
    where
        S: Stream<Item = Result<T, E>> + Send + 'static,
        T: AsRef<[u8]> + Send + 'static,
        E: std::error::Error + Send + Sync + 'static,
    {
        let (held, mut body, mut look) = (self.0.clone(), body.boxed(), false);
        stream::poll_fn(move |cx| {
            if std::mem::take(&mut look) {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            if held.load(Ordering::Relaxed) > AHEAD {
                let why = "no part of a form in the bytes that came in";
                return Poll::Ready(Some(Err(Error::other(why))));
            }
            let piece = ready!(body.poll_next_unpin(cx));
            if let Some(Ok(bytes)) = &piece {
                held.fetch_add(bytes.as_ref().len(), Ordering::Relaxed);
                look = true;
            }
            Poll::Ready(piece.map(|p| p.map_err(Error::other)))
        })
        .boxed()
    }
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;
