//! The list of the components that draw only an icon agrees with the admin's own code (issue #1392).

use super::children;
use super::scan::after_matching;
use crate::comments::without_rust_comments;
use crate::icon_calls::{with_one_icon_call, ICON_COMPONENTS};
use crate::source_scan::rust_sources;
use std::collections::BTreeSet;

/// The bodies of the `rsx!` blocks in `code`, each with its braces.
fn rsx_blocks(code: &str) -> Vec<&str> {
    code.match_indices("rsx! {")
        .map(|(at, start)| at + start.len() - 1)
        .map(|open| &code[open..after_matching(code, open)])
        .collect()
}

/// Does this `rsx!` block draw one icon and nothing else: an `svg`, an icon, or a `span` around an icon?
fn draws_only_an_icon(block: &str) -> bool {
    let inner = block[1..block.len() - 1].trim();
    if inner.starts_with("svg {") {
        return true;
    }
    let body = match inner.strip_prefix("span ") {
        Some(span) if after_matching(span, 0) == span.len() => span,
        _ => block,
    };
    let (icons, others, _) = children(body);
    icons > 0 && others == 0
}

/// The components of `code` whose every `rsx!` block draws only an icon.
fn icon_components(code: &str) -> Vec<String> {
    code.split("#[component]")
        .skip(1)
        .filter_map(|rest| {
            let (_, rest) = rest.split_once("fn ")?;
            let name = rest.split('(').next()?;
            let blocks = rsx_blocks(rest.split_once("\n}\n")?.0);
            let only_icons = !blocks.is_empty() && blocks.iter().all(|b| draws_only_an_icon(b));
            only_icons.then(|| name.to_string())
        })
        .collect()
}

// Closest test: `an_icon_component_counts_at_the_buttons_level_and_in_an_arm` in `tests/icon_buttons.rs`; it plants buttons, while this one
// reads the components of the admin, with the reader of this module, which `tests/` does not see.
#[test]
fn every_component_that_draws_only_an_icon_is_in_the_list() {
    let found: BTreeSet<String> = rust_sources()
        .iter()
        .filter(|(path, _)| path.starts_with("admin/src/"))
        .flat_map(|(path, text)| {
            icon_components(&with_one_icon_call(path, &without_rust_comments(text)))
        })
        .collect();
    let listed: BTreeSet<String> = ICON_COMPONENTS.iter().map(|n| n.to_string()).collect();
    assert_eq!(found, listed);
}
