//! The frame every page of the admin is drawn in, and the kind it declares (issue #495). A *list page* (a table, a library, a log) uses
//! the whole width of the page area: a table gains from width. A *form page* (anything that edits one thing) has a readable column, and the
//! item page also a rail of details beside it on a wide window. The kind is written as `data-kind` and the stylesheet (`layout/form-page.css`)
//! sets the width, so no page sets a width of its own (`crates/arch/tests/page_kinds.rs`).

use dioxus::prelude::*;

/// What a page is, as far as its width goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageKind {
    /// Uses the full width of the page area.
    #[default]
    List,
    /// A readable column.
    Form,
    /// A readable column with the rail of details beside it on a wide window.
    FormRail,
}

impl PageKind {
    /// The word written as `data-kind`, which the stylesheet reads.
    pub fn word(self) -> &'static str {
        match self {
            PageKind::List => "list",
            PageKind::Form => "form",
            PageKind::FormRail => "form-rail",
        }
    }
}

/// The frame of a page: its kind decides its width.
#[component]
pub fn PageFrame(kind: PageKind, children: Element) -> Element {
    rsx! { div { class: "page", "data-kind": kind.word(), {children} } }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `router_panel_tests::every_page_is_a_list_page_or_a_form_page_...`; it cannot be extended, because it asks which
    // kind a route has, and this pins the words the stylesheet reads.
    #[test]
    fn the_stylesheet_reads_the_words_of_the_kinds() {
        let css = include_str!("../../../styles/layout/form-page.css");
        for kind in [PageKind::List, PageKind::Form, PageKind::FormRail] {
            let selector = format!("data-kind=\"{}\"", kind.word());
            assert_eq!(
                css.contains(&selector),
                kind != PageKind::List,
                "{selector}"
            );
        }
    }
}
