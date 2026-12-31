//! The one place a request to the API leaves the admin: in the browser it is sent with `fetch` (`client::browser`) and the answer read
//! back as (status, JSON). In a unit test the request goes to [`fake`] instead, which gives the answers
//! the test lined up, so the calls built on top (the client, the typed calls, a feature's `api.rs`) are tested without a browser.

use serde_json::Value;

/// The body of an answer as the browser read it, as a value: an empty body (204) is Null, a body that is not JSON is its text.
pub(super) fn body_of(text: String) -> Value {
    if text.trim().is_empty() {
        return Value::Null;
    }
    serde_json::from_str(&text).unwrap_or(Value::String(text))
}

/// Send one request: (status, body). An empty body (204) is Null, a body that is not JSON is its text.
#[cfg(not(test))]
pub(super) async fn send(
    method: &str,
    path: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<(u16, Value), String> {
    super::client::browser(method, path, body, token).await
}

/// Send one request in a unit test: the next answer [`fake::answer`] lined up.
#[cfg(test)]
pub(super) async fn send(
    method: &str,
    path: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<(u16, Value), String> {
    let (answer, held) = fake::next(method, path, body, token);
    if held {
        fake::released().await;
    }
    answer
}

/// The server of a unit test: it answers each request with the next answer lined up, and keeps what was asked.
#[cfg(test)]
pub mod fake {
    use crate::app::state::AppState;
    use futures_util::FutureExt;
    use serde_json::Value;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};

    /// One request as the fake server saw it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Asked {
        pub method: String,
        pub path: String,
        pub body: Option<Value>,
        pub token: Option<String>,
    }

    /// How a lined-up answer arrives: at once, after the page did something meanwhile, or only once [`release`] is called.
    enum Arrives {
        Now,
        After(Box<dyn FnOnce()>),
        Held,
    }

    thread_local! {
        static ANSWERS: RefCell<VecDeque<(u16, Value, Arrives)>> = const { RefCell::new(VecDeque::new()) };
        static ASKED: RefCell<Vec<Asked>> = const { RefCell::new(Vec::new()) };
        /// How many times the held answers were let arrive, and the requests waiting for the next time.
        static RELEASED: RefCell<(u32, Vec<Waker>)> = const { RefCell::new((0, Vec::new())) };
    }

    /// Line up the answer to the next request: its status and its body (Null for an empty 204).
    pub fn answer(status: u16, body: Value) {
        ANSWERS.with(|a| a.borrow_mut().push_back((status, body, Arrives::Now)));
    }

    /// Line up an answer like [`answer`], and run `meanwhile` while that request is on its way, before its answer is read: what
    /// the page did in that time (issue #550: a sign-in that ended before a renewal of the old session was answered).
    pub fn answer_after(status: u16, body: Value, meanwhile: impl FnOnce() + 'static) {
        let arrives = Arrives::After(Box::new(meanwhile));
        ANSWERS.with(|a| a.borrow_mut().push_back((status, body, arrives)));
    }

    /// Line up an answer like [`answer`] that stays on its way until [`release`]: the test does what the page does meanwhile
    /// (issue #550: the order in which answers of requests sent together arrive).
    pub fn answer_held(status: u16, body: Value) {
        ANSWERS.with(|a| a.borrow_mut().push_back((status, body, Arrives::Held)));
    }

    /// Let the answers held so far arrive.
    pub fn release() {
        let waiting = RELEASED.with(|r| {
            let mut r = r.borrow_mut();
            r.0 += 1;
            std::mem::take(&mut r.1)
        });
        waiting.into_iter().for_each(Waker::wake);
    }

    /// Ends once [`release`] is called next.
    pub(super) fn released() -> Released {
        Released(RELEASED.with(|r| r.borrow().0))
    }

    /// Ends once [`release`] was called after it was made (the count it was made at).
    pub(super) struct Released(u32);

    impl Future for Released {
        type Output = ();
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            let made_at = self.0;
            RELEASED.with(|r| {
                let mut r = r.borrow_mut();
                if r.0 > made_at {
                    return Poll::Ready(());
                }
                r.1.push(cx.waker().clone());
                Poll::Pending
            })
        }
    }

    /// The requests sent since the last call, in order (the list is emptied).
    pub fn asked() -> Vec<Asked> {
        ASKED.with(|a| a.take())
    }

    /// Run `call` with a fresh state (nobody signed in) inside a Dioxus scope, with no requests asked yet. None when the call waits for
    /// something the fake never gives (a timer).
    pub fn run<F: Future>(call: impl FnOnce(AppState) -> F) -> Option<F::Output> {
        asked();
        RELEASED.with(|r| r.borrow_mut().1.clear());
        AppState::in_test_scope(|st| call(st).now_or_never())
    }

    /// The answer to a request and whether it is held until [`release`]; the request is kept for [`asked`].
    pub(super) fn next(
        method: &str,
        path: &str,
        body: Option<&Value>,
        token: Option<&str>,
    ) -> (Result<(u16, Value), String>, bool) {
        ASKED.with(|a| {
            a.borrow_mut().push(Asked {
                method: method.into(),
                path: path.into(),
                body: body.cloned(),
                token: token.map(String::from),
            })
        });
        let Some((status, body, arrives)) = ANSWERS.with(|a| a.borrow_mut().pop_front()) else {
            return (
                Err(format!("no answer lined up for {method} {path}")),
                false,
            );
        };
        let held = matches!(arrives, Arrives::Held);
        if let Arrives::After(meanwhile) = arrives {
            meanwhile();
        }
        (Ok((status, body)), held)
    }
}

#[cfg(test)]
mod tests {
    use super::body_of;
    use serde_json::{json, Value};

    // The closest test is `ask_maybe_reads_data_nothing_or_the_refusal` (`api/typed.rs`); it cannot be extended, because it is
    // answered by the fake server, which hands over the body already read, and this reads the text the browser gets (issue #801).
    #[test]
    fn an_empty_body_is_null_and_a_body_that_is_not_json_is_its_text() {
        assert_eq!(body_of(String::new()), Value::Null, "a 204 has no body");
        assert_eq!(body_of(" \n".into()), Value::Null);
        assert_eq!(body_of(r#"{"data": [1]}"#.into()), json!({"data": [1]}));
        assert_eq!(body_of("null".into()), Value::Null);
        assert_eq!(
            body_of("Bad Gateway".into()),
            Value::String("Bad Gateway".into())
        );
        assert_eq!(body_of(" 42 ".into()), json!(42));
    }
}
