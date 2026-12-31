//! Issue #26 in the browser: on the page of an item the right panel lists its versions; a version opens side by side with the item now, with the
//! differences marked in words, and "Restore this version" (after the question) puts it back and the form shows it; "Save as draft" leaves the
//! item as it is and shows the notice of the draft, which Publish makes live; the schedule form asks for a time. The article is removed again.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("versions-ui", 399)];

const TITLE: &str = "[data-testid=field-title]";
const HELD: &str = "(document.querySelector('[data-testid=field-title]')?.value ?? '')";

/// The page of the item, with its right panel open.
async fn open(a: &Admin, id: i64) -> Result<(), String> {
    a.goto(&format!("/admin/content/articles/{id}")).await?;
    a.wait_until("the title", &format!("{HELD} !== ''")).await?;
    let shown: bool = a
        .eval("!!document.querySelector('[data-testid=aside-versions]')")
        .await?;
    if !shown {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=aside-versions]").await
}

/// A version opens beside the item now, marks the difference, and putting it back changes the item and the form.
async fn compare_and_restore(
    a: &Admin,
    t: &Target,
    token: &str,
    id: i64,
) -> Result<String, String> {
    open(a, id).await?;
    a.click("[data-testid=version-1]").await?;
    a.wait("[data-testid=compare-table]").await?;
    let marked: usize = a
        .eval("document.querySelectorAll('[data-testid=compare-table] tr.changed').length")
        .await?;
    let words = a.text("[data-testid=compare-table]").await?;
    if marked == 0
        || !words.contains("Versions UI one")
        || !words.contains("Versions UI three")
        || !words.contains("Differs")
    {
        return Err(format!(
            "the comparison did not show the difference: {marked} rows marked, {words:?}"
        ));
    }
    // The versions are read again after the restore, and are now too much for one answer (issue #1723).
    a.refuse_long_lists("/revisions?", 2).await?;
    a.click("[data-testid=restore-version]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_toast("restored").await?;
    a.wait_until(
        "the form shows the version",
        &format!("{HELD} === 'Versions UI one'"),
    )
    .await?;
    a.wait_until(
        "all four versions, read in parts",
        "document.querySelectorAll('[data-testid=versions-list] li').length === 4",
    )
    .await?;
    a.answer_long_lists().await?;
    let held = t.data(token,
        "GET",
        &format!("/items/articles/{id}?fields=title"),
        Value::Null,
    )
    .await;
    if held["title"] != "Versions UI one" {
        return Err(format!("the API holds {held}"));
    }
    Ok("a version opened beside the item now with the difference marked in words, and Restore put it back (the form and the API show it); versions that are too much for one answer are all listed".into())
}

/// Save as draft leaves the item alone and shows the notice; Publish makes the draft live.
async fn draft(a: &Admin, t: &Target, token: &str, id: i64) -> Result<String, String> {
    open(a, id).await?;
    // The click of `type_into` lands in the middle of the title, which is now a narrower box (issue #495), so the words are put at the end.
    a.eval::<bool>(&format!("(() => {{ const e = document.querySelector('{TITLE}'); e.value += ' draft'; e.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }})()")).await?;
    let menu = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-draft]").await?;
    a.wait_toast("Draft saved").await?;
    a.wait("[data-testid=draft-notice]").await?;
    let live = t.data(token,
        "GET",
        &format!("/items/articles/{id}?fields=title"),
        Value::Null,
    )
    .await;
    if live["title"] != "Versions UI one" {
        return Err(format!("the draft changed the item: {live}"));
    }
    a.click("[data-testid=draft-publish]").await?;
    a.wait_toast("Draft published").await?;
    if let Err(e) = a
        .wait_until(
            "the form shows the draft",
            &format!("{HELD} === 'Versions UI one draft'"),
        )
        .await
    {
        let seen: String = a
            .eval("(() => { const e = document.querySelector('[data-testid=field-title]'); return JSON.stringify({ title: e ? [e.tagName, e.value, e.disabled] : null, main: document.querySelector('.item-main')?.innerText.slice(0, 120) ?? null, alert: document.querySelector('.alert')?.innerText ?? null, loader: !!document.querySelector('.loader') }); })()")
            .await
            .unwrap_or_default();
        return Err(format!("{e}; the form: {seen}"));
    }
    let live = t.data(token,
        "GET",
        &format!("/items/articles/{id}?fields=title"),
        Value::Null,
    )
    .await;
    if live["title"] != "Versions UI one draft" {
        return Err(format!("publishing left the title {live}"));
    }
    Ok(format!(
        "Save as draft left the item as it was and showed the notice; Publish made the draft live{}",
        crate::driver::noted(&[menu])
    ))
}

/// The schedule form asks for a time before it sets anything.
async fn schedule(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=schedule-set]").await?;
    a.wait("[data-testid=schedule-error]").await?;
    let said = a.text("[data-testid=schedule-error]").await?;
    if !said.contains("day and a time") {
        return Err(format!("the schedule form said {said:?}"));
    }
    Ok("the schedule form asked for a day and a time".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let made = t.data(&token,
        "POST",
        "/items/articles",
        json!({"title": "Versions UI one", "slug": "self-test-versions-ui", "status": "draft"}),
    )
    .await;
    let id = made["id"].as_i64().ok_or("the article could not be made")?;
    t.data(&token,
        "PATCH",
        &format!("/items/articles/{id}"),
        json!({"title": "Versions UI two"}),
    )
    .await;
    t.data(&token,
        "PATCH",
        &format!("/items/articles/{id}"),
        json!({"title": "Versions UI three"}),
    )
    .await;
    let steps = async {
        let one = compare_and_restore(a, t, &token, id).await?;
        let two = draft(a, t, &token, id).await?;
        let three = schedule(a).await?;
        Ok::<String, String>(format!("{one}; {two}; {three}"))
    }
    .await;
    t.data(&token,
        "DELETE",
        &format!("/items/articles/{id}"),
        Value::Null,
    )
    .await;
    steps
}

pub(crate) async fn versions(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("versions-ui", true, d),
        Err(e) => r.record("versions-ui", false, format!("{e} (at {})", a.path().await)),
    }
}
