//! Issue #1699: a relation field links a file and never makes one, so the form of an item whose one-to-one goes to the files offers no "Create new".
//! The closest step, `one-to-one` (`steps/model/one_to_one.rs`), makes the linked item in its form; it cannot be extended, because its members and
//! profiles are linked to each other in turn by every part of it, and it has no file.

use super::library::shot;
use super::open_file::stored_picture;
use crate::clean;
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("link-to-file", 398, |c, r| {
    if let Some(admin) = c.admin {
        let fails = clean::as_admin(c.target, NAMES, async |token| run(admin, c.target, token).await).await;
        r.record_fails("link-to-file", &fails, "a one-to-one to the files offers the files to choose from and no new one, at 390 and 1440 px, and saves the chosen one; the API refuses a new file at the relation field and makes none");
    }
});

const COLLECTION: &str = "selftest_covers";
const FILE: &str = "selftest-link-to-file.png";
const NAMES: clean::Names<'static> = clean::Names {
    collections: &[COLLECTION],
    files: &[FILE],
    ..clean::Names::NONE
};

/// The names of the buttons under the box of the linked file.
const BUTTONS: &str = "[...document.querySelectorAll('[data-testid=field-cover-linked] .linked-actions button')].map(b => b.dataset.testid).join(' ')";

/// The room under the box of the linked file, in pixels: 0 when there is no button to draw there.
const ROOM_BELOW: &str = "(e => Math.round(e.getBoundingClientRect().bottom - e.firstElementChild.getBoundingClientRect().bottom))(document.querySelector('[data-testid=field-cover-linked]'))";

/// Send `body` as the administrator; an answer that is not the wanted `status` is a failure.
async fn send(t: &Target, token: &str, (method, path): (&'static str, &str), body: Value, status: u16) -> Result<Value, String> {
    let answer = t.call(Request::new(method, path).token(Some(token)).body(body)).await;
    if answer.status != status {
        return Err(format!("{method} {path} answered {}: {}", answer.status, answer.text));
    }
    Ok(answer.body.unwrap_or_default())
}

/// A new file through the relation field is refused there, and the item keeps no cover.
async fn refused(t: &Target, token: &str, item: &str) -> Result<(), String> {
    let new = json!({"cover": {"filename": "never.png"}});
    let said = send(t, token, ("PATCH", item), new, 400).await?;
    match said["errors"][0]["field"].as_str() {
        Some("cover") => Ok(()),
        _ => Err(format!("a new file through the field cover was refused with {said}")),
    }
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let id = stored_picture(t, token, FILE).await?;
    let made = json!({"collection": COLLECTION, "meta": {"id_type": "number"}, "fields": [{"field": "title", "type": "string"}]});
    send(t, token, ("POST", "/collections"), made, 200).await?;
    let link = json!({"kind": "o2o", "collection": COLLECTION, "related": "files", "field": "cover"});
    send(t, token, ("POST", "/relations"), link, 200).await?;
    send(t, token, ("POST", &format!("/items/{COLLECTION}")), json!({"title": "Spring"}), 200).await?;
    let item = format!("/items/{COLLECTION}/1");
    refused(t, token, &item).await?;
    let page = format!("/admin/content/{COLLECTION}/1");
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.goto(&page).await?;
        a.wait("[data-testid=field-cover]").await?;
        let offered: String = a.eval(BUTTONS).await?;
        if !offered.is_empty() {
            return Err(format!("at {w} px a field with no file offers {offered:?}"));
        }
        let below: i32 = a.eval(ROOM_BELOW).await?;
        if below != 0 {
            return Err(format!("at {w} px a field with no file leaves {below} px of empty room under its box"));
        }
        shot(a, &format!("link-to-file-empty-{w}")).await?;
    }
    a.choose("[data-testid=field-cover]", &id.to_string()).await?;
    a.click("[data-testid=save]").await?;
    a.wait_toast("saved").await?;
    let kept = t.data(token, "GET", &format!("{item}?fields=cover.filename"), Value::Null).await;
    if kept != json!({"cover": {"filename": FILE}}) {
        return Err(format!("the chosen file was saved as {kept}"));
    }
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.goto(&page).await?;
        a.wait("[data-testid=field-cover-open]").await?;
        let offered: String = a.eval(BUTTONS).await?;
        if offered != "field-cover-open field-cover-unlink" {
            return Err(format!("at {w} px a field with a file offers {offered:?}"));
        }
        shot(a, &format!("link-to-file-chosen-{w}")).await?;
    }
    a.resize(1280, 800).await
}
