//! Where the browser comes back to the admin after a provider's sign-in page (issue #127): the server sends it to `/admin/` and says
//! what happened in the address, never a token: `?sign_in_error=` when it did not work, `?linked=` when a provider was linked, and in the
//! fragment (never sent to a server) a one-time ticket, `#pending=` for the code of the second factor and `#fresh=` for the proof that
//! the person signed in again with a provider. The admin reads it once and clears the address.

use crate::app::state::AppState;
use crate::features::auth::methods::view;
use crate::i18n::{isolate, t};
use crate::platform::{history, location};
use dioxus::prelude::*;

/// What the address says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// Nothing about a provider.
    Nothing,
    /// The flow did not finish: `no_admin` (their roles may not use the admin), `refused` (the account says no) or `failed`.
    Error(String),
    /// Signed in with the provider but for the code of the second factor: the ticket to come back with.
    Pending(String),
    /// The person signed in again with a provider: the ticket that lets them link, unlink or add a password.
    Fresh(String),
    /// A provider was linked to the account.
    Linked(String),
}

/// The ticket the person got after signing in again with a provider (in memory only, until used or the page is closed).
pub static FRESH: GlobalSignal<String> = Signal::global(String::new);

fn value(text: &str, name: &str) -> Option<String> {
    let text = text.trim_start_matches(['?', '#']);
    text.split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(n, v)| *n == name && !v.is_empty())
        .map(|(_, v)| v.to_string())
        .filter(|v| {
            v.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
}

/// What the query and the fragment of an address say.
pub fn parse(search: &str, hash: &str) -> Landing {
    if let Some(t) = value(hash, "pending") {
        return Landing::Pending(t);
    }
    if let Some(t) = value(hash, "fresh") {
        return Landing::Fresh(t);
    }
    if let Some(e) = value(search, "sign_in_error") {
        return Landing::Error(e);
    }
    match value(search, "linked") {
        Some(p) => Landing::Linked(p),
        None => Landing::Nothing,
    }
}

/// Read the address and clear it, so a reload does not do it again and a ticket does not stay in the history.
pub fn take() -> Landing {
    let found = parse(&location::search(), &location::hash());
    if found != Landing::Nothing {
        history::replace("/admin/");
    }
    found
}

/// A signed-in person comes back from a provider: say what happened, and keep the ticket of a fresh sign-in for the step that needs it.
/// True when the account page is where they should be (they linked a provider, proved who they are, or it did not work).
pub fn arrive(st: AppState) -> bool {
    let name = |id: String| view(&id).map_or(id, |v| v.gallery().info.label);
    match take() {
        Landing::Nothing | Landing::Pending(_) => false,
        Landing::Error(code) => {
            st.notify(super::provider_return::link_reason(&code), true);
            true
        }
        Landing::Linked(id) => {
            st.notify(
                t!("auth-providers-linked-toast", provider = isolate(&name(id))),
                false,
            );
            true
        }
        Landing::Fresh(ticket) => {
            *FRESH.write() = ticket;
            st.notify(t!("auth-providers-fresh-toast"), false);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_says_how_the_flow_ended() {
        assert_eq!(parse("", ""), Landing::Nothing);
        assert_eq!(
            parse("?sign_in_error=refused", ""),
            Landing::Error("refused".into())
        );
        assert_eq!(
            parse("?linked=google", ""),
            Landing::Linked("google".into())
        );
        assert_eq!(
            parse("", "#pending=abc-DEF_1.2"),
            Landing::Pending("abc-DEF_1.2".into())
        );
        assert_eq!(parse("", "#fresh=tkt"), Landing::Fresh("tkt".into()));
    }

    #[test]
    fn a_value_with_anything_but_plain_characters_is_not_read() {
        assert_eq!(parse("?linked=a<b", ""), Landing::Nothing);
        assert_eq!(parse("?sign_in_error=", ""), Landing::Nothing);
        assert_eq!(parse("", "#pending=x&y=1"), Landing::Pending("x".into()));
    }
}
