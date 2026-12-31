//! Measuring words before they are drawn: how wide the browser writes a text in the font of the page, whatever its script.

/// The width in pixels of the widest of `texts` in the page's font at `weight` and `size` pixels, with its digits drawn as `figures` says (a value
/// of `font-variant-numeric`). None outside the browser (unit tests).
/// The page itself draws the words, unseen: a canvas rounds the width of each letter on some screens and so comes out narrower. A width is
/// kept until a font arrives, because a table measures its columns each time it is drawn.
#[cfg(target_arch = "wasm32")]
pub fn widest(texts: &[String], weight: u32, size: f64, figures: &str) -> Option<f64> {
    // `font` sets the figures back to normal, so they come after it.
    let face = format!(
        "font: {weight} {size}px {}; font-variant-numeric: {figures};",
        body_font()?
    );
    let kept =
        |text: &String| WIDTHS.with_borrow(|w| w.get(&(face.clone(), text.clone())).copied());
    let new: Vec<String> = texts
        .iter()
        .filter(|t| kept(t).is_none())
        .cloned()
        .collect();
    if !new.is_empty() {
        let widths = drawn(&new, &face)?;
        WIDTHS.with_borrow_mut(|w| {
            w.extend(new.into_iter().map(|t| (face.clone(), t)).zip(widths));
        });
    }
    Some(texts.iter().filter_map(kept).fold(0.0, f64::max))
}

/// Outside the browser there is no font: the caller works with its estimate.
#[cfg(not(target_arch = "wasm32"))]
pub fn widest(_: &[String], _: u32, _: f64, _: &str) -> Option<f64> {
    None
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// The widths measured so far, by font and text.
    static WIDTHS: std::cell::RefCell<std::collections::HashMap<(String, String), f64>> = std::cell::RefCell::default();
}

/// The width of each of `texts` in the font `face`: all are put on the page at once, out of sight, so it is laid out once.
#[cfg(target_arch = "wasm32")]
fn drawn(texts: &[String], face: &str) -> Option<Vec<f64>> {
    let page = web_sys::window()?.document()?;
    let sheet = page.create_element("div").ok()?;
    let _ = sheet.set_attribute("aria-hidden", "true");
    let words: Vec<web_sys::Element> = texts
        .iter()
        .filter_map(|text| {
            let word = page.create_element("span").ok()?;
            word.set_text_content(Some(text));
            let look = format!("position: absolute; white-space: nowrap; {face}");
            let _ = word.set_attribute("style", &look);
            sheet.append_child(&word).ok()?;
            Some(word)
        })
        .collect();
    let _ = sheet.set_attribute(
        "style",
        "position: fixed; top: 0; left: 0; visibility: hidden; pointer-events: none;",
    );
    page.body()?.append_child(&sheet).ok()?;
    let width = |word: &web_sys::Element| word.get_bounding_client_rect().width();
    let widths = words.iter().map(width).collect();
    sheet.remove();
    Some(widths)
}

/// Call `on_loaded` each time fonts of the page have arrived, for as long as the page is open: a width measured before that is the width of
/// the font that stood in (`font-display: swap`).
#[cfg(target_arch = "wasm32")]
pub fn on_fonts_loaded(mut on_loaded: impl FnMut() + 'static) {
    use wasm_bindgen::{closure::Closure, JsCast};
    let Some(page) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let arrived = Closure::<dyn FnMut()>::new(move || {
        WIDTHS.with_borrow_mut(|w| w.clear());
        on_loaded();
    });
    let _ = page
        .fonts()
        .add_event_listener_with_callback("loadingdone", arrived.as_ref().unchecked_ref());
    arrived.forget();
}

/// Outside the browser no font ever arrives.
#[cfg(not(target_arch = "wasm32"))]
pub fn on_fonts_loaded(_: impl FnMut() + 'static) {}

/// Have the fonts the page asked for arrived? A width that is kept for good waits for them; `on_fonts_loaded` says when they come.
pub fn fonts_ready() -> bool {
    let page = web_sys::window().and_then(|w| w.document());
    page.is_none_or(|p| p.fonts().status() == web_sys::FontFaceSetLoadStatus::Loaded)
}

/// The font families of the page: they change with its language (`base.css`).
#[cfg(target_arch = "wasm32")]
fn body_font() -> Option<String> {
    let window = web_sys::window()?;
    let body = window.document()?.body()?;
    let style = window.get_computed_style(&body).ok()??;
    style.get_property_value("font-family").ok()
}
