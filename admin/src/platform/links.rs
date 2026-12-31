//! Links in an editable area (the rich text control). The form that makes a link takes the focus, so the selection of the area is
//! kept here while it is open. The link the selection is in is read, and a link is made, changed or removed with the browser's own
//! editing commands (`insertHTML`, `unlink`), so each is one step of the area's undo history (issue #431). The address is checked by
//! the caller before it gets here.
//!
//! A new link takes the selected words with their formatting (bold, italic) while its words are left as they were. A selection that
//! starts or ends inside a link takes that link off: the edit covers the whole old link, the new link holds only the selected words
//! (or the words typed for them), and the words of the old link outside the selection stay as plain text. So a link is never put
//! inside another one, and no word the form did not show is lost or taken into the link (review of #431).

use super::dom::element;
use headla_core::items::escape_html as escape;
use std::cell::RefCell;
use wasm_bindgen::JsCast;

/// A link: its address, its words and whether it opens in a new tab.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    pub href: String,
    pub text: String,
    pub new_tab: bool,
}

/// The area the open link form works on, and the range of it the form was opened on.
struct Kept {
    area: String,
    range: web_sys::Range,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// The HTML of `link`: its address and target, and as its words `inner` (the formatted words of the text, already HTML) or else
/// the words of the link, escaped.
pub fn markup(link: &Link, inner: Option<&str>) -> String {
    let target = if link.new_tab {
        " target=\"_blank\""
    } else {
        ""
    };
    let words = inner.map_or_else(|| escape(&link.text), str::to_string);
    format!(
        "<a href=\"{}\" rel=\"noopener noreferrer\"{target}>{words}</a>",
        escape(&link.href)
    )
}

/// Are the words of the form (`typed`) the words the selection held (`had`)? Then the link keeps their formatting.
pub fn keeps_words(typed: &str, had: &str) -> bool {
    !had.trim().is_empty() && typed.trim() == had.trim()
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

/// The kept area and range.
fn kept_in() -> Option<(String, web_sys::Range)> {
    KEPT.with(|k| {
        k.borrow()
            .as_ref()
            .map(|k| (k.area.clone(), k.range.clone()))
    })
}

fn kept() -> Option<web_sys::Range> {
    kept_in().map(|(_, range)| range)
}

fn selection() -> Option<web_sys::Selection> {
    web_sys::window()?.get_selection().ok().flatten()
}

/// The range that holds the end of `area`, where a link goes when the selection is not in it.
fn end_of(area: &web_sys::HtmlElement) -> Option<web_sys::Range> {
    let range = document()?.create_range().ok()?;
    range.select_node_contents(area).ok()?;
    range.collapse_with_to_start(false);
    Some(range)
}

/// Keep the selection of the area `id` for the link form. A selection outside the area keeps the end of the area.
pub fn remember(id: &str) {
    let Some(area) = element(id) else { return };
    let inside = selection()
        .filter(|s| s.range_count() > 0)
        .and_then(|s| s.get_range_at(0).ok())
        .filter(|r| {
            r.common_ancestor_container()
                .ok()
                .is_some_and(|n| area.contains(Some(&n)))
        });
    let kept = inside.or_else(|| end_of(&area)).map(|range| Kept {
        area: id.to_string(),
        range,
    });
    KEPT.with(|k| *k.borrow_mut() = kept);
}

/// The link element `node` is in (the link itself, or the link around its text).
fn anchor_around(node: &web_sys::Node) -> Option<web_sys::Element> {
    let el = match node.clone().dyn_into::<web_sys::Element>() {
        Ok(el) => el,
        Err(node) => node.parent_element()?,
    };
    el.closest("a").ok().flatten()
}

/// The link the whole range is in.
fn anchor_of(range: &web_sys::Range) -> Option<web_sys::Element> {
    anchor_around(&range.common_ancestor_container().ok()?)
}

/// The link the kept selection is in, if any.
pub fn found_link() -> Option<Link> {
    let anchor = anchor_of(&kept()?)?;
    Some(Link {
        href: anchor.get_attribute("href").unwrap_or_default(),
        text: anchor.text_content().unwrap_or_default(),
        new_tab: anchor.get_attribute("target").as_deref() == Some("_blank"),
    })
}

/// The words the kept selection holds (empty when it holds none).
pub fn selected_text() -> String {
    kept()
        .map(|r| String::from(r.to_string()))
        .unwrap_or_default()
}

/// Grow `range` so that neither of its ends is inside a link.
fn outside_links(range: &web_sys::Range) -> Option<()> {
    if let Some(a) = anchor_around(&range.start_container().ok()?) {
        range.set_start_before(&a).ok()?;
    }
    if let Some(a) = anchor_around(&range.end_container().ok()?) {
        range.set_end_after(&a).ok()?;
    }
    Some(())
}

/// The HTML of the words from `start` (container and offset) to `end`, with the links among them taken off (their words stay).
fn words_between(start: (web_sys::Node, u32), end: (web_sys::Node, u32)) -> Option<String> {
    let range = document()?.create_range().ok()?;
    range.set_start(&start.0, start.1).ok()?;
    range.set_end(&end.0, end.1).ok()?;
    words_without_links(&range)
}

/// The start and the end of `range`, as container and offset.
fn ends(range: &web_sys::Range) -> Option<((web_sys::Node, u32), (web_sys::Node, u32))> {
    Some((
        (range.start_container().ok()?, range.start_offset().ok()?),
        (range.end_container().ok()?, range.end_offset().ok()?),
    ))
}

/// The HTML of a new link on the selection `range`, which grows past the links its ends are in: the words of those links outside the
/// selection, as plain text, around the link. The link keeps the formatting of the selected words when its words are theirs.
fn new_link_html(range: &web_sys::Range, link: &Link) -> Option<String> {
    let had = String::from(range.to_string());
    let (start, end) = ends(range)?;
    let inner = words_without_links(range).filter(|_| keeps_words(&link.text, &had));
    outside_links(range)?;
    let (grown_start, grown_end) = ends(range)?;
    let before = words_between(grown_start, start)?;
    let after = words_between(end, grown_end)?;
    Some(format!("{before}{}{after}", markup(link, inner.as_deref())))
}

/// The HTML of the words in `range`, with the links among them taken off (their words stay).
fn words_without_links(range: &web_sys::Range) -> Option<String> {
    let holder = document()?.create_element("div").ok()?;
    let words = range.clone_contents().ok()?;
    holder.append_child(&words).ok()?;
    let links = holder.query_selector_all("a").ok()?;
    for i in 0..links.length() {
        let link = links.item(i)?;
        let parent = link.parent_node()?;
        while let Some(child) = link.first_child() {
            parent.insert_before(&child, Some(&link)).ok()?;
        }
        parent.remove_child(&link).ok()?;
    }
    Some(holder.inner_html())
}

/// Select `range` in its area, which takes the focus, so that an editing command works on it.
fn select(area: &str, range: &web_sys::Range) -> Option<()> {
    element(area)?.focus().ok()?;
    let sel = selection()?;
    sel.remove_all_ranges().ok()?;
    sel.add_range(range).ok()
}

/// Run an editing command on the selection, then keep where the selection is after it (the form gives the focus back there).
fn edit(area: &str, command: &str, value: &str) -> bool {
    if !super::editing::exec(command, value) {
        return false;
    }
    if let Some(range) = selection()
        .filter(|s| s.range_count() > 0)
        .and_then(|s| s.get_range_at(0).ok())
    {
        KEPT.with(|k| {
            *k.borrow_mut() = Some(Kept {
                area: area.to_string(),
                range,
            })
        });
    }
    true
}

/// Make the kept selection the link `link`. A link the selection is in takes the new address, words and target. False when nothing
/// could be changed.
pub fn apply(link: &Link) -> bool {
    let Some((area, range)) = kept_in() else {
        return false;
    };
    let html = match anchor_of(&range) {
        Some(anchor) => {
            let had = anchor.text_content().unwrap_or_default();
            let inner = keeps_words(&link.text, &had).then(|| anchor.inner_html());
            range
                .select_node(&anchor)
                .ok()
                .map(|()| markup(link, inner.as_deref()))
        }
        None => new_link_html(&range, link),
    };
    let Some(html) = html else { return false };
    select(&area, &range).is_some() && edit(&area, "insertHTML", &html)
}

/// Take the link the kept selection is in away: its words stay, with their formatting. False when there is no link.
pub fn unlink() -> bool {
    let Some((area, range)) = kept_in() else {
        return false;
    };
    let Some(anchor) = anchor_of(&range) else {
        return false;
    };
    range.select_node_contents(&anchor).is_ok()
        && select(&area, &range).is_some()
        && edit(&area, "unlink", "")
}

/// Give the focus back to the area `id`, with the selection the link form was opened on (or the one a change left). Focusing an area
/// moves its caret to the start, so the selection is put back after the focus.
pub fn return_to(id: &str) {
    let Some(area) = element(id) else {
        return;
    };
    let _ = area.focus();
    if let (Some(range), Some(sel)) = (kept(), selection()) {
        let _ = sel.remove_all_ranges();
        let _ = sel.add_range(&range);
    }
}
