//! Editing formatted text in place: the HTML of an editable area and running an editing command on the selection. The rich text
//! control is built on these (its links are in `links.rs`).

use super::dom::element;
use wasm_bindgen::JsCast;

/// Does an area that shows `text` and has (or has not) a picture count as empty?
pub fn is_blank(text: &str, has_picture: bool) -> bool {
    text.trim().is_empty() && !has_picture
}

/// Put `html` in the editable area `id` (the caller made it safe).
pub fn set_html(id: &str, html: &str) {
    if let Some(el) = element(id) {
        el.set_inner_html(html);
    }
}

/// The HTML of the editable area `id`; empty when it holds no text and no picture. None when it is not on the page.
pub fn html_of(id: &str) -> Option<String> {
    let el = element(id)?;
    let picture = el.query_selector("img").ok().flatten().is_some();
    Some(if is_blank(&el.inner_text(), picture) {
        String::new()
    } else {
        el.inner_html()
    })
}

fn html_document() -> Option<web_sys::HtmlDocument> {
    web_sys::window()?
        .document()?
        .dyn_into::<web_sys::HtmlDocument>()
        .ok()
}

/// Run an editing command (`bold`, `formatBlock`, …) on the selection of the page, with its argument when it has one. False when
/// the browser did not run it.
pub fn exec(command: &str, arg: &str) -> bool {
    let Some(d) = html_document() else {
        return false;
    };
    let done = if arg.is_empty() {
        d.exec_command(command)
    } else {
        d.exec_command_with_show_ui_and_value(command, false, arg)
    };
    done.unwrap_or(false)
}

/// Can the editing command run now? For `undo` and `redo` the browser answers from the history of the edits it made, which no
/// guess of the toolbar can follow (issue #431).
pub fn enabled(command: &str) -> bool {
    html_document().is_some_and(|d| d.query_command_enabled(command).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::is_blank;

    #[test]
    fn an_area_with_only_spaces_is_blank_unless_it_holds_a_picture() {
        assert!(is_blank("", false));
        assert!(is_blank(" \n ", false));
        assert!(!is_blank("a", false));
        assert!(!is_blank("", true));
    }
}
