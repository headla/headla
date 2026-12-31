//! FileInput: a drop zone for choosing files. It shows the names of the chosen files and hands the files to
//! `on_files` (to read and upload) as well as their names to `onchange`. The real file input is inside the
//! label, so the zone is a keyboard target and a click or a drop opens or fills it. Given an `again` text, a box that holds a file ends
//! in a small button with those words ("Choose another file"), where the upload icon was.

use crate::components::icons;
use crate::i18n::t;
use crate::util::unique_id;
use dioxus::html::{FileData, HasFileData};
use dioxus::prelude::*;

/// What a FileInput is given.
#[derive(Props, Clone, PartialEq)]
pub struct FileProps {
    pub onchange: EventHandler<Vec<String>>,
    /// The files themselves, to read and upload.
    #[props(default)]
    pub on_files: EventHandler<Vec<FileData>>,
    #[props(default = t!("components-file-input-choose-file-or-drop-it").to_string())]
    pub label: String,
    #[props(default)]
    pub accept: String,
    #[props(default)]
    pub multiple: bool,
    #[props(default)]
    pub id: String,
    #[props(default)]
    pub testid: String,
    #[props(default)]
    pub disabled: bool,
    #[props(default)]
    pub invalid: bool,
    /// Leave the label as it is after files are chosen (the zone hands them on and is ready for more).
    #[props(default)]
    pub quiet: bool,
    /// The words of the button at the end of a box that holds a file ("Choose another file"); none when empty.
    #[props(default)]
    pub again: String,
    /// The words of a button drawn at the end of the box, always (the zone is also dropped on): "Upload files". None: the upload icon.
    #[props(default)]
    pub action: String,
    /// Show a chosen file's name without its type ("headla-model", not "headla-model.json"): editors need not know the file type.
    #[props(default)]
    pub plain_names: bool,
}

/// The names as shown in the box: whole, or with the type after the last dot left off.
fn shown(names: &[String], plain: bool) -> String {
    let word = |n: &String| match n.rsplit_once('.') {
        Some((stem, _)) if plain && !stem.is_empty() => stem.to_string(),
        _ => n.clone(),
    };
    names.iter().map(word).collect::<Vec<_>>().join(", ")
}

#[component]
pub fn FileInput(props: FileProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("file")
        } else {
            given
        }
    });
    let (mut over, mut names, onchange, on_files) = (
        use_signal(|| false),
        use_signal(Vec::<String>::new),
        props.onchange,
        props.on_files,
    );
    let class = format!(
        "drop-zone{}{}{}",
        if over() { " over" } else { "" },
        if props.invalid { " invalid" } else { "" },
        if props.disabled { " disabled" } else { "" }
    );
    rsx! {
        label { class: "{class}", r#for: "{id}",
            ondragover: move |e| { e.prevent_default(); over.set(true); },
            ondragleave: move |_| over.set(false),
            ondrop: move |e| {
                e.prevent_default();
                over.set(false);
                let files = e.files();
                let dropped: Vec<String> = files.iter().map(|f| f.name()).collect();
                if !props.quiet {
                    names.set(dropped.clone());
                }
                onchange.call(dropped);
                on_files.call(files);
            },
            if !props.action.is_empty() {
                span { class: "drop-again", "data-testid": "drop-action", "{props.action}" }
            } else if names().is_empty() || props.again.is_empty() {
                {icons::icon("upload", 20)}
            } else {
                span { class: "drop-again", "data-testid": "file-again", "{props.again}" }
            }
            // The prompt has the colour of a hint; the names of chosen files have the colour of a value (issue #403).
            span { class: if names().is_empty() { "drop-text drop-prompt" } else { "drop-text" }, title: if names().is_empty() { "{props.label}" } else { "{shown(&names(), props.plain_names)}" }, if names().is_empty() { "{props.label}" } else { "{shown(&names(), props.plain_names)}" } }
            input {
                id: "{id}", class: "drop-input", r#type: "file", multiple: props.multiple, disabled: props.disabled,
                accept: if props.accept.is_empty() { None } else { Some(props.accept.clone()) },
                "data-testid": "{props.testid}",
                onchange: move |e| {
                    let files = e.files();
                    let chosen: Vec<String> = files.iter().map(|f| f.name()).collect();
                    if !props.quiet {
                        names.set(chosen.clone());
                    }
                    onchange.call(chosen);
                    on_files.call(files);
                },
            }
        }
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
