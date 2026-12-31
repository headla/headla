//! Reading the page only once it has stopped moving (issue #624): a look check that reads the layout
//! while a font loads, a late resize or a transition runs reports a fault the page does not have.
//! A read counts when two reads in a row, one frame apart, give the same answer.

use super::Admin;
use std::future::Future;
use std::time::Duration;

/// How long a look check waits for two equal reads before it takes the last one.
pub const STEADY_LIMIT: Duration = Duration::from_secs(10);

/// Added to a read that never settled, so the report says the layout was still moving.
pub const NEVER_SETTLED: &str = " (the layout never settled)";

/// Call `read` until two calls in a row give the same string and return it. The whole wait ends at `limit` (#737), also
/// when a read hangs: then the last answer comes back with [`NEVER_SETTLED`] added, also when it is empty, so the result
/// is never "no fault" for a layout that kept moving; when no read answered at all, the result is an error.
pub async fn steady<F, Fut>(mut read: F, limit: Duration) -> Result<String, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let mut last = None;
    match tokio::time::timeout(limit, settle(&mut read, &mut last)).await {
        Ok(result) => result,
        Err(_) => match last {
            Some(last) => Ok(format!("{last}{NEVER_SETTLED}")),
            None => Err(format!("a layout read did not answer within {limit:?}")),
        },
    }
}

/// Read until two answers in a row agree, keeping the latest answer in `last` for [`steady`] to use when time runs out.
async fn settle<F, Fut>(read: &mut F, last: &mut Option<String>) -> Result<String, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    loop {
        let now = read().await?;
        if last.as_deref() == Some(now.as_str()) {
            return Ok(now);
        }
        *last = Some(now);
        tokio::task::yield_now().await;
    }
}

/// [`steady`] over reads that each wait for `frame` and then run `eval` (#855): the whole of [`Admin::read_steady`] apart from
/// the browser, so its tests run the same frame-then-read loop, with the same `limit`, that the look checks use.
pub async fn steady_framed<Fr, FrFut, Ev, EvFut>(
    frame: Fr,
    eval: Ev,
    limit: Duration,
) -> Result<String, String>
where
    Fr: Fn() -> FrFut,
    FrFut: Future<Output = Result<(), String>>,
    Ev: Fn() -> EvFut,
    EvFut: Future<Output = Result<String, String>>,
{
    let (frame, eval) = (&frame, &eval);
    steady(
        move || async move {
            frame().await?;
            eval().await
        },
        limit,
    )
    .await
}

impl Admin {
    /// Take away the messages in the corner, so a picture shows the page under them.
    pub async fn dismiss_toasts(&self) -> Result<(), String> {
        self.eval::<bool>(
            "(document.querySelectorAll('.notification-close').forEach(e => e.click()), true)",
        )
        .await?;
        self.wait_until(
            "the messages to go",
            "!document.querySelector('.notification')",
        )
        .await
    }

    /// Close the right panel of the page when it is open (a step before may have left it open, and the card is then narrower than a person
    /// finds it), and wait until the page is still. Returns whether it was open.
    pub async fn close_aside(&self) -> Result<bool, String> {
        // The button is drawn after the page has loaded: a look before that would take an open panel for a shut one.
        self.wait("[data-testid=toggle-aside]").await?;
        let open = self.count("[data-testid=toggle-aside].active").await > 0;
        if open {
            self.click("[data-testid=toggle-aside]").await?;
            self.wait_until(
                "the panel to close",
                "!document.querySelector('[data-testid=toggle-aside].active')",
            )
            .await?;
            self.settled().await?;
        }
        Ok(open)
    }

