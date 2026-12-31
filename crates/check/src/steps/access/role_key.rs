//! The key of a role on its Details tab (issue #419): the field "Key" stands under the name, with the rule in words; the owner types a
//! key, saves it in the header and reads it back from the page and the API; a key another role holds is refused with the API's message
//! under the box; an empty box removes the key; a built-in role shows its key and cannot change it. The boxes of the tab line up and are
//! as high as each other, and pictures at 1440 px and 390 px go to `shots/review-419/`.
//!
//! The closest step is `role-uuids` (`role_uuids.rs`), which proves the same key rules through the API alone; it cannot be extended,
//! because it opens no browser. `administrators` opens the Details tab of the Administrator role in a browser of its own, but its file
//! is near the size limit and it is about that role, not the key.

use crate::driver::Admin;
use crate::must_measure::nothing;
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use headla::libs::core::ANON_ROLE;
use serde_json::json;
use std::path::Path;

crate::steps::auto_step!("role-key", 276, |c, r| {
    if c.admin.is_some() {
        let said = in_browser(c.base, c.target).await;
        r.record("role-key", said.is_ok(), said.unwrap_or_else(|e| e));
    }
});

/// The step in a browser of its own: it resizes the window, and the others that share the main browser must find it as they left it.
async fn in_browser(base: &str, t: &Target) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await.map_err(|e| format!("no browser: {e}"))?;
    let result = run(&a, t).await;
    let at = a.path().await;
    a.close().await;
    result.map_err(|e| format!("{e} (at {at})"))
}

/// The key the step gives its role, and the key of the second role it tries to take.
const KEY: &str = "ui-key-419";
const HELD: &str = "held-key-419";

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let (id, holder) = (made(t, &token, "Key reviewer").await?, made(t, &token, "Key holder").await?);
    let held = t.call(patch(&token, &holder, json!({"key": HELD}))).await;
    let result = if held.status == 200 { proofs(a, t, &token, &id).await } else { Err(format!("the second role got no key: {}", held.text)) };
    for role in [&id, &holder] {
        let _ = t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(&token))).await;
    }
    result
}

async fn proofs(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.wait("[data-testid=app-navbar]").await?;
    let dir = crate::shots::review_dir(419).await?;
    let field = empty_field(a, id, &dir).await?;
    let saved = save_and_read_back(a, t, token, id, &dir).await?;
    let taken = taken_key(a, &dir).await?;
    let cleared = cleared_key(a, t, token, id).await?;
    let fixed = built_in(a, &dir).await?;
    Ok(format!("{field}; {saved}; {taken}; {cleared}; {fixed}; pictures at 1440 px and 390 px"))
}

/// A role made through the API, by its id.
async fn made(t: &Target, token: &str, name: &str) -> Result<String, String> {
    let made = t.call(Request::new("POST", "/roles").token(Some(token)).body(json!({ "name": name }))).await;
    made.data()["id"].as_str().map(String::from).ok_or_else(|| format!("could not make the role {name}: {}", made.text))
}

fn patch(token: &str, id: &str, body: serde_json::Value) -> Request {
    Request::new("PATCH", &format!("/roles/{id}")).token(Some(token)).body(body)
}

/// Open the Details tab of the role `id`.
async fn details(a: &Admin, id: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{id}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-key-input]").await?;
    a.settled().await
}

/// What the Key box shows: its label, the rule under the box, its value, whether it is disabled, its error, `aria-invalid` and its
/// placeholder.
const FIELD: &str = "(() => { const i = document.querySelector('[data-testid=role-key-input]'); const f = i?.closest('.field'); \
    return [document.querySelector(`label[for=\"${i?.id}\"]`)?.innerText.trim() || '', f?.querySelector('.description')?.innerText.trim() || '', \
      i?.value ?? '', String(!!i?.disabled), document.querySelector('[data-testid=role-key-input-error]')?.innerText.trim() || '', \
      i?.getAttribute('aria-invalid') || '', i?.placeholder || '']; })()";

async fn field(a: &Admin) -> Result<[String; 7], String> {
    a.eval(FIELD).await
}

/// The Key box of a role with no key: its own label, the rule in words, empty, between the name and the description, reached with Tab.
async fn empty_field(a: &Admin, id: &str, dir: &Path) -> Result<String, String> {
    details(a, id).await?;
    let [label, help, value, disabled, _, _, placeholder] = field(a).await?;
    if label != "Key" || !rule(&help) || !help.contains("Scripts find") || !value.is_empty() || disabled != "false" || placeholder != "No key" {
        return Err(format!("the Key box reads label {label:?}, help {help:?}, value {value:?}, disabled {disabled}, placeholder {placeholder:?}"));
    }
    a.click("[data-testid=role-name-input]").await?;
    a.press("Tab").await?;
    if a.focused().await != "role-key-input" {
        return Err(format!("Tab from the name goes to {:?}, not the key", a.focused().await));
    }
    shoot(a, dir, "role-key-empty").await?;
    Ok("the Key box stands under the name with its label and its rule in words, and Tab reaches it".into())
}

/// The rule of a key in words, as plain English with no bare symbols (review of #239): which characters, that it starts with a
/// letter, and that no other role may use it.
pub(super) fn rule(help: &str) -> bool {
    let help = help.to_lowercase();
    let words = ["lower-case letters", "digits", "hyphens and underscores", "start with a letter", "no other role may use it"];
    words.iter().all(|w| help.contains(w)) && !help.contains(" - ") && !help.contains(" _")
}

