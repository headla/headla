//! "Allowed addresses" on the Two-factor tab of a role (issue #1370): the owner adds two networks, saves, reads them back from a fresh
//! page and the API (in their normal form), a refused entry is said with the server's reason under the input and changes nothing, and
//! clearing the list saves an empty one. The public and the signed-in role show no block. The block lines up with the switch above it,
//! nothing is cut off, and the buttons are 44 px high on a phone; pictures at 1440, 390 and 360 px go to `shots/review-1517/`. What stays
//! of a list when its tab is left, and the refusals of a whole list (issue #1517), are in `role_addresses_kept.rs`.
//!
//! The closest step is `role-address-list` (`address_list.rs`), which proves the same list through the API alone; it cannot be extended,
//! because it opens no browser. `role-admin-switch` drives the page of another setting of a role and is near the size limit.

use super::role_addresses_kept;
use crate::driver::Admin;
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use headla::libs::core::access::{ANON_ROLE, AUTHENTICATED_ROLE};
use serde_json::json;
use std::path::Path;

crate::steps::auto_step!("role-addresses-page", 287, |c, r| {
    if c.admin.is_some() {
        let said = alone(c.base, c.target).await;
        r.record("role-addresses-page", said.is_ok(), said.unwrap_or_else(|e| e));
    }
});

const SIZES: [(u32, u32); 3] = [(1440, 900), (390, 844), (360, 800)];
const HELP: &str = "Empty: from anywhere. Members of this role are refused from every other address, in the admin and in the API.";
/// The help line of a list with networks in it.
const HELP_ONLY: &str = "Members of this role are let in only from these addresses, in the admin and in the API.";
pub(super) const INPUT: &str = "[data-testid=role-addresses-input-input]";

/// The step with a browser and a role of its own: it resizes the window, so the others that share the main browser find it as they left
/// it, and the role is deleted whatever the proofs say.
async fn alone(base: &str, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let body = json!({"name": "Address page"});
    let made = t.call(Request::new("POST", "/roles").token(Some(&token)).body(body)).await;
    let Some(id) = made.data()["id"].as_str().map(String::from) else {
        return Err(format!("no role: {}", made.text));
    };
    let result = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(a) => {
            let said = proofs(&a, t, &token, &id).await;
            let at = a.path().await;
            a.close().await;
            said.map_err(|e| format!("{e} (at {at})"))
        }
        Err(e) => Err(format!("no browser: {e}")),
    };
    let _ = t.call(Request::new("DELETE", &format!("/roles/{id}")).token(Some(&token))).await;
    result
}

async fn proofs(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    let dir = crate::shots::review_dir(1517).await?;
    a.goto("/admin/roles").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.wait("[data-testid^=role-row-]").await?;
    let empty = open_empty(a, id, &dir).await?;
    let saved = add_and_save(a, t, token, id, &dir).await?;
    let kept = role_addresses_kept::proofs(a, t, token, id).await?;
    let refused = refused_entry(a, t, token, id, &dir).await?;
    let cleared = clear(a, t, token, id).await?;
    let hidden = not_for_public_roles(a).await?;
    Ok(format!("{empty}; {saved}; {kept}; {refused}; {cleared}; {hidden}; pictures at 1440, 390 and 360 px"))
}

/// Open the Two-factor tab of the role `id`, where the block stands.
pub(super) async fn open(a: &Admin, id: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{id}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-two-factor]").await?;
    a.wait("[data-testid=role-addresses]").await?;
    a.settled().await
}

/// The chips of the list, the help line, the error and whether Save is on.
const READ: &str = "(() => { const b = document.querySelector('[data-testid=role-addresses]'); \
    return [[...b.querySelectorAll('.chip')].map(c => c.innerText.trim()).join('|'), b.querySelector('.description')?.innerText.trim() || '', \
      b.querySelector('[data-testid=role-addresses-error]')?.innerText.trim() || '', String(!b.querySelector('[data-testid=role-addresses-save]').disabled), \
      b.querySelector('.label')?.innerText.trim() || '']; })()";

pub(super) async fn read(a: &Admin) -> Result<[String; 5], String> {
    a.eval(READ).await
}

/// A role with no list: the label, the help in words, no chip, Save off.
async fn open_empty(a: &Admin, id: &str, dir: &Path) -> Result<String, String> {
    open(a, id).await?;
    let [chips, help, error, save, label] = read(a).await?;
    let cancel = a.count("[data-testid=role-addresses-cancel]").await;
    if cancel > 0 {
        return Err("Cancel stands beside a list with nothing to cancel".into());
    }
    if label != "Allowed addresses" || help != HELP || !chips.is_empty() || !error.is_empty() || save != "false" {
        return Err(format!("the empty block reads label {label:?}, help {help:?}, chips {chips:?}, error {error:?}, save on {save}"));
    }
    shoot(a, dir, "role-addresses-empty").await?;
    Ok("a role with no list shows the label and the help, and Save is off".into())
}

