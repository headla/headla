//! Export and import of the data model (issue #459): Export saves `GET /model/export` as a file, and Import reads such a file back.
//! Both are labelled buttons in the page head, side by side. The import dialog first asks the server what the file would do
//! (`?preview=true`: the checks run and nothing is written), lists each collection it adds or extends by its label with how many
//! fields, relations and indexes it gets (a link table says so), and makes them only when the person confirms. On a phone the two
//! buttons are icons with their names for a screen reader, so they share one row with New collection.

use crate::app::state::AppState;
use crate::components::{icons, ErrorAlert, Facts, FileInput, Modal};
use crate::features::model::api as model_api;
use crate::i18n::{isolate_each, t};
use crate::platform::download;
use crate::util::late::set_if_alive;
use dioxus::html::FileData;
use dioxus::prelude::*;
use headla_wire::model_import::{KeptCollection, ModelChange};
use serde_json::Value;

/// The file name an export is saved under.
pub const FILE_NAME: &str = "headla-model.json";

/// The id of the dialog's file input, which its label names.
const FILE_ID: &str = "import-file-input";

/// The names the toast gives after an import: each collection the server made or changed, by its label in the preview (its key when
/// the preview did not have it, as when the project changed in between).
pub fn imported_names(done: &[String], preview: &[ModelChange]) -> Vec<String> {
    done.iter()
        .map(|name| {
            preview
                .iter()
                .find(|c| &c.collection == name)
                .map_or_else(|| name.clone(), |c| c.label.clone())
        })
        .collect()
}

/// What a change gives its collection, in words: "2 fields, 1 relation", or that it has no fields yet; a link table says so first.
pub fn detail(c: &ModelChange) -> String {
    let what = counts(c);
    if c.link {
        t!("model-import-link", what = what).to_string()
    } else {
        what
    }
}

/// The counts of a change in words.
fn counts(c: &ModelChange) -> String {
    let parts: Vec<String> = [
        (c.fields > 0).then(|| t!("model-import-fields", count = c.fields)),
        (c.relations > 0).then(|| t!("model-import-relations", count = c.relations)),
        (c.indexes > 0).then(|| t!("model-import-indexes", count = c.indexes)),
    ]
    .into_iter()
    .flatten()
    .map(|s| s.to_string())
    .collect();
    if parts.is_empty() {
        t!("model-import-no-fields").to_string()
    } else {
        parts.join(", ")
    }
}

/// The text of a chosen file as a model export, or what is wrong with it.
pub fn export_of(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(|v| v.get("collections").is_some_and(Value::is_array))
        .ok_or_else(|| t!("model-import-not-a-model").to_string())
}

/// Save the model of the project as a file.
fn export(st: AppState) {
    spawn(async move {
        match model_api::export_model(st).await {
            Ok(model) => download::download_json(FILE_NAME, &model.to_string()),
            Err(e) => st.notify(e, true),
        }
    });
}

/// The Export and Import buttons of the page head: Export for everyone who reads the model, Import for one who may make collections.
#[component]
pub fn TransferButtons(may_make: bool, importing: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut importing = importing;
    rsx! {
        button { class: "btn btn-default phone-icon", r#type: "button", "data-testid": "model-export", title: t!("model-model-export-title"),
            onclick: move |_| export(st), {icons::icon("download", 16)} span { class: "btn-text", {t!("model-model-export")} } }
        if may_make {
            button { class: "btn btn-default phone-icon", r#type: "button", "data-testid": "model-import", title: t!("model-model-import-title"),
                onclick: move |_| importing.set(true), {icons::icon("upload", 16)} span { class: "btn-text", {t!("model-model-import")} } }
        }
    }
}

/// What the dialog knows of the chosen file once the server has checked it.
#[derive(Clone, PartialEq, Default)]
struct Checked {
    export: Value,
    changes: Vec<ModelChange>,
    kept: Vec<KeptCollection>,
}

/// Read the chosen file and ask the server what importing it would do.
fn check(
    st: AppState,
    files: Vec<FileData>,
    mut checked: Signal<Option<Checked>>,
    mut error: Signal<String>,
) {
    spawn(async move {
        checked.set(None);
        let Some(file) = files.into_iter().next() else {
            return;
        };
        let text = file
            .read_string()
            .await
            .map_err(|_| t!("model-import-could-not-be-read").to_string());
        let export = match text.and_then(|t| export_of(&t)) {
            Ok(v) => v,
            Err(e) => return error.set(e),
        };
        match model_api::preview_import(st, &export).await {
            Ok(preview) => {
                error.set(String::new());
                checked.set(Some(Checked {
                    export,
                    changes: preview.changes,
                    kept: preview.kept,
                }));
            }
            Err(e) => error.set(e),
        }
    });
}

