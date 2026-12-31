//! The secret of an emailed link (`#token=…`, issue #1501). It stands after the `#`, which a browser never sends to a server. The page reads it
//! once and takes it out of the address bar, and keeps it in memory only. So a page that is loaded again has no secret any more: it says
//! that the link has to be opened again. The link itself still works, because only its use ends it.

use crate::i18n::t;
use crate::platform::location::take_hash;
use crate::platform::watch::{watch_hash, WindowWatch};
use dioxus::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A link that was opened.
#[derive(Clone, PartialEq)]
pub struct Opened {
    /// The secret; empty when the address had none.
    pub secret: String,
    /// Counts the links opened in this tab: the key of the form, so another link starts with a fresh form.
    pub number: u32,
}

/// The secret in the fragment of an address.
fn token_of(hash: &str) -> &str {
    hash.trim_start_matches('#')
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="))
        .unwrap_or("")
}

/// The link the page was opened with, or the newest one opened in the same tab since: the browser does not load the page again when only
/// the fragment is new.
pub fn use_link() -> Opened {
    let mut opened = use_signal(|| Opened {
        secret: token_of(&take_hash()).to_string(),
        number: 0,
    });
    let watch = use_hook(|| Rc::new(RefCell::new(None::<WindowWatch>)));
    use_effect(move || {
        *watch.borrow_mut() = watch_hash(move || {
            let hash = take_hash();
            let secret = token_of(&hash);
            if !secret.is_empty() {
                let number = opened.peek().number + 1;
                opened.set(Opened {
                    secret: secret.to_string(),
                    number,
                });
            }
        });
    });
    opened()
}

/// What to say when there is no secret to send.
pub fn missing(secret: &str) -> Option<String> {
    secret
        .is_empty()
        .then(|| t!("auth-recovery-open-link-again"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secret_is_read_from_the_address() {
        assert_eq!(token_of("#token=abc123"), "abc123");
        assert_eq!(token_of("#a=1&token=abc123&b=2"), "abc123");
        assert_eq!(token_of(""), "");
        assert_eq!(token_of("#other=1"), "");
        // A link that has its secret in the query, where a server can log it, is not read (issue #1501).
        assert_eq!(token_of("?token=abc123"), "");
    }

    // The closest test is `the_secret_is_read_from_the_address`; it is about the address, and this is about what the page says without one.
    #[test]
    fn a_page_without_a_secret_asks_for_the_link_again() {
        assert_eq!(
            missing("").as_deref(),
            Some("Open the link in your email again. For your safety, this page forgets it when it is loaded again.")
        );
        assert_eq!(missing("abc123"), None);
    }
}
