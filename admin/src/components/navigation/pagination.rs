//! Pagination: numbered pages with previous / next, in the common look (issue #407): 32 px squares 8 px apart, arrows with a
//! name for previous and next, the page shown filled and marked as the current page.

use crate::components::icons;
use crate::i18n::t;
use dioxus::prelude::*;

/// Numbered pages with previous / next.
#[component]
pub fn Pagination(page: usize, pages: usize, onchange: EventHandler<usize>) -> Element {
    let pages = pages.max(1);
    let mut shown: Vec<usize> = vec![];
    for p in 1..=pages {
        if p == 1 || p == pages || (p + 2 >= page && p <= page + 2) {
            shown.push(p);
        }
    }
    let mut items: Vec<Option<usize>> = vec![];
    let mut last = 0;
    for p in shown {
        if p > last + 1 {
            items.push(None);
        }
        items.push(Some(p));
        last = p;
    }
    rsx! {
        div { class: "pagination", "data-testid": "pagination",
            button {
                class: "page-btn icon-tip",
                disabled: page <= 1,
                "aria-label": t!("components-pagination-previous"),
                onclick: move |_| onchange.call(page - 1),
                {icons::icon("chevron-left", 16)}
            }
            for (i, it) in items.into_iter().enumerate() {
                match it {
                    Some(p) => rsx! {
                        button {
                            key: "{i}",
                            class: if p == page { "page-btn active" } else { "page-btn" },
                            "aria-current": if p == page { "page" },
                            onclick: move |_| onchange.call(p),
                            "{p}"
                        }
                    },
                    // The gap is an icon with a name for the screen reader, not a bare "…" in the page.
                    None => rsx! { span { key: "{i}", class: "dimmed", role: "img", "aria-label": t!("components-pagination-more-pages"), style: "padding:0 0.25rem", {icons::icon("ellipsis", 16)} } },
                }
            }
            button {
                class: "page-btn icon-tip",
                disabled: page >= pages,
                "aria-label": t!("components-pagination-next"),
                onclick: move |_| onchange.call(page + 1),
                {icons::icon("chevron-right", 16)}
            }
        }
    }
}
