//! Breadcrumbs: where a page sits, with links to the places above it.

use super::{title_break, Link};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// One step: its label and, for all but the last, where it leads.
#[derive(Clone, PartialEq, Debug)]
pub struct Crumb {
    pub label: String,
    pub to: Option<Route>,
}

impl Crumb {
    pub fn to(label: &str, to: Route) -> Crumb {
        Crumb {
            label: label.into(),
            to: Some(to),
        }
    }

    /// The page itself (not a link).
    pub fn here(label: &str) -> Crumb {
        Crumb {
            label: label.into(),
            to: None,
        }
    }
}

#[component]
pub fn Breadcrumbs(crumbs: Vec<Crumb>) -> Element {
    // How many links share the row: the stylesheet caps each at its part (issue #406).
    let links = crumbs.iter().filter(|c| c.to.is_some()).count().max(1);
    rsx! {
        nav { class: "breadcrumbs", style: "--links:{links}", "aria-label": t!("components-breadcrumbs-breadcrumb"), "data-testid": "breadcrumbs",
            for (i, c) in crumbs.iter().enumerate() {
                if i > 0 { span { class: "sep", key: "sep-{i}", "/" } }
                match c.to.clone() {
                    // Each part names its whole text: a long one is cut with an ellipsis (issue #406).
                    Some(to) => rsx! { Link { key: "{i}", to, title: c.label.clone(), "{c.label}" } },
                    // The page itself has the break points of a page title, so on a phone a long address wraps to a second line (issue #707).
                    None => rsx! { span { key: "{i}", class: "current", title: "{c.label}",
                        for (n, piece) in title_break::pieces(&c.label).into_iter().enumerate() { Fragment { key: "{n}", "{piece}" wbr {} } } } },
                }
            }
        }
    }
}