    /// Evaluate `js` (it answers a string) until two reads in a row, one animation frame apart, agree; see [`steady`].
    pub async fn read_steady(&self, js: &str, limit: Duration) -> Result<String, String> {
        steady_framed(|| self.frames(1), || self.eval::<String>(js), limit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Closest existing test: `wait::tests::the_wait_ends_when_the_condition_holds_and_returns_what_was_found`; it tests `until`,
    // which looks for one `Some`, not for two equal reads, so it cannot be extended.
    #[tokio::test]
    async fn read_steady_waits_for_two_equal_reads() {
        let n = AtomicUsize::new(0);
        let script = ["moving", "a", "a", "b"];
        let got = steady(
            || async { Ok(script[n.fetch_add(1, Ordering::SeqCst)].to_string()) },
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(got, Ok("a".to_string()));
        assert_eq!(
            n.load(Ordering::SeqCst),
            3,
            "it stops at the second equal read"
        );
        // #855: the frame-then-read loop of `read_steady` waits for a frame before every read, and stops at the same read.
        let (frames, reads) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let got = steady_framed(
            || async {
                frames.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            || async {
                let i = reads.fetch_add(1, Ordering::SeqCst);
                assert_eq!(
                    frames.load(Ordering::SeqCst),
                    i + 1,
                    "a frame comes before read {i}"
                );
                Ok(script[i].to_string())
            },
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(got, Ok("a".to_string()));
        assert_eq!(
            (frames.load(Ordering::SeqCst), reads.load(Ordering::SeqCst)),
            (3, 3)
        );
    }

    #[tokio::test]
    async fn read_steady_gives_up_after_its_timeout() {
        let n = AtomicUsize::new(0);
        let got = steady(
            || async { Ok(format!("w{}", n.fetch_add(1, Ordering::SeqCst))) },
            Duration::from_millis(30),
        )
        .await
        .unwrap_or_default();
        assert!(
            got.starts_with('w') && got.ends_with(NEVER_SETTLED),
            "{got}"
        );
        // A read that hangs (#737) ends at the limit too: with the last answer when there was one, else with an error.
        let limit = Duration::from_millis(50);
        let started = std::time::Instant::now();
        let n = AtomicUsize::new(0);
        let hung_later = steady(|| once_then_hang(&n), limit).await;
        assert_eq!(hung_later, Ok(format!("a{NEVER_SETTLED}")));
        let hung_first = steady(std::future::pending::<Result<String, String>>, limit).await;
        assert_eq!(
            hung_first,
            Err("a layout read did not answer within 50ms".to_string())
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    /// A read that answers "a" once and then never again.
    async fn once_then_hang(n: &AtomicUsize) -> Result<String, String> {
        if n.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok("a".to_string())
        } else {
            std::future::pending().await
        }
    }

    // Closest existing test: `read_steady_gives_up_after_its_timeout`; it has the hung reads of `steady`, but with these cases it
    // would pass the 50-line limit for a function. #855: the frame-then-read loop of `read_steady` ends at the limit it is given,
    // when its read hangs after the first answer and when its frame wait hangs.
    #[tokio::test]
    async fn the_framed_read_ends_at_its_limit_when_a_read_or_a_frame_hangs() {
        let limit = Duration::from_millis(50);
        let started = std::time::Instant::now();
        let n = AtomicUsize::new(0);
        let framed = steady_framed(|| async { Ok(()) }, || once_then_hang(&n), limit).await;
        assert_eq!(framed, Ok(format!("a{NEVER_SETTLED}")));
        let frame_hung = steady_framed(
            std::future::pending::<Result<(), String>>,
            || async { Ok("a".to_string()) },
            limit,
        )
        .await;
        assert_eq!(
            frame_hung,
            Err("a layout read did not answer within 50ms".to_string())
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    // Closest existing test: `read_steady_waits_for_two_equal_reads`; it runs `steady_framed` but cannot hold an `Admin` (that needs
    // a browser), so this one reads the source: `read_steady` must only hand its frame wait, its read and its `limit` to it (#855).
    #[test]
    fn read_steady_only_forwards_to_steady_framed() {
        let src = include_str!("steady.rs");
        let body = src
            .split("pub async fn read_steady(&self, js: &str, limit: Duration) -> Result<String, String> {")
            .nth(1)
            .and_then(|rest| rest.split("\n    }").next())
            .unwrap_or("");
        let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        assert_eq!(
            body,
            "steady_framed(||self.frames(1),||self.eval::<String>(js),limit).await"
        );
    }

    #[tokio::test]
    async fn an_empty_read_that_never_settles_is_marked_and_an_error_passes_through() {
        let n = AtomicUsize::new(0);
        let got = steady(
            || async {
                Ok(if n.fetch_add(1, Ordering::SeqCst).is_multiple_of(2) {
                    String::new()
                } else {
                    "x".into()
                })
            },
            Duration::from_millis(30),
        )
        .await;
        let got = got.unwrap_or_default();
        assert!(got.ends_with(NEVER_SETTLED), "{got}");
        assert_eq!(
            steady(|| async { Err::<String, _>("gone".into()) }, STEADY_LIMIT).await,
            Err("gone".into())
        );
    }
}
