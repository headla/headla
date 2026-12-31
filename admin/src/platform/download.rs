//! Offering a file to download.

/// Offer `text` as a file download (a data URL on a temporary link).
pub fn download(filename: &str, text: &str) {
    offer(filename, "text/csv", text);
}

fn offer(filename: &str, mime: &str, text: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(el) = doc.create_element("a") else {
        return;
    };
    let href = format!(
        "data:{mime};charset=utf-8,{}",
        super::url::encode_component(text)
    );
    let _ = el.set_attribute("href", &href);
    let _ = el.set_attribute("download", filename);
    if let Some(a) = wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&el) {
        a.click();
    }
}

/// Offer `text` as a plain text file download.
pub fn download_text(filename: &str, text: &str) {
    offer(filename, "text/plain", text);
}

/// Offer `text` as a JSON file download.
pub fn download_json(filename: &str, text: &str) {
    offer(filename, "application/json", text);
}
