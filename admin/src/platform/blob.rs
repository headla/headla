//! Bytes the browser holds (issue #3): a temporary address for a picture that was fetched with the bearer token (an `<img src>` cannot send
//! one), and the saving of fetched bytes as a file. An address is given back with [`revoke`] when the picture goes away.

use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, Url};

/// A temporary `blob:` address that shows `bytes` as `mime`; None when the browser refuses.
pub fn object_url(bytes: &[u8], mime: &str) -> Option<String> {
    let parts = Array::of1(&Uint8Array::from(bytes));
    let options = BlobPropertyBag::new();
    options.set_type(mime);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    Url::create_object_url_with_blob(&blob).ok()
}

/// Give an address back: the browser may free the bytes behind it.
pub fn revoke(url: &str) {
    let _ = Url::revoke_object_url(url);
}

/// Offer `bytes` as a download named `filename`.
pub fn save(filename: &str, bytes: &[u8], mime: &str) {
    let Some(url) = object_url(bytes, mime) else {
        return;
    };
    let link = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("a").ok());
    if let Some(a) = link
        .as_ref()
        .and_then(|l| l.dyn_ref::<web_sys::HtmlElement>())
    {
        let _ = a.set_attribute("href", &url);
        let _ = a.set_attribute("download", filename);
        a.click();
    }
    revoke(&url);
}

/// The request with `bytes` as its body.
pub fn with_bytes(
    builder: gloo_net::http::RequestBuilder,
    bytes: &[u8],
) -> Result<gloo_net::http::Request, String> {
    builder
        .body(Uint8Array::from(bytes))
        .map_err(|e| e.to_string())
}
