//! The bar under the rows: how many there are, and (for paged lists) the
//! range shown, the page size and the pages.

use super::table_state::PAGE_SIZES;
use super::types::Paging;
use crate::components::{Opt, Pagination, Select};
use crate::i18n::t;
use dioxus::prelude::*;

/// "1 item", "7 items": the form follows the plural rule of the language of the admin (issue #238).
pub fn count_text(total: usize, noun: &str, nouns: &str) -> String {
    t!(
        "components-data-table-count",
        count = total,
        noun = noun,
        nouns = nouns
    )
}

/// "26–50 of 60 items": the rows of the page and how many there are; only the count ("6 items") when everything fits on one page.
pub fn range_text(page: usize, size: usize, total: usize, noun: &str, nouns: &str) -> String {
    if total <= size.max(1) {
        return count_text(total, noun, nouns);
    }
    let from = (page.max(1) - 1) * size + 1;
    t!(
        "components-data-table-range",
        from = from,
        to = (page.max(1) * size).min(total),
        total = total,
        nouns = nouns
    )
}

/// Is the page-size select offered: only when the rows do not all fit on the smallest page (issue #341: 6 articles have no "25 / page").
pub fn offers_sizes(total: usize) -> bool {
    total > PAGE_SIZES[0]
}

/// Pages needed for `total` rows (at least one).
pub fn page_count(total: usize, size: usize) -> usize {
    total.div_ceil(size.max(1)).max(1)
}

#[component]
pub fn Footer(total: usize, noun: String, nouns: String, paging: Option<Paging>) -> Element {
    rsx! {
        div { class: "pagination-bar dt-footer",
            if let Some(p) = &paging {
                span { class: "dimmed small", "data-testid": "item-count", "{range_text(p.page, p.size, total, &noun, &nouns)}" }
            } else {
                span { class: "dimmed small", "data-testid": "item-count", "{count_text(total, &noun, &nouns)}" }
            }
            // A list that fits on the smallest page has no page size and no pages to choose.
            if let (Some(p), true) = (paging, offers_sizes(total)) {
                div { class: "grow" }
                Select {
                    value: "{p.size}",
                    options: PAGE_SIZES.iter().map(|n| Opt::new(n.to_string(), t!("components-data-table-page", n = n))).collect::<Vec<_>>(),
                    aria_label: t!("components-data-table-rows-per-page"),
                    testid: "page-size",
                    class: "w-150 sm",
                    onchange: move |v: String| p.on_size.call(v.parse().unwrap_or(25)),
                }
                if page_count(total, p.size) > 1 {
                    Pagination { page: p.page, pages: page_count(total, p.size), onchange: move |n| p.on_page.call(n) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_ranges_and_pages() {
        assert_eq!(count_text(1, "item", "items"), "1 item");
        assert_eq!(count_text(0, "item", "items"), "0 items");
        assert_eq!(count_text(7, "entry", "entries"), "7 entries");
        assert_eq!(
            range_text(1, 25, 7, "item", "items"),
            "7 items",
            "one page says the count once"
        );
        assert_eq!(range_text(1, 25, 25, "item", "items"), "25 items");
        assert_eq!(range_text(1, 25, 26, "item", "items"), "1–25 of 26 items");
        assert_eq!(range_text(2, 25, 60, "item", "items"), "26–50 of 60 items");
        assert_eq!(range_text(3, 25, 60, "item", "items"), "51–60 of 60 items");
        assert_eq!(range_text(1, 25, 0, "item", "items"), "0 items");
        assert_eq!(range_text(1, 25, 1, "item", "items"), "1 item");
        assert_eq!(page_count(0, 25), 1);
        assert_eq!(page_count(25, 25), 1);
        assert_eq!(page_count(26, 25), 2);
        assert_eq!(page_count(5, 0), 5, "a size of 0 counts as 1");
        assert!(!offers_sizes(0), "an empty list chooses no page size");
        assert!(!offers_sizes(6), "6 rows fit on the smallest page");
        assert!(!offers_sizes(10));
        assert!(offers_sizes(11), "11 rows need a choice of page size");
    }
}
