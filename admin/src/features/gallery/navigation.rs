//! Gallery: the parts that move around the admin (issue #406): Tabs (with a disabled tab, and as a navigation) and
//! Breadcrumbs (a long title, and several long links). The header and the sidebar around the gallery are the shell itself, so they need no demo of their own.

use super::{Demo, Section};
use crate::components::{Breadcrumbs, Crumb, Tabs};
use crate::router::Route;
use dioxus::prelude::*;

/// A title longer than any row, to show that the last part is cut with an ellipsis.
const LONG: &str =
    "The yearly report of every regional office, with the figures of each month and every appendix";

/// Link labels long enough that three of them, side by side, are wider than a phone: the links give way as a group.
const LONG_LINKS: [&str; 3] = [
    "Every component of the admin",
    "Navigation and the ways back",
    "Breadcrumbs of a deep page",
];

fn tabs() -> Vec<(String, String)> {
    [
        ("gallery", "Gallery"),
        ("messages", "Messages"),
        ("settings", "Settings"),
        ("archive", "Archive"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

#[component]
fn TabDemos() -> Element {
    let (list, nav) = (
        use_signal(|| "gallery".to_string()),
        use_signal(|| "messages".to_string()),
    );
    let here = || Route::Gallery(super::routes::Route::Page);
    let shown = tabs()
        .into_iter()
        .find(|(k, _)| *k == list())
        .map(|(_, v)| v)
        .unwrap_or_default();
    rsx! {
        Demo { title: "Tabs: the last one disabled",
            Tabs { tabs: tabs(), active: list, prefix: "g-tab", testid: "g-tabs", disabled: vec!["archive".to_string()] }
            p { class: "dimmed small", style: "margin:0.5rem 0 0", "{shown} is open." }
        }
        Demo { title: "Tabs as a navigation",
            Tabs { tabs: tabs(), active: nav, nav: true, label: "Sections", prefix: "g-navtab", testid: "g-navtabs" }
        }
        Demo { title: "Breadcrumbs",
            div { class: "demo-crumbs", "data-testid": "g-breadcrumbs",
                Breadcrumbs { crumbs: vec![Crumb::to("Components", here()), Crumb::to("Navigation", here()), Crumb::here("Breadcrumbs")] }
            }
        }
        Demo { title: "Breadcrumbs with a long title",
            div { class: "demo-crumbs", "data-testid": "g-breadcrumbs-long",
                Breadcrumbs { crumbs: vec![Crumb::to("Components", here()), Crumb::here(LONG)] }
            }
        }
        Demo { title: "Breadcrumbs with long links",
            div { class: "demo-crumbs", "data-testid": "g-breadcrumbs-many",
                Breadcrumbs { crumbs: LONG_LINKS.iter().map(|l| Crumb::to(l, here())).chain([Crumb::here(LONG)]).collect::<Vec<_>>() }
            }
        }
    }
}

#[component]
pub fn NavigationSections() -> Element {
    rsx! {
        Section { id: "navigation", title: "Tabs and Breadcrumbs", note: "Rows of choices that switch a view, and the way back to the pages above.",
            TabDemos {}
        }
    }
}