/// Type `entry` into the box and press Enter, which makes a chip.
pub(super) async fn add(a: &Admin, entry: &str) -> Result<(), String> {
    a.click(INPUT).await?;
    a.type_keys(entry).await?;
    a.press("Enter").await
}

/// Wait until the save ended and the role was read again: the chips are `chips`, the list in its normal form, and Save is off and no longer
/// busy.
pub(super) async fn saved(a: &Admin, chips: &str) -> Result<(), String> {
    let js = format!(
        "(() => {{ const b = document.querySelector('[data-testid=role-addresses-save]'); \
         return b?.disabled === true && b.getAttribute('aria-busy') === 'false' && {READ}[0] === {chips:?}; }})()"
    );
    a.wait_until("the save to end with the saved chips", &js).await
}

pub(super) async fn api_list(t: &Target, token: &str, id: &str) -> Result<serde_json::Value, String> {
    let got = t.call(Request::new("GET", &format!("/roles/{id}")).token(Some(token))).await;
    Ok(got.data()["ip_allow"].clone())
}

/// Two networks, the first saved with one click while it is still typed text, read back from a fresh page and the API in their normal form.
async fn add_and_save(a: &Admin, t: &Target, token: &str, id: &str, dir: &Path) -> Result<String, String> {
    a.click(INPUT).await?;
    a.type_keys("203.0.113.9/24").await?;
    a.wait("[data-testid=role-addresses-save]:not(:disabled)").await.map_err(|e| format!("Save is off beside a typed network: {e}"))?;
    a.click("[data-testid=role-addresses-save]").await?;
    saved(a, "203.0.113.0/24").await?;
    add(a, "198.51.100.7").await?;
    a.click("[data-testid=role-addresses-save]").await?;
    saved(a, "203.0.113.0/24|198.51.100.7/32").await?;
    shoot(a, dir, "role-addresses-saved").await?;
    open(a, id).await?;
    let [chips, help, ..] = read(a).await?;
    let api = api_list(t, token, id).await?;
    if chips != "203.0.113.0/24|198.51.100.7/32" || help != HELP_ONLY || api != json!(["203.0.113.0/24", "198.51.100.7/32"]) {
        return Err(format!("after the save the page reads {chips:?} with the help {help:?} and the API {api}"));
    }
    a.click("[data-testid=role-addresses] .chip").await?;
    a.wait_until("the text field to have the focus after a click on a chip", &format!("document.activeElement?.matches('{INPUT}') === true")).await?;
    Ok("two networks were saved, and a fresh page and the API read them in their normal form".into())
}

/// The words a screen reader reads with the input (`aria-describedby`).
const DESCRIBED: &str = "(document.querySelector('[data-testid=role-addresses-input-input]').getAttribute('aria-describedby') || '').split(' ') \
    .map(id => document.getElementById(id)?.innerText.trim() || `(no ${id})`).join(' ')";

/// An entry the server refuses: its reason under the input, the list unsaved, and the reason gone once the entry is taken out.
async fn refused_entry(a: &Admin, t: &Target, token: &str, id: &str, dir: &Path) -> Result<String, String> {
    add(a, "the office").await?;
    a.click("[data-testid=role-addresses-save]").await?;
    a.wait("[data-testid=role-addresses-error]").await?;
    let [chips, _, error, ..] = read(a).await?;
    let api = api_list(t, token, id).await?;
    if !error.contains("\"the office\"") || !chips.ends_with("the office") || api != json!(["203.0.113.0/24", "198.51.100.7/32"]) {
        return Err(format!("a refused entry says {error:?} with chips {chips:?}; the API holds {api}"));
    }
    let described: String = a.eval(DESCRIBED).await?;
    if described != format!("{HELP_ONLY} {error}") {
        return Err(format!("the refused input is described by {described:?}"));
    }
    const WRONG: &str = "[...document.querySelectorAll('[data-testid=role-addresses] .chip.invalid')].map(c => c.innerText.trim()).join('|')";
    let wrong: String = a.eval(WRONG).await?;
    if wrong != "the office" {
        return Err(format!("the chips marked as refused are {wrong:?}"));
    }
    shoot(a, dir, "role-addresses-refused").await?;
    a.click("[data-testid=role-addresses-input-remove-2]").await?;
    let [chips, _, error, ..] = read(a).await?;
    if !error.is_empty() || chips != "203.0.113.0/24|198.51.100.7/32" {
        return Err(format!("after the entry went the box reads {chips:?} with the error {error:?}"));
    }
    Ok("a refused entry shows the server's reason under the input and saves nothing".into())
}