/// Type a key, save it in the header, and read it back from a fresh page and from the API.
async fn save_and_read_back(a: &Admin, t: &Target, token: &str, id: &str, dir: &Path) -> Result<String, String> {
    a.type_into("[data-testid=role-key-input]", KEY).await?;
    a.click("[data-testid=role-details-save]").await?;
    a.wait_toast("Role saved").await?;
    details(a, id).await?;
    let [_, _, value, _, _, _, _] = field(a).await?;
    let found = t.call(Request::new("GET", &format!("/roles/{KEY}")).token(Some(token))).await;
    if value != KEY || found.data()["id"] != id {
        return Err(format!("after the save the box reads {value:?} and the API finds {}", found.text));
    }
    shoot(a, dir, "role-key-saved").await?;
    Ok(format!("the key {KEY} was saved, reads back on a fresh page, and finds the role through the API"))
}

/// A key another role holds: the API's message under the box, the box marked, and the message gone once the key is typed again.
async fn taken_key(a: &Admin, dir: &Path) -> Result<String, String> {
    a.set_value("[data-testid=role-key-input]", HELD).await?;
    a.click("[data-testid=role-details-save]").await?;
    a.wait("[data-testid=role-key-input-error]").await?;
    let [_, _, _, _, error, invalid, _] = field(a).await?;
    let said = format!("The key \"{HELD}\" is already used by another role.");
    if error != said || invalid != "true" {
        return Err(format!("a taken key says {error:?} (aria-invalid {invalid:?}), not the API's {said:?}"));
    }
    shoot(a, dir, "role-key-taken").await?;
    a.type_into("[data-testid=role-key-input]", "-2").await?;
    if a.count("[data-testid=role-key-input-error]").await > 0 {
        return Err("the message about the taken key stays after the key is changed".into());
    }
    Ok("a taken key shows the API's message under the box, and the message goes once the key changes".into())
}

/// An empty box removes the key.
async fn cleared_key(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    a.set_value("[data-testid=role-key-input]", "").await?;
    a.click("[data-testid=role-details-save]").await?;
    a.wait_toast("Role saved").await?;
    let role = t.call(Request::new("GET", &format!("/roles/{id}")).token(Some(token))).await;
    details(a, id).await?;
    let [_, _, value, _, _, _, _] = field(a).await?;
    if !role.data()["key"].is_null() || !value.is_empty() {
        return Err(format!("after clearing, the API says {} and the box reads {value:?}", role.text));
    }
    Ok("an empty box removes the key".into())
}

/// A built-in role has nothing to change on its Details tab (review of #239): its name and description as text, no key and no
/// rule for typing one, and no box (issue #495: nothing greyed out).
async fn built_in(a: &Admin, dir: &Path) -> Result<String, String> {
    a.goto(&format!("/admin/roles/{ANON_ROLE}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-name-read]").await?;
    a.settled().await?;
    let name = a.text("[data-testid=role-name-read]").await?;
    let keys = a.count("[data-testid=role-key-read], [data-testid=role-details] .key-rule").await;
    let boxes = a.count("[data-testid=role-details] input, [data-testid=role-details] textarea").await;
    if name != "Anonymous" || keys != 0 || boxes != 0 {
        return Err(format!("the built-in role reads {name:?} with {keys} key parts and {boxes} boxes"));
    }
    shoot(a, dir, "role-key-built-in").await?;
    Ok("a built-in role shows its name and description, no key to change".into())
}

/// The boxes of the Details tab start at one left edge, are as wide and as high as each other, and their labels start where they do;
/// each sentence of help stands on one line of its own (review round 1: no lone word on a second line). A built-in role has no box: its name
/// as text is what is measured, and a page with neither fails (issue #1245).
pub(crate) const LOOK: &str = concat!("(() => { const out = []; const boxes = [...document.querySelectorAll('[data-testid=role-details] .field input')]; \
    if (!boxes.length) { const n = document.querySelector('[data-testid=role-details-read]') && document.querySelector('[data-testid=role-name-read]'); \
      return n && n.getBoundingClientRect().width > 0 ? [] : ['", nothing!("the role details check", "box or name on the Details tab"), "']; } \
    if (boxes.length < 3) return [`${boxes.length} boxes on the Details tab`]; const r = boxes.map(b => b.getBoundingClientRect()); \
    r.forEach((x, n) => { const id = boxes[n].dataset.testid; \
      if (Math.abs(x.left - r[0].left) > 1 || Math.abs(x.width - r[0].width) > 1) out.push(`${id} starts at ${x.left} and is ${x.width} wide`); \
      if (Math.abs(x.height - r[0].height) > 1) out.push(`${id} is ${x.height} px high, the name ${r[0].height}`); \
      if (innerWidth <= 600 && x.height < 44) out.push(`${id} is ${x.height} px high on a phone, under 44`); \
      const l = boxes[n].closest('.field').querySelector('.label, .description, .error-text'); \
      if (l && Math.abs(l.getBoundingClientRect().left - x.left) > 1) out.push(`the words of ${id} do not start at its box`); \
      const d = boxes[n].closest('.field').querySelector('.description'); if (d) { const lines = d.innerText.trim().split('\\n').length; \
        if (d.getBoundingClientRect().height > lines * parseFloat(getComputedStyle(d).lineHeight) + 1) out.push(`a sentence of help of ${id} wraps`); } }); \
    return out; })()");

/// Measure the tab and take its picture, light, at 1440 px and 390 px.
async fn shoot(a: &Admin, dir: &Path, name: &str) -> Result<(), String> {
    measured::light_shots(a, dir, name, LOOK).await?;
    a.resize(1440, 900).await
}
