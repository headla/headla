//! Measuring: the box of an element on the screen, the size of the window.

use super::dom::element;

/// A box in window coordinates (what `getBoundingClientRect` gives).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The box of the element `id` on the screen.
pub fn rect_of(id: &str) -> Option<Rect> {
    let r = element(id)?.get_bounding_client_rect();
    Some(Rect {
        x: r.x(),
        y: r.y(),
        w: r.width(),
        h: r.height(),
    })
}

/// The width of the element `id` in pixels.
pub fn width_of(id: &str) -> Option<f64> {
    rect_of(id).map(|r| r.w)
}

/// The size of the window (width, height).
pub fn viewport() -> (f64, f64) {
    let size = |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        v.ok().and_then(|x| x.as_f64()).unwrap_or(0.0)
    };
    web_sys::window().map_or((0.0, 0.0), |w| {
        (size(w.inner_width()), size(w.inner_height()))
    })
}

/// The horizontal position of a pointer event inside the element `id`, from 0 (`inset` pixels in from its left edge) to 1
/// (`inset` pixels in from its right edge), clamped: a slider's knob runs between those two points.
pub fn fraction_across(id: &str, client_x: f64, inset: f64) -> Option<f64> {
    let r = rect_of(id)?;
    let span = r.w - 2.0 * inset;
    (span > 0.0).then(|| ((client_x - r.x - inset) / span).clamp(0.0, 1.0))
}

/// The place of a pointer event inside the element `id`: across from 0 (its left edge) to 1 (its right edge) and
/// down from 0 (its top) to 1 (its bottom), each clamped.
pub fn fraction_within(id: &str, client_x: f64, client_y: f64) -> Option<(f64, f64)> {
    let r = rect_of(id)?;
    (r.w > 0.0 && r.h > 0.0).then(|| {
        (
            ((client_x - r.x) / r.w).clamp(0.0, 1.0),
            ((client_y - r.y) / r.h).clamp(0.0, 1.0),
        )
    })
}

/// Is the text of the element `id` cut off: it, or something inside it, is wider than its box?
pub fn is_cut_off(id: &str) -> bool {
    element(id).is_some_and(|el| cut_off(&el))
}

fn cut_off(el: &web_sys::Element) -> bool {
    if el.scroll_width() > el.client_width() + 1 {
        return true;
    }
    let kids = el.children();
    (0..kids.length()).any(|i| kids.item(i).is_some_and(|k| cut_off(&k)))
}

/// The text the element `id` shows (what a person reads, not its source), none when it is not on the page.
pub fn shown_text(id: &str) -> Option<String> {
    element(id).map(|el| el.inner_text())
}

/// The attribute that puts a grid in its measuring state: every cell at its natural width (`data-table.css`).
const MEASURING: &str = "data-measuring";

/// The width each column whose header cell is in `head_ids` needs (none for a header not on the page): the widest of its header cell
/// and of its cell in every row of the same grid, each at its natural width (text not cut off, nothing wrapped) with the cell's padding.
/// Every cell is read in one pass: the grid is put in its measuring state once, read, and put back, so the page is laid out once, not
/// once per cell.
pub fn needed_widths(head_ids: &[String]) -> Vec<Option<f64>> {
    let heads: Vec<Option<web_sys::HtmlElement>> = head_ids.iter().map(|id| element(id)).collect();
    let Some(grid) = heads
        .iter()
        .flatten()
        .find_map(|h| h.closest(".dt-grid").ok().flatten())
    else {
        return vec![None; head_ids.len()];
    };
    let _ = grid.set_attribute(MEASURING, "");
    let rows = body_cells(&grid);
    let out = heads
        .iter()
        .map(|h| h.as_ref().and_then(|h| widest(h, &rows)))
        .collect();
    let _ = grid.remove_attribute(MEASURING);
    out
}

/// The cells of every body row of `grid`, row by row.
fn body_cells(grid: &web_sys::Element) -> Vec<Vec<web_sys::Element>> {
    grid.query_selector_all(".dt-body-row")
        .map(|rows| elements(&rows).iter().map(cells_of).collect())
        .unwrap_or_default()
}

/// The cells of a row, in their order.
fn cells_of(row: &web_sys::Element) -> Vec<web_sys::Element> {
    row.query_selector_all(":scope > .dt-cell")
        .map(|l| elements(&l))
        .unwrap_or_default()
}

/// The elements of a node list.
fn elements(list: &web_sys::NodeList) -> Vec<web_sys::Element> {
    use wasm_bindgen::JsCast;
    (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into::<web_sys::Element>().ok())
        .collect()
}

/// The widest of the header cell `head` and the cells under it in `rows`.
fn widest(head: &web_sys::Element, rows: &[Vec<web_sys::Element>]) -> Option<f64> {
    let index = usize::try_from(cell_index(head)?).ok()?;
    let width = |e: &web_sys::Element| e.get_bounding_client_rect().width();
    Some(
        rows.iter()
            .filter_map(|r| r.get(index))
            .map(width)
            .fold(width(head), f64::max),
    )
}

/// The position of a cell among the cells of its row.
fn cell_index(cell: &web_sys::Element) -> Option<u32> {
    let parent = cell.parent_element()?;
    let cells = parent.query_selector_all(":scope > .dt-cell").ok()?;
    let node: &web_sys::Node = cell.as_ref();
    (0..cells.length()).find(|&i| cells.item(i).is_some_and(|n| n.is_same_node(Some(node))))
}

/// Where the parent of the element `id` (the anchor of a button) puts a popover inside its closest `container` (a CSS selector): how far
/// from the inline-start edge of the container (the left one in a left-to-right page, the right one in a right-to-left page) the popover
/// starts, kept so that it stays inside the container (#914).
pub fn under_parent(id: &str, container: &str) -> Option<f64> {
    let el = element(id)?;
    let parent = el.parent_element()?.get_bounding_client_rect();
    let frame_el = el.closest(container).ok().flatten()?;
    let frame = frame_el.get_bounding_client_rect();
    let rtl = web_sys::window()?
        .get_computed_style(&frame_el)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("direction").ok())
        .is_some_and(|d| d == "rtl");
    let most = (frame.width() - f64::from(el.offset_width())).max(0.0);
    let start = if rtl {
        frame.right() - parent.right()
    } else {
        parent.left() - frame.left()
    };
    Some(start.clamp(0.0, most))
}
