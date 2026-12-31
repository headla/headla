//! A row of tabs (words on a line, the chosen one underlined) that picks one of a few views. The same row, as a navigation, picks a section of a long page
//! (the Settings page): one look for every row of choices of the admin (issue #341).

use dioxus::prelude::*;

/// The look of one button of the row.
fn seg_class(on: bool) -> &'static str {
    if on {
        "tab-btn active"
    } else {
        "tab-btn"
    }
}

/// `tabs` are (key, label); the buttons get the test id `{prefix}-{key}` and the id `{prefix}-item-{key}` (`prefix` is `tab` by default).
/// `nav` makes the row a navigation (`aria-current` on the chosen one, named by `label`) instead of a list of tabs; `on_pick` is told the key
/// after it is chosen; `class` is the class of the bar around the row (by default a row above the card it switches, at the card's left edge:
/// one placement for every row of tabs, issue #341). The row is marked ambient: the fades of its edges follow its scroll position through a
/// scroll-linked animation that never ends, which is not a change of the page. `panels` says the caller draws each view as a tab panel
/// with the id `{prefix}-panel-{key}`: each tab then names the panel it shows (`aria-controls`). The keys in `disabled` are drawn faded
/// and cannot be chosen.
#[component]
pub fn Tabs(
    tabs: Vec<(String, String)>,
    active: Signal<String>,
    #[props(default)] nav: bool,
    #[props(default)] label: String,
    #[props(default = "tab".to_string())] prefix: String,
    #[props(default = "tabs".to_string())] testid: String,
    #[props(default = "tabs-bar".to_string())] class: String,
    #[props(default)] on_pick: Option<EventHandler<String>>,
    #[props(default)] panels: bool,
    #[props(default)] disabled: Vec<String>,
) -> Element {
    let mut active = active;
    let buttons = rsx! {
        for (key, text) in tabs {
            button {
                key: "{key}",
                id: "{prefix}-item-{key}",
                class: seg_class(active() == key),
                r#type: "button",
                disabled: disabled.contains(&key),
                role: if nav { None } else { Some("tab") },
                "aria-selected": if nav { None } else { Some(if active() == key { "true" } else { "false" }) },
                "aria-current": if nav && active() == key { Some("true") } else { None },
                "aria-controls": if panels && !nav { Some(format!("{prefix}-panel-{key}")) } else { None },
                "data-testid": "{prefix}-{key}",
                onclick: {
                    let key = key.clone();
                    move |_| {
                        active.set(key.clone());
                        if let Some(pick) = on_pick {
                            pick.call(key.clone());
                        }
                    }
                },
                "{text}"
            }
        }
    };
    if nav {
        return rsx! {
            nav { class: "{class}", "aria-label": "{label}", "data-testid": "{testid}", "data-ambient": "true",
                div { class: "tab-row", "data-ambient": "true", {buttons} }
            }
        };
    }
    rsx! {
        div { class: "{class}",
            div { class: "tab-row", "data-ambient": "true", role: "tablist", "data-testid": "{testid}", {buttons} }
        }
    }
}
