//! Requests that outlive the page (issue #344). The renewal of the session replaces the refresh cookie on the server at once; when the
//! person leaves or reloads the page while that request is on its way, the browser drops the answer, and with it the new cookie, so the
//! next page sends the replaced one and is signed out. A `keepalive` request is finished by the browser even after the page is gone, so
//! the answer, and its cookie, still arrive.

use gloo_net::http::Request;

/// The same request, finished by the browser even when the page goes away before the answer comes.
pub fn outliving_the_page(request: Request) -> Request {
    let original: web_sys::Request = request.into();
    let init = web_sys::RequestInit::new();
    // `web_sys` has no setter for the `keepalive` member of `RequestInit`, so it is set by name.
    let _ = js_sys::Reflect::set(&init, &"keepalive".into(), &true.into());
    match web_sys::Request::new_with_request_and_init(&original, &init) {
        Ok(kept) => kept.into(),
        Err(_) => original.into(),
    }
}
