//! Issue #1378: `/files` is the only way to a file, so the details of a file show the fields a project added to its files and save them, and
//! the data model offers no rename and no delete of `files` or of a field every file has (issue #1447). The closest step, `media-library`
//! (`library.rs`), reads the files as every project has them, and its file is almost full; this one adds two fields of its own and takes
//! them away again. The saved change is a version of the file that is put back, and the export of the files holds the added field
//! (issue #1436).

use super::api::get;
use super::library::shot;
use super::open_file::{shot_whole, stored_picture};
use super::own_fields::{dialogs, relabel_each};
use crate::clean;
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("file-added-fields", 398, |c, r| {
    if let Some(admin) = c.admin {
        let fails = clean::as_admin(c.target, NAMES, async |token| run(admin, c.target, token).await).await;
        r.record_fails("file-added-fields", &fails, "the details of a file show the fields the project added, at 390 and 1440 px, save them with the title, and say at the field what is missing; text typed while a save runs stays as a change; a version of the file was put back with them and the export holds them; the data model offers no rename and no delete of the files and of the fields every file has, and both for an added field; the dialog of each field every file has offers its label, control, place, width and help text and nothing else, and saves a new label");
    }
});

const FILE: &str = "selftest-added-fields.png";
const NAMES: clean::Names<'static> = clean::Names {
    fields: &[("files", "alt_text"), ("files", "approved")],
    files: &[FILE],
    ..clean::Names::NONE
};

const ALT: &str = "[data-testid=field-alt_text]";
const SAVE: &str = "[data-testid=media-save]";

/// The widths and the left edges (rounded) of the title's box and of the box of the added text: one of each when they line up.
const EDGES: &str = "[...new Set(['media-title', 'field-alt_text'].map(t => document.querySelector(`[data-testid=${t}]`).getBoundingClientRect()).map(r => [Math.round(r.left), Math.round(r.width), Math.round(r.height)].join()))].join(' ')";

/// The top edges (rounded) of the three buttons of the details: one when they stand on one line.
const BUTTONS: &str = "[...new Set(['media-save', 'media-download', 'media-delete'].map(t => Math.round(document.querySelector(`[data-testid=${t}]`).getBoundingClientRect().top)))].join(' ')";

async fn add(t: &Target, token: &str, field: Value) -> Result<(), String> {
    let made = t
        .call(Request::new("POST", "/fields/files").token(Some(token)).body(field))
        .await;
    match made.status {
        200 => Ok(()),
        other => Err(format!("adding a field to the files answered {other}: {}", made.text)),
    }
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let id = stored_picture(t, token, FILE).await?;
    // A needed field on a collection with items has a default, which the file gets.
    let alt = json!({"field": "alt_text", "type": "string", "schema": {"default_value": "A picture"}, "meta": {"required": true}});
    add(t, token, alt).await?;
    let approved = json!({"field": "approved", "type": "boolean"});
    add(t, token, approved).await?;
    let page = format!("/admin/files/{id}");
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.goto(&page).await?;
        a.wait(ALT).await?;
        let edges: String = a.eval(EDGES).await?;
        if edges.contains(' ') {
            return Err(format!("the title and the added field do not line up at {w} px (left,width,height): {edges}"));
        }
        let tops: String = a.eval(BUTTONS).await?;
        if tops.contains(' ') {
            return Err(format!("the buttons of the details stand on more than one line at {w} px (top): {tops}"));
        }
        // With a change to save, as an editor sees the form before saving; then as it was.
        a.click("[data-testid=field-approved]").await?;
        shot_whole(a, (w, h), &format!("library-added-fields-{w}")).await?;
        a.click("[data-testid=field-approved]").await?;
    }
    saved(a, t, token, (id, &page)).await?;
    put_back(t, token, id).await?;
    exported(t, token, id).await?;
    typed_while_saving(a, t, token, id).await?;
    // High enough at 1440 px for a whole dialog of a field every file has.
    for (w, h) in [(390, 844), (1440, 1200)] {
        a.resize(w, h).await?;
        what_stays(a, w).await?;
    }
    let relabelled = relabel_each(a, t, token).await;
    a.resize(1280, 800).await?;
    relabelled
}

/// The rows of the data model of `files` that offer Delete, by the buttons in the page (a phone hides them and has them in its menu).
const DELETES: &str = "[...document.querySelectorAll('[data-testid^=field-delete-]')].map(b => b.dataset.testid.slice(13)).sort().join()";

/// The page of `files` in the data model (issue #1447): Rename and Delete are there for the fields the project added, and neither for the
/// collection and the fields every file has. A phone has Delete in the "…" menu of the field.
async fn what_stays(a: &Admin, w: u32) -> Result<(), String> {
    a.goto("/admin/model/files").await?;
    a.wait("[data-testid=field-edit-alt_text]").await?;
    if a.count("[data-testid=rename-section]").await > 0 {
        return Err("the data model offers to rename the files".into());
    }
    let deletes: String = a.eval(DELETES).await?;
    if deletes != "alt_text,approved" {
        return Err(format!("the data model offers to delete the fields {deletes} at {w} px"));
    }
    // The last rows are those of the added fields, below the ones every file has.
    a.eval::<bool>("(document.querySelector('[data-testid=field-edit-approved]').scrollIntoView({block: 'center'}), true)").await?;
    shot(a, &format!("model-files-{w}")).await?;
    if w < 600 {
        for (field, offered) in [("title", 0), ("alt_text", 1)] {
            let list = format!("[data-testid=field-menu-list-{field}]");
            a.open_menu(&format!("[data-testid=field-menu-{field}]"), &list).await?;
            if a.count(&format!("{list} [data-testid=field-menu-delete]")).await != offered {
                return Err(format!("the menu of the field {field} is wrong about Delete"));
            }
            shot(a, &format!("model-files-menu-{field}-{w}")).await?;
            a.goto("/admin/model/files").await?;
        }
    }
    a.open_menu("[data-testid=page-menu]", "[data-testid=open-items]").await?;
    if a.count("[data-testid=delete-collection]").await > 0 {
        return Err("the data model offers to delete the files".into());
    }
    a.press("Escape").await?;
    dialogs(a, w).await
}

