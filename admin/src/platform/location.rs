//! Where the page is: the origin, the path, the query and the fragment of the address bar, and going to another address.

/// The address bar; none outside the browser (a unit test of a page that starts reads an empty address).
#[cfg(target_arch = "wasm32")]
fn location() -> Option<web_sys::Location> {
    web_sys::window().map(|w| w.location())
}

#[cfg(not(target_arch = "wasm32"))]
fn location() -> Option<web_sys::Location> {
    None
}

/// `https://example.com` (empty when it can't be read).
pub fn origin() -> String {
    location().and_then(|l| l.origin().ok()).unwrap_or_default()
}

/// The query of the address, with its `?` (empty when there is none).
pub fn search() -> String {
    location().and_then(|l| l.search().ok()).unwrap_or_default()
}

/// The path of the address bar.
pub fn path() -> String {
    location()
        .and_then(|l| l.pathname().ok())
        .unwrap_or_default()
}

/// The fragment of the address, with its `#` (empty when there is none). A fragment is never sent to a server, so a one-time ticket
/// that a flow leaves there stays in the browser.
pub fn hash() -> String {
    location().and_then(|l| l.hash().ok()).unwrap_or_default()
}

/// Read the fragment and take it out of the address bar and of the history entry, with the query, so a secret in it is not shown, kept or
/// copied (issue #1501). The page is not loaded again; without a fragment nothing changes.
pub fn take_hash() -> String {
    let hash = hash();
    if !hash.is_empty() {
        super::history::replace(&path());
    }
    hash
}

/// Leave this page for another address (a provider's sign-in page): the browser loads it.
pub fn assign(url: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.location().assign(url);
    }
}

/// Open the address in a new tab, as a link with Ctrl or Cmd held does (the new page cannot reach this one).
pub fn open_tab(path: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.open_with_url_and_target_and_features(path, "_blank", "noopener");
    }
}