/// Take both chips out and save: the list is empty on a fresh page and in the API.
async fn clear(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    for left in [1, 0] {
        a.click(&format!("[data-testid=role-addresses-input-remove-{left}]")).await?;
        let count = format!("document.querySelectorAll('[data-testid=role-addresses] .chip').length === {left}");
        a.wait_until("the chip to go", &count).await?;
    }
    a.wait("[data-testid=role-addresses-save]:not(:disabled)").await?;
    a.click("[data-testid=role-addresses-save]").await?;
    saved(a, "").await?;
    open(a, id).await?;
    let [chips, ..] = read(a).await?;
    let api = api_list(t, token, id).await?;
    if !chips.is_empty() || api != json!([]) {
        return Err(format!("after clearing the page reads {chips:?} and the API {api}"));
    }
    Ok("clearing the list saved an empty one".into())
}

/// The public role and the signed-in role have no block: a limit there would be a limit on the whole server.
async fn not_for_public_roles(a: &Admin) -> Result<String, String> {
    for role in [ANON_ROLE, AUTHENTICATED_ROLE] {
        a.goto(&format!("/admin/roles/{role}")).await?;
        a.wait("[data-testid=role-page]").await?;
        a.click("[data-testid=tab-two-factor]").await?;
        a.wait("[data-testid=role-two-factor]").await?;
        a.settled().await?;
        if a.count("[data-testid=role-addresses]").await > 0 {
            return Err(format!("the role {role} shows the allowed addresses"));
        }
    }
    Ok("the public and the signed-in role show no block".into())
}

/// The block starts at the left edge of the switch above it, nothing is cut off, no chip or button wraps, Cancel and Save are as high as
/// each other (44 px on a phone), the box has no empty line under its chips, the help and the reason are as large as the text above and
/// stand clear of what is over them, and the page does not scroll sideways.
const LOOK: &str = "(() => { const out = []; const b = document.querySelector('[data-testid=role-addresses]'); if (!b) return ['no block']; \
    const sw = document.querySelector('[data-testid=role-require-2fa]'); \
    if (sw && Math.abs(sw.getBoundingClientRect().left - b.getBoundingClientRect().left) > 1) out.push('the block does not start under the switch'); \
    b.querySelectorAll('.label, .description, .error-text, button').forEach(e => { if (e.scrollWidth > e.clientWidth + 1) out.push(`${e.innerText} is cut off`); }); \
    const box = b.querySelector('.tags-box').getBoundingClientRect(); b.querySelectorAll('.chip').forEach(c => { const r = c.getBoundingClientRect(); if (r.right > box.right + 1 || r.left < box.left - 1) out.push(`${c.innerText} sticks out of the box`); }); \
    const R = e => e.getBoundingClientRect(), last = [...b.querySelectorAll('.chip')].pop(), help = b.querySelector('.description'), why = b.querySelector('.error-text'); \
    if (last && box.bottom - R(last).bottom > 20) out.push(`the box ends ${Math.round(box.bottom - R(last).bottom)} px under its last chip`); \
    const lines = [...new Set([...b.querySelectorAll('.chip')].map(c => Math.round(R(c).top)))]; \
    if (innerWidth <= 600 && lines.some((y, i) => i && y - lines[i - 1] < 44)) out.push('the buttons of two lines of chips overlap'); \
    if (R(help).top - box.bottom < 6) out.push('the help is tight under the box'); \
    if (why && R(why).top - R(help).bottom < 6) out.push('the reason is tight under the help'); \
    [help, why].forEach(e => { if (e && parseFloat(getComputedStyle(e).fontSize) < 14) out.push(`${e.innerText} is under 14 px`); }); \
    const btns = [...b.querySelectorAll('button.btn')].map(e => e.getBoundingClientRect()); \
    if (btns.length === 2 && Math.abs(btns[0].height - btns[1].height) > 1) out.push('Cancel and Save differ in height'); \
    if (innerWidth <= 600 && btns.some(r => r.height < 44)) out.push('a button is under 44 px high on a phone'); \
    if (document.documentElement.scrollWidth > innerWidth) out.push('the page scrolls sideways'); \
    return out; })()";

async fn shoot(a: &Admin, dir: &Path, name: &str) -> Result<(), String> {
    measured::light_shots_at(a, dir, name, LOOK, &SIZES).await?;
    a.resize(1440, 900).await
}
