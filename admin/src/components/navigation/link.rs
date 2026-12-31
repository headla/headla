//! Links inside the admin: real hrefs that stay in the app on a normal click.

use super::shell::use_shell;
use crate::router::Route;
use dioxus::prelude::*;

/// A real link to an admin page: opens in a new tab with a middle click,
/// stays in the app on a normal click. `title` is the whole text, for a link whose words can be cut.
#[component]
pub fn Link(
    to: Route,
    children: Element,
    #[props(default)] class: String,
    #[props(default)] testid: String,
    #[props(default)] title: String,
) -> Element {
    let shell = use_shell();
    let href = to.path();
    rsx! {
        a {
            class: "{class}",
            href: "{href}",
            "data-testid": "{testid}",
            title: if title.is_empty() { None } else { Some(title.clone()) },
            onclick: move |e: MouseEvent| {
                e.prevent_default();
                if let Some(shell) = shell {
                    shell.navigate.call(to.clone());
                }
            },
            {children}
        }
    }
}
