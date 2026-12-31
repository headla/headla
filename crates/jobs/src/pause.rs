//! The pause between two looks at the queue. The queue library's own interval strategy can lose its wake-up: when the pause ends
//! while a look is still under way (a look slower than the pause, on a busy database), it starts the next pause without asking to be
//! woken at its end, and the worker then does nothing until its heartbeat, up to 30 seconds later (issue #1329). This one always
//! leaves with a wake-up set.

use apalis_core::backend::ext::poll_strategy::{PollSnapshot, PollStrategy};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::time::{sleep, Sleep};

/// The shortest pause: a pause of nothing would never end the loop in [`Pause::poll_drive`].
const SHORTEST: Duration = Duration::from_millis(1);

/// Wakes the worker every `every`.
pub(crate) struct Pause {
    every: Duration,
    /// The pause under way; none before the first look.
    now: Option<Pin<Box<Sleep>>>,
}

impl Pause {
    pub(crate) fn new(every: Duration) -> Pause {
        Pause {
            every: every.max(SHORTEST),
            now: None,
        }
    }
}

impl PollStrategy for Pause {
    /// Ready when a pause has ended since the last call. The pause under way when it returns has been asked to wake the worker.
    fn poll_drive(&mut self, cx: &mut Context<'_>, _: &PollSnapshot) -> Poll<Option<()>> {
        let mut ended = Poll::Pending;
        loop {
            let every = self.every;
            let now = self.now.get_or_insert_with(|| Box::pin(sleep(every)));
            if now.as_mut().poll(cx).is_pending() {
                return ended;
            }
            ended = Poll::Ready(Some(()));
            self.now = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::task::ArcWake;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// Counts how often the worker is woken.
    #[derive(Default)]
    struct Woken(AtomicU32);

    impl ArcWake for Woken {
        fn wake_by_ref(woken: &Arc<Self>) {
            woken.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Call the strategy once: has a pause ended?
    fn look(pause: &mut Pause, woken: &Arc<Woken>) -> bool {
        let waker = futures::task::waker(woken.clone());
        let mut cx = Context::from_waker(&waker);
        pause
            .poll_drive(&mut cx, &PollSnapshot::default())
            .is_ready()
    }

    /// Wait until the worker was woken `n` times; the limit only stops a hang.
    async fn woken_times(woken: &Arc<Woken>, n: u32) -> bool {
        let there = async {
            while woken.0.load(Ordering::SeqCst) < n {
                sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), there)
            .await
            .is_ok()
    }

    // The closest test, `tests/slow_fetch.rs`, sees a whole worker; it cannot tell a look that ends a pause from one inside it.
    #[tokio::test]
    async fn a_look_after_the_end_of_a_pause_still_sets_the_next_wake_up() {
        let (mut pause, woken) = (
            Pause::new(Duration::from_millis(40)),
            Arc::new(Woken::default()),
        );
        assert!(!look(&mut pause, &woken), "the first pause has only begun");
        assert!(woken_times(&woken, 1).await, "the end of a pause wakes");
        assert!(look(&mut pause, &woken), "the pause has ended");
        // Nobody calls the strategy again: the wake-up it left behind has to come.
        assert!(woken_times(&woken, 2).await, "the next pause wakes too");
    }

    #[tokio::test]
    async fn a_pause_of_nothing_is_a_short_one() {
        let (mut pause, woken) = (Pause::new(Duration::ZERO), Arc::new(Woken::default()));
        let looked = tokio::time::timeout(Duration::from_secs(20), async {
            look(&mut pause, &woken);
        });
        assert!(looked.await.is_ok());
        assert_eq!(pause.every, SHORTEST);
        assert!(woken_times(&woken, 1).await);
    }
}
