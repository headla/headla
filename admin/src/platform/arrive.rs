//! The keyboard focus when a page arrives (issue #315): where a page starts, and when it leaves the focus where it is, because a person already
//! uses a control of the page (issue #1329). `app::arrival` says when a page arrives.

use super::focus::first_field;
use wasm_bindgen::JsCast;

/// What has the focus when a page arrives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    /// An open dialog.
    Dialog,
    /// Nothing (the document itself).
    Nothing,
    /// A control inside the page, or in the form of a page before signing in (issue #1698). The heading of the page is none, and the menus and
    /// the list beside the page are not inside it.
    Control,
    /// Anything else: the sidebar, the header, the heading of the page.
    Other,
}

/// What has the focus now.
fn holder(doc: &web_sys::Document) -> Holder {
    let Some(active) = doc.active_element() else {
        return Holder::Nothing;
    };
    let inside = |selector: &str| active.closest(selector).ok().flatten().is_some();
    if ["BODY", "HTML"].contains(&active.tag_name().as_str()) {
        Holder::Nothing
    } else if inside("[role=dialog]") {
        Holder::Dialog
    } else if inside(".page > *, .auth-form *") && !inside("[data-testid=page-title]") {
        Holder::Control
    } else {
        Holder::Other
    }
}

/// How far a page takes the focus when it arrives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrive {
    /// The page starts where it says, a field or its heading, whatever has the focus.
    Anywhere,
    /// The same after a page change: a control of the page that a person already uses keeps the focus (issue #1329).
    NewPage,
    /// The same, but the focus stays where it is unless it went nowhere.
    IfLost,
    /// Only a form that starts in its first field (a page that was loaded afresh keeps the browser's own start, the skip link), unless a
    /// control of the page has the focus.
    FieldOnly,
}

impl Arrive {
    /// May the page take the focus from what has it? Never from an open dialog.
    pub fn takes_from(self, holder: Holder) -> bool {
        match (self, holder) {
            (_, Holder::Dialog) => false,
            (Arrive::Anywhere, _) => true,
            (Arrive::IfLost, held) => held == Holder::Nothing,
            (Arrive::NewPage | Arrive::FieldOnly, held) => held != Holder::Control,
        }
    }
}

/// Move the focus to where a page starts (issue #315): the first field of the form that says it starts in a field
/// (`data-start="field"`: a new item), else the heading of the page, else the first field of a page before signing in; true when it
/// was moved or there is nothing to do (`how` says how far it goes).
pub fn arrive(how: Arrive) -> bool {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return true;
    };
    if !how.takes_from(holder(&doc)) {
        return true;
    }
    let form = doc.query_selector("[data-start=field]").ok().flatten();
    let in_form = form.as_ref().and_then(first_field);
    if how == Arrive::FieldOnly {
        return in_form.is_some_and(|el| el.focus().is_ok());
    }
    let target = in_form
        .or_else(|| {
            doc.query_selector("[data-testid=page-title]")
                .ok()
                .flatten()
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        })
        .or_else(|| {
            let signed_in = doc.query_selector("[data-testid=app-shell]").ok().flatten();
            let body = doc.body()?;
            signed_in
                .is_none()
                .then(|| first_field(body.as_ref()))
                .flatten()
        });
    target.is_some_and(|el| el.focus().is_ok())
}

/// Move the focus into the right panel (the quick look of a row that was opened with the keyboard): its heading; false until it is drawn.
pub fn arrive_in_aside() -> bool {
    let found = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector("[data-testid=app-aside] .aside-title")
                .ok()
                .flatten()
        })
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    found.is_some_and(|el| el.focus().is_ok())
}

#[cfg(test)]
mod tests {
    use super::{Arrive, Holder};

    // The closest test is `focus::tests::focus_outside_or_on_the_dialog_itself_comes_in_at_the_start_or_the_end`; it cannot be extended, because it is about Tab
    // inside a dialog, and this is about a page that opens (issue #1329).
    #[test]
    fn a_page_that_arrives_never_takes_the_focus_from_a_dialog_or_from_a_control_in_use() {
        let takes = |how: Arrive| {
            [
                Holder::Dialog,
                Holder::Nothing,
                Holder::Control,
                Holder::Other,
            ]
            .map(|h| how.takes_from(h))
        };
        assert_eq!(takes(Arrive::NewPage), [false, true, false, true]);
        assert_eq!(takes(Arrive::FieldOnly), [false, true, false, true]);
        assert_eq!(takes(Arrive::IfLost), [false, true, false, false]);
        // "Save and add another" asks for the first field itself, whatever has the focus.
        assert_eq!(takes(Arrive::Anywhere), [false, true, true, true]);
    }
}
