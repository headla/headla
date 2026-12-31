//! Issue #2026: the Activity entry of an uploaded file names the person (no id), files `storage` and `checksum` under "Filled in
//! automatically", and its button says "Open in Files" and leads to the file's details. The closest step is `details` (`details.rs`), which
//! reads the entry of an article; it cannot be extended (256 lines, and the entry here is made by an upload).

use crate::steps::prelude::*;
use headla::libs::core::files::multipart;

crate::steps::auto_step!("activity-file-entry", 407, |c, r| {
    if let (Some(admin), Ok(token)) = (c.admin, c.target.admin_token().await) {
        let (kind, body) = multipart("Activity picture.png", &headla_testkit::pictures::striped());
        let made = c.target.call(Request::new("POST", "/files").token(Some(&token)).raw(kind, body)).await;
        let Some(id) = made.data()["id"].as_i64() else {
            return r.record("activity-file-entry", false, format!("the upload failed: {}", made.text));
        };
        let seen = read(admin, id).await;
        let gone = Request::new("DELETE", &format!("/files/{id}")).token(Some(&token));
        c.target.call(gone).await;
        match seen {
            Ok(d) => r.record("activity-file-entry", true, d),
            Err(e) => r.record("activity-file-entry", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// The text of the first element that matches `sel` ("" when there is none).
fn text(sel: &str) -> String {
    format!("(document.querySelector({sel:?})?.innerText || '').trim()")
}

/// The row of the upload of file `id`: its Collection cell says "Files" and its Item cell the id.
fn row(id: i64) -> String {
    format!(
        "[...document.querySelectorAll('[data-testid=activity-row]')].find(r => r.querySelector('[id$=\"-c-collection\"]')?.innerText.trim() === 'Files' && \
         r.querySelector('[id$=\"-c-item\"]')?.innerText.trim() === '{id}')?.dataset.id || ''"
    )
}

/// Open the entry of the upload and read its panel at this width: no id of a person, the two server fields filed away, a shot for review.
async fn panel(a: &Admin, id: i64, size: (u32, u32)) -> Result<(), String> {
    a.resize(size.0, size.1).await?;
    a.goto("/admin/activity").await?;
    a.wait_until("the upload in the list", &format!("{} !== ''", row(id))).await?;
    let entry: String = a.eval(&row(id)).await?;
    a.click(&format!("[data-testid=activity-row][data-id=\"{entry}\"]")).await?;
    a.wait("[data-testid=aside-changes]").await?;
    a.settled().await?;
    let who: String = a.eval(&text("[data-testid=change-after-uploaded_by] .change-value")).await?;
    let uuid: bool = a.eval("/[0-9a-f]{8}-[0-9a-f]{4}-/.test(document.querySelector('[data-testid=app-aside]').innerText)").await?;
    if who.is_empty() || uuid {
        return Err(format!("at {} px the panel names the uploader {who:?} or shows an id of a person", size.0));
    }
    let filed: i64 = a.eval("['storage', 'checksum'].filter(f => document.querySelector('[data-testid=system-fields] [data-testid=change-after-' + f + ']') && !document.querySelector('[data-testid=aside-changes] > * > [data-testid=change-after-' + f + ']')).length").await?;
    if filed != 2 {
        return Err(format!("at {} px only {filed} of Storage and Checksum are filed under Filled in automatically", size.0));
    }
    if let Some(file) = crate::env::review_shot(&format!("activity-file-{}", size.0)) {
        a.screenshot(&file).await?;
    }
    Ok(())
}

async fn read(a: &Admin, id: i64) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    for size in [(390, 844), (1440, 900)] {
        panel(a, id, size).await?;
    }
    let button: String = a.eval(&text("[data-testid=aside-open]")).await?;
    if button != "Open in Files" {
        return Err(format!("the button of a file says {button:?}, wanted \"Open in Files\""));
    }
    a.click("[data-testid=aside-open]").await?;
    a.wait_until("the file's details", &format!("location.pathname === '/admin/files/{id}' && !!document.querySelector('[data-testid=media-details]')")).await?;
    a.resize(1280, 800).await?;
    Ok("the entry of an uploaded file names the uploader, files Storage and Checksum away, and Open in Files shows the file's details".into())
}