/// A save that empties the needed value says so at its field; with it, the title and the added value are stored and shown again.
async fn saved(a: &Admin, t: &Target, token: &str, (id, page): (i64, &str)) -> Result<(), String> {
    a.click("[data-testid=field-approved]").await?;
    a.select_all(ALT).await?;
    a.erase().await?;
    a.click(SAVE).await?;
    a.wait("[data-testid=field-alt_text-error]").await?;
    shot_whole(a, (1440, 900), "library-added-fields-missing-1440").await?;
    a.type_into(ALT, "Two colours").await?;
    a.click(SAVE).await?;
    a.wait_toast("Saved").await?;
    let held = get(t, Some(token), &format!("/files/{id}")).await;
    let values = (&held.data()["alt_text"], &held.data()["approved"]);
    if values != (&json!("Two colours"), &json!(true)) {
        return Err(format!("the API holds {values:?}"));
    }
    a.wait_until("nothing left to save", &format!("document.querySelector('{SAVE}').disabled")).await?;
    a.goto(page).await?;
    let shown = format!("(document.querySelector('{ALT}') || {{}}).value === 'Two colours'");
    a.wait_until("the saved value", &shown).await
}

/// Text typed while the save runs was not sent: it stays in the field as a change that can be saved, and is not replaced by the stored value
/// (issue #1470).
async fn typed_while_saving(a: &Admin, t: &Target, token: &str, id: i64) -> Result<(), String> {
    a.wait(ALT).await?;
    a.select_all(ALT).await?;
    a.type_keys("Blue").await?;
    let mut held = a.hold(&format!("/files/{id}")).await?;
    a.click(SAVE).await?;
    if !a.one_held(&mut held).await {
        return Err("the save sent no request".into());
    }
    a.click(ALT).await?;
    a.press("End").await?;
    a.type_keys(" and red").await?;
    a.let_go(held).await;
    a.wait_toast("Saved").await?;
    a.settled().await?;
    let shown: String = a.eval(&format!("document.querySelector('{ALT}').value")).await?;
    if shown != "Blue and red" {
        return Err(format!("after a save the field says {shown:?}, not what was typed while it ran"));
    }
    let stored = |file: &Value| file["alt_text"].as_str().unwrap_or_default().to_string();
    let first = stored(get(t, Some(token), &format!("/files/{id}")).await.data());
    if first != "Blue" {
        return Err(format!("the first save stored {first:?}"));
    }
    a.wait_until("something left to save", &format!("!document.querySelector('{SAVE}').disabled")).await?;
    a.click(SAVE).await?;
    a.wait_until("nothing left to save", &format!("document.querySelector('{SAVE}').disabled")).await?;
    match stored(get(t, Some(token), &format!("/files/{id}")).await.data()).as_str() {
        "Blue and red" => Ok(()),
        other => Err(format!("the second save stored {other:?}")),
    }
}

/// A new title is a version of the file, and putting back the version before it brings the old title and keeps the added value.
async fn put_back(t: &Target, token: &str, id: i64) -> Result<(), String> {
    let file = format!("/files/{id}");
    let before = get(t, Some(token), &file).await.data()["title"].clone();
    let title = json!({"title": "Another title"});
    let renamed = t.call(Request::new("PATCH", &file).token(Some(token)).body(title)).await;
    let versions = get(t, Some(token), &format!("{file}/revisions")).await;
    let list = versions.data();
    if (renamed.status, versions.status) != (200, 200) || list[0]["after"]["title"] != "Another title" {
        return Err(format!("the new title is not the newest version of the file: {}", versions.text));
    }
    let path = format!("{file}/revisions/{}/restore", list[1]["version"]);
    let restored = t.call(Request::new("POST", &path).token(Some(token))).await;
    let now = (&restored.data()["title"], &restored.data()["alt_text"]);
    if restored.status != 200 || now != (&before, &json!("Two colours")) {
        return Err(format!("putting a version of the file back answered {}: {}", restored.status, restored.text));
    }
    Ok(())
}

/// The export of the files has this file with its added value.
async fn exported(t: &Target, token: &str, id: i64) -> Result<(), String> {
    let path = format!("/files/export?fields=filename,alt_text&filter[id][_eq]={id}");
    let sheet = get(t, Some(token), &path).await;
    if sheet.status != 200 || sheet.text != format!("filename,alt_text\r\n{FILE},Two colours\r\n") {
        return Err(format!("the export of the files answered {}: {}", sheet.status, sheet.text));
    }
    Ok(())
}
