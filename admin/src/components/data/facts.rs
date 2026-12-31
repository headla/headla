//! A block of facts for a right panel: a heading and a label with its words for each fact, drawn as the panel's details are.

use crate::components::Loader;
use crate::i18n::{dates, env, isolate, t};
use crate::platform::console;
use dioxus::prelude::*;

/// What a panel says when its facts could not be loaded: one translated sentence, never the error itself (it may hold server
/// internals). The error goes to the browser's console under `what` (an id such as `role-panel`) for the person who looks into it.
pub fn load_failed(what: &str, err: &str) -> String {
    console::failed(what, err);
    t!("shell-panel-load-failed")
}

/// A heading and its facts, one (label, words) pair each. `heads` puts a header over the two columns (a list of several facts that
/// each have more than a word: the collections an import adds, issue #1169); it is for the eye, so a screen reader skips it.
#[component]
pub fn Facts(
    title: String,
    rows: Vec<(String, String)>,
    #[props(default)] heads: Option<(String, String)>,
) -> Element {
    rsx! {
        section { class: "stack", "data-testid": "aside-facts",
            h3 { class: "aside-heading", "{title}" }
            dl { class: "kv aside-kv",
                if let Some((first, second)) = heads {
                    dt { class: "kv-head", "aria-hidden": "true", "{first}" }
                    dd { class: "kv-head", "aria-hidden": "true", "{second}" }
                }
                for (i, (label, value)) in rows.into_iter().enumerate() {
                    dt { key: "{i}-label", "{label}" }
                    dd { "{value}" }
                }
            }
        }
    }
}

/// What a panel of facts draws of its load: the loader while it runs, the sentence `failed` makes of an error, else the heading
/// and the rows `facts` makes of what was read.
pub fn facts_panel<T>(
    read: Option<&Result<T, String>>,
    failed: impl FnOnce(&str) -> String,
    facts: impl FnOnce(&T) -> (String, Vec<(String, String)>),
) -> Element {
    match read {
        None => rsx! { Loader {} },
        Some(Err(e)) => rsx! { p { class: "dimmed small", {failed(e)} } },
        Some(Ok(f)) => {
            let (title, rows) = facts(f);
            rsx! { Facts { title, rows } }
        }
    }
}

/// A time of the log as the reader's language writes it ("Dec 2, 2026 at 16:35"), set apart from the words around it (issue #1938);
/// the text as it is when it is no time.
pub fn log_time(iso: &str) -> String {
    isolate(&dates::time(iso, &env()).unwrap_or_else(|| iso.to_string()))
}
