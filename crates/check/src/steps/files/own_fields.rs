//! The dialogs of the fields every file has (issue #1522): each offers its label, control, place, width and help text and nothing else, and
//! saves a new label. The step `file-added-fields` (`added_fields.rs`) runs them, beside the dialog of a field the project added.

use super::api::get;
use super::library::shot;
use crate::clean;
use crate::driver::Admin;
use crate::target::{Request, Target};
use headla::libs::core::files::OWN_FIELDS;
use serde_json::json;

/// What can be changed in the open dialog, by test id: its boxes, choosers, switches and tabs, but for the sample in the preview.
const SETTINGS: &str = "[...document.querySelectorAll('[data-testid=field-modal] :is(input, textarea, select, [role=combobox], [role=switch], [role=tab])')].filter(e => !e.closest('[data-testid=field-preview]')).map(e => e.dataset.testid || e.id).join()";

/// All that the dialog of a field every file has offers: what the server lets a project change of it.
const OWN: &str = "field-label,field-control,field-place,field-width,field-help-text";

/// Some of what the dialog of an added field offers beside these: options of its control and its format, the format, a heading, a formula,
/// choices, a switch and the tab of the rules.
const MORE: [&str; 7] = [
    "control-option-placeholder", "control-option-max_length", "field-format", "field-section", "field-choices", "field-hidden", "field-tab-rules",
];

/// The fields every file has that have a dialog: the ID has none.
fn with_dialog() -> impl Iterator<Item = &'static str> {
    OWN_FIELDS.into_iter().filter(|f| *f != "id")
}

/// Open the dialog of `field` and read what it offers.
async fn open_dialog(a: &Admin, field: &str) -> Result<String, String> {
    a.click(&format!("[data-testid=field-edit-{field}]")).await?;
    let shown = a.wait("[data-testid=field-modal] [data-testid=field-save]").await;
    shown.map_err(|e| format!("the dialog of the field {field}: {e}"))?;
    a.eval(SETTINGS).await
}

/// The dialog of each field every file has offers its words and its look and nothing else (issue #1522), at any width; that of an added
/// field offers everything.
pub(super) async fn dialogs(a: &Admin, w: u32) -> Result<(), String> {
    for field in with_dialog() {
        let offered = open_dialog(a, field).await?;
        let renames = a.count("[data-testid=field-modal] [data-testid=rename-section]").await;
        if offered != OWN || renames > 0 || a.count("[data-testid=field-own-note]").await != 1 {
            return Err(format!("the dialog of the field {field} offers {offered} and {renames} renames at {w} px"));
        }
        if field == "storage" {
            shot_dialog(a, field, w).await?;
        }
        // A click in a row opens its details too, which cover the list of a phone, so each dialog starts from a new page.
        a.goto("/admin/model/files").await?;
    }
    let offered = open_dialog(a, "alt_text").await?;
    let missing = OWN.split(',').filter(|s| *s != "field-help-text").chain(MORE).find(|s| !offered.split(',').any(|o| o == *s));
    let renames = a.count("[data-testid=field-modal] [data-testid=rename-section]").await;
    if missing.is_some() || renames != 1 || a.count("[data-testid=field-own-note]").await > 0 {
        return Err(format!("the dialog of the added field lacks {missing:?} or its rename ({renames}) at {w} px: {offered}"));
    }
    shot_dialog(a, "alt_text", w).await?;
    a.goto("/admin/model/files").await
}

/// Two pictures of the open dialog: from its top and scrolled to its end.
async fn shot_dialog(a: &Admin, field: &str, w: u32) -> Result<(), String> {
    shot(a, &format!("model-files-dialog-top-{field}-{w}")).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=field-modal] .modal-foot').previousElementSibling.scrollIntoView({block: 'end'}), true)").await?;
    shot(a, &format!("model-files-dialog-{field}-{w}")).await
}

/// A new label is saved from the dialog of each field every file has; then each field is again as it was.
pub(super) async fn relabel_each(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    for field in with_dialog() {
        let path = format!("/fields/files/{field}");
        let before = get(t, Some(token), &path).await.data().clone();
        let done = relabel(a, t, token, field).await;
        let back = t.call(Request::new("PATCH", &path).token(Some(token)).body(before)).await;
        let back = match back.status {
            200 => Ok(()),
            other => Err(format!("putting {field} back answered {other}: {}", back.text)),
        };
        clean::all(done, [back])?;
    }
    Ok(())
}

async fn relabel(a: &Admin, t: &Target, token: &str, field: &str) -> Result<(), String> {
    const LABEL: &str = "[data-testid=field-modal] [data-testid=field-label]";
    let label = format!("Own {field}");
    a.goto("/admin/model/files").await?;
    open_dialog(a, field).await?;
    a.select_all(LABEL).await?;
    a.erase().await?;
    a.type_into(LABEL, &label).await?;
    a.click("[data-testid=field-modal] [data-testid=field-save]").await?;
    let saved = a.wait_toast("Field saved").await;
    saved.map_err(|e| format!("the label of {field} was not saved: {e}"))?;
    let held = get(t, Some(token), &format!("/fields/files/{field}")).await;
    match held.data()["meta"]["label"] == json!(label) {
        true => Ok(()),
        false => Err(format!("the label of {field} was not kept: {}", held.text)),
    }
}