/// Make what the project lacks of the checked file, then reload the model; `running` holds while the request is out. The page may be left meanwhile.
fn run(
    st: AppState,
    c: Checked,
    open: Signal<bool>,
    mut running: Signal<bool>,
    error: Signal<String>,
) {
    running.set(true);
    dioxus::core::spawn_forever(async move {
        let done = model_api::import_model(st, &c.export).await;
        set_if_alive(running, false);
        match done {
            Ok(done) if done.collections.is_empty() => {
                set_if_alive(open, false);
                st.notify(t!("model-import-nothing"), false);
            }
            Ok(done) => {
                let names = imported_names(&done.collections, &c.changes);
                // Close first: the dialog is gone when the toast shows, so opening it again starts with an empty file field (#978).
                set_if_alive(open, false);
                st.notify(t!("model-import-done", names = isolate_each(&names)), false);
                st.reload_schema().await;
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// The header over the columns of the lists of collections: what is listed, and what each gets.
fn heads() -> Option<(String, String)> {
    Some((
        t!("model-import-head-collection"),
        t!("model-import-head-gets"),
    ))
}

/// What the checked file adds and leaves: the new collections, the ones that get more, and the ones left as they are, each a
/// heading with its count and one row per collection (its label, then what it gets).
#[component]
fn Summary(checked: Checked, running: bool) -> Element {
    let row = |c: &ModelChange| (c.label.clone(), detail(c));
    let new: Vec<(String, String)> = checked.changes.iter().filter(|c| c.made).map(row).collect();
    let more: Vec<(String, String)> = checked
        .changes
        .iter()
        .filter(|c| !c.made)
        .map(row)
        .collect();
    let kept: Vec<(String, String)> = checked
        .kept
        .iter()
        .map(|k| (k.collection.clone(), k.reason.clone()))
        .collect();
    rsx! {
        div { class: "stack", role: "status", "data-testid": "import-summary",
            // While the import runs, "nothing to add" would contradict the button.
            if new.is_empty() && more.is_empty() && !running {
                p { style: "margin:0", "data-testid": "import-nothing-new", {t!("model-import-none-new")} }
            }
            if !new.is_empty() {
                div { "data-testid": "import-new", Facts { title: t!("model-import-new", count = new.len()), rows: new, heads: heads() } }
            }
            if !more.is_empty() {
                div { "data-testid": "import-more", Facts { title: t!("model-import-more", count = more.len()), rows: more, heads: heads() } }
            }
            if !kept.is_empty() {
                div { "data-testid": "import-kept", Facts { title: t!("model-import-kept"), rows: kept } }
            }
        }
    }
}

/// The dialog that imports a model file.
#[component]
pub fn ImportModal(open: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let (checked, error, running) = (
        use_signal(|| None::<Checked>),
        use_signal(String::new),
        use_signal(|| false),
    );
    rsx! {
        Modal { title: t!("model-import-title"), on_close: move |_| open.set(false), testid: "import-modal", side: true, sections: true, busy: running(),
            p { class: "dimmed", style: "margin:0", {t!("model-import-help")} }
            div { class: "field",
                label { class: "label", r#for: FILE_ID, {t!("model-import-file")} }
                FileInput { id: FILE_ID, label: t!("model-import-choose"), again: t!("model-import-choose-again"), accept: ".json,application/json", plain_names: true,
                    testid: "import-file", disabled: running(), onchange: move |_| {}, on_files: move |files| check(st, files, checked, error) }
            }
            if !error().is_empty() { ErrorAlert { text: error() } }
            if let Some(c) = checked() { Summary { checked: c, running: running() } }
            div { class: "modal-foot even",
                button { class: "btn btn-default", r#type: "button", disabled: running(), onclick: move |_| open.set(false), {t!("common-cancel")} }
                button { class: if running() { "btn btn-filled loading" } else { "btn btn-filled" }, r#type: "button", "data-testid": "import-run", disabled: checked().is_none(),
                    "aria-busy": if running() { "true" } else { "false" }, "aria-disabled": if running() { Some("true") } else { None },
                    onclick: move |_| if let Some(c) = checked() { if !running() { run(st, c, open, running, error) } },
                    if running() { span { class: "spinner", "aria-hidden": "true" } span { {t!("model-import-running")} } } else { {t!("model-import-run")} }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
