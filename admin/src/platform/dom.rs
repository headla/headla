//! Elements of the page by id: finding one, scrolling it into view, sizing a text area, the title of the
//! document.

/// The element with this id.
pub fn element(id: &str) -> Option<web_sys::HtmlElement> {
    use wasm_bindgen::JsCast;
    web_sys::window()?
        .document()?
        .get_element_by_id(id)?
        .dyn_into::<web_sys::HtmlElement>()
        .ok()
}

/// Send the moves of pointer `pointer` to the element `id` until it is let go, also outside it (a drag that leaves a
/// colour area, or a finger that moves off a strip, keeps dragging).
pub fn capture_pointer(id: &str, pointer: i32) {
    if let Some(el) = element(id) {
        let _ = el.set_pointer_capture(pointer);
    }
}

/// Select all the text of the text field `id`, so that typing replaces it.
pub fn select_text(id: &str) {
    use wasm_bindgen::JsCast;
    if let Some(input) = element(id).and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        input.select();
    }
}

/// Put `text` in the text field `id` as it is (the browser's own text of the box is what the person typed: when the page cleans it, the
/// box has to be told, since a value that did not change in the page is not written again), with the caret after it.
pub fn set_input_value(id: &str, text: &str) {
    use wasm_bindgen::JsCast;
    if let Some(input) = element(id).and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        input.set_value(text);
        let end = u32::try_from(text.chars().count()).unwrap_or(0);
        let _ = input.set_selection_range(end, end);
    }
}

/// Scroll the element `id` just into view inside its scrolling parent.
pub fn scroll_to(id: &str) {
    if let Some(el) = element(id) {
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_block(web_sys::ScrollLogicalPosition::Nearest);
        el.scroll_into_view_with_scroll_into_view_options(&opts);
    }
}

/// In a row of buttons that scrolls sideways (the hub or the sections of Settings on a phone; `row` is the selector of the row), bring `id` to the
/// middle of the row; nothing else moves, and the keyboard focus and the place the Tab key starts from are left alone (so this is not
/// `scrollIntoView`). A row that does not scroll is left as it is.
pub fn scroll_row_to(row: &str, id: &str) {
    let Some(el) = element(id) else { return };
    let Some(row) = el.closest(row).ok().flatten() else {
        return;
    };
    if row.scroll_width() <= row.client_width() {
        return;
    }
    let from_left = el.get_bounding_client_rect().left() - row.get_bounding_client_rect().left()
        + f64::from(row.scroll_left());
    let middle =
        from_left - (f64::from(row.client_width()) - el.get_bounding_client_rect().width()) / 2.0;
    row.set_scroll_left(middle.max(0.0) as i32);
}

/// Make the text area `id` as tall as its text (it grows and shrinks with it).
pub fn autosize(id: &str) {
    if let Some(el) = element(id) {
        let style = el.style();
        let _ = style.set_property("height", "auto");
        let _ = style.set_property("height", &format!("{}px", el.scroll_height() + 2));
    }
}

/// Scroll the shell's main area back to the top (a new page starts at its top).
pub fn scroll_main_to_top() {
    // Outside the browser (unit tests) there is no page to scroll.
    if cfg!(not(target_arch = "wasm32")) {
        return;
    }
    let main = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector("main").ok().flatten());
    if let Some(m) = main {
        m.set_scroll_top(0);
    }
}

/// Write the title to the document.
pub fn set_title(title: &str) {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        document.set_title(title);
    }
}
