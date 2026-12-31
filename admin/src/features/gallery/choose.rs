//! Gallery: the components that choose from a list (Select, MultiSelect, Autocomplete).

use super::{Demo, Section};
use crate::components::{Autocomplete, MultiSelect, Opt, Select};
use dioxus::prelude::*;

/// Status-like choices with colour dots and an icon.
fn statuses() -> Vec<Opt> {
    vec![
        Opt::new("published", "Published").dot("var(--green)"),
        Opt::new("draft", "Draft").dot("var(--gray-6)"),
        Opt::new("archived", "Archived").dot("var(--orange)"),
        Opt::new("deleted", "Deleted").dot("var(--red)").disabled(),
    ]
}

/// Choices in groups, with icons.
fn grouped() -> Vec<Opt> {
    vec![
        Opt::new("articles", "Articles")
            .group("Content")
            .icon("file-text"),
        Opt::new("authors", "Authors")
            .group("Content")
            .icon("users"),
        Opt::new("users", "Users").group("Manage").icon("user"),
        Opt::new("roles", "Roles")
            .group("Manage")
            .icon("shield-check"),
        Opt::new("tokens", "API tokens")
            .group("Manage")
            .icon("key-round"),
    ]
}

/// A list long enough for a search box.
fn long() -> Vec<Opt> {
    [
        "Argentina",
        "Australia",
        "Austria",
        "Belgium",
        "Brazil",
        "Canada",
        "Chile",
        "Denmark",
        "Finland",
        "France",
        "Germany",
        "India",
        "Japan",
        "Kenya",
        "Norway",
        "Peru",
        "Spain",
        "Sweden",
    ]
    .iter()
    .map(|c| Opt::new(c.to_lowercase(), *c))
    .collect()
}

#[component]
fn SelectDemos() -> Element {
    let (mut one, mut rich, mut tall, mut gone) = (
        use_signal(|| "published".to_string()),
        use_signal(|| "authors".to_string()),
        use_signal(String::new),
        use_signal(|| "draft".to_string()),
    );
    rsx! {
        Demo { title: "Status: dots, one disabled option",
            Select { value: one(), options: statuses(), testid: "g-select", aria_label: "Status", onchange: move |v: String| one.set(v) }
        }
        Demo { title: "Groups and icons",
            Select { value: rich(), options: grouped(), testid: "g-select-rich", aria_label: "Area", onchange: move |v: String| rich.set(v) }
        }
        Demo { title: "More than eight options: search",
            Select { value: tall(), options: long(), testid: "g-select-long", aria_label: "Country", placeholder: "Choose a country", clearable: true, onchange: move |v: String| tall.set(v) }
        }
        Demo { title: "Clear",
            Select { value: gone(), options: statuses(), testid: "g-select-clear", aria_label: "Clearable status", clearable: true, onchange: move |v: String| gone.set(v) }
        }
        Demo { title: "Disabled",
            Select { value: "draft", options: statuses(), testid: "g-select-disabled", aria_label: "Disabled status", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Read-only",
            Select { value: "draft", options: statuses(), testid: "g-select-readonly", aria_label: "Read-only status", readonly: true, onchange: |_| {} }
        }
        Demo { title: "Invalid",
            div { class: "field",
                Select { value: "", options: statuses(), testid: "g-select-invalid", aria_label: "Required status", invalid: true, placeholder: "Choose a status", onchange: |_| {} }
                div { class: "error-text", "Choose a status." }
            }
        }
    }
}

#[component]
fn MultiDemos() -> Element {
    let (mut some, mut many) = (
        use_signal(|| vec!["published".to_string(), "draft".to_string()]),
        use_signal(|| vec!["japan".to_string()]),
    );
    rsx! {
        Demo { title: "Chips, select all",
            MultiSelect { value: some(), options: statuses(), testid: "g-multi", aria_label: "Statuses", onchange: move |v: Vec<String>| some.set(v) }
        }
        Demo { title: "A long list: search, no select all",
            MultiSelect { value: many(), options: long(), testid: "g-multi-long", aria_label: "Countries", placeholder: "Choose countries", onchange: move |v: Vec<String>| many.set(v) }
        }
        Demo { title: "Disabled",
            MultiSelect { value: vec!["draft".to_string()], options: statuses(), testid: "g-multi-disabled", aria_label: "Disabled statuses", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Read-only",
            MultiSelect { value: vec!["draft".to_string()], options: statuses(), testid: "g-multi-readonly", aria_label: "Read-only statuses", readonly: true, onchange: |_| {} }
        }
    }
}

#[component]
fn AutoDemos() -> Element {
    let mut text = use_signal(String::new);
    rsx! {
        Demo { title: "Suggestions as you type",
            Autocomplete { value: text(), options: long(), testid: "g-auto", aria_label: "Country", placeholder: "Start typing a country", onchange: move |v: String| text.set(v) }
        }
        Demo { title: "Disabled",
            Autocomplete { value: "Japan", options: long(), testid: "g-auto-disabled", aria_label: "Disabled country", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Invalid",
            Autocomplete { value: "Atlantis", options: long(), testid: "g-auto-invalid", aria_label: "Unknown country", invalid: true, onchange: |_| {} }
        }
    }
}

#[component]
pub fn ChooseSections() -> Element {
    rsx! {
        Section { id: "select", title: "Select", note: "One choice. A search box after eight options, a clear button, groups, icons and colour dots.", SelectDemos {} }
        Section { id: "multi", title: "MultiSelect", note: "Several choices as chips; Enter in the search switches an option on or off.", MultiDemos {} }
        Section { id: "autocomplete", title: "Autocomplete", note: "A text field that suggests; the text is the value.", AutoDemos {} }
    }
}
