//! Is a table's card narrower than its columns need (issue #465)? The card keeps the attribute `data-narrow` while its scroll box is
//! narrower than the `--dt-min` of its grid, which is the real width of the columns shown (their widths, the note column, a widened
//! column, no buttons column). The style sheet gives such a card the two-line layout of a phone. The card is measured again when it is
//! resized (the right panel opens) and when the grid's style changes (other columns or widths).

use super::dom::element;
use wasm_bindgen::prelude::*;

/// A watch on a card; it stops when dropped.
pub struct NarrowWatch {
    resize: web_sys::ResizeObserver,
    style: web_sys::MutationObserver,
    _on_change: Closure<dyn FnMut()>,
}

impl Drop for NarrowWatch {
    fn drop(&mut self) {
        self.resize.disconnect();
        self.style.disconnect();
    }
}

/// The `--dt-min` of the grid's inline style, in pixels (0 when it has none).
fn needed(grid: &web_sys::HtmlElement) -> f64 {
    let min = grid
        .style()
        .get_property_value("--dt-min")
        .unwrap_or_default();
    min.trim().trim_end_matches("px").parse().unwrap_or(0.0)
}

/// Set or remove `data-narrow` on the card from the width of its scroll box against what its columns need.
fn apply(card: &web_sys::Element) {
    use wasm_bindgen::JsCast;
    let find = |sel: &str| card.query_selector(sel).ok().flatten();
    let (Some(scroll), Some(grid)) = (find(".dt-scroll"), find(".dt-grid")) else {
        return;
    };
    let Ok(grid) = grid.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };
    let narrow = f64::from(scroll.client_width()) < needed(&grid);
    let _ = if narrow {
        card.set_attribute("data-narrow", "")
    } else {
        card.remove_attribute("data-narrow")
    };
}

/// Keep `data-narrow` of the card around the header cell `head_id` right. None when there is no such card.
pub fn watch_narrow(head_id: &str) -> Option<NarrowWatch> {
    let card = element(head_id)?.closest(".dt").ok()??;
    let scroll = card.query_selector(".dt-scroll").ok()??;
    let grid = card.query_selector(".dt-grid").ok()??;
    let target = card.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || apply(&target));
    let resize = web_sys::ResizeObserver::new(on_change.as_ref().unchecked_ref()).ok()?;
    resize.observe(&scroll);
    let style = web_sys::MutationObserver::new(on_change.as_ref().unchecked_ref()).ok()?;
    let init = web_sys::MutationObserverInit::new();
    init.set_subtree(true);
    init.set_attribute_filter(&js_sys::Array::of1(&JsValue::from_str("style")));
    style.observe_with_options(&grid, &init).ok()?;
    apply(&card);
    Some(NarrowWatch {
        resize,
        style,
        _on_change: on_change,
    })
}
