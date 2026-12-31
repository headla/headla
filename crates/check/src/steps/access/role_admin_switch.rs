//! "May use the admin" on the Details tab of a role (issue #1252): the owner turns the switch off and saves it, a member of the role who
//! signs in to the admin reads why they are refused (and still has the API), turns it on and the member gets in. A session that is
//! refused when the page is loaded again and a provider's `sign_in_error=no_admin` say the same sentence (what the sign-in page says is
//! checked in `role_admin_switch_sign_in.rs`). The Administrator and the anonymous role show no switch, and a person who may only read
//! roles reads its value and its help line (issue #1334). Pictures at 1440, 390 and 360 px go to `shots/review-1334/`.
//!
//! The closest step is `role-key` (`role_key.rs`), which saves the other field of the same tab through the same header buttons; it
//! cannot be extended: its file is about the key and near the size limit, and it has no second browser for a member's sign-in.

use super::role_admin_switch_sign_in::{provider_refusals, refused_sign_in, renewal_refused, renewal_refused_beside_an_address};
use crate::driver::Admin;
use crate::steps::auth::accounts::{make_user, PASSWORD};
use crate::steps::ui::faults::measured;
use crate::steps::users::language;
use crate::target::{Request, Target};
use headla::libs::core::access::{ANON_ROLE, AUTHENTICATED_ROLE};
use headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;
use serde_json::json;
use std::path::Path;

crate::steps::auto_step!("role-admin-switch", 285, |c, r| {
    if c.admin.is_some() {
        let said = in_browsers(c.base, c.target).await;
        r.record("role-admin-switch", said.is_ok(), said.unwrap_or_else(|e| e));
    }
});

pub(super) const MEMBER: &str = "panel-switch-1252@example.com";
/// The widths of the pictures and their measures (360 px: the narrowest phone).
pub(super) const SIZES: [(u32, u32); 3] = [(1440, 900), (390, 844), (360, 800)];
const HELP: &str = "Without it, members can still use the API.";
/// The help under the plain value: it has no switch to speak of, so it reads the same under "Yes" and under "No".
const READER_HELP: &str = "Says whether members may sign in to the admin. They can use the API either way.";

/// The step in two browsers of its own (the owner's and the member's): it resizes the windows, and the others that share the main
/// browser must find it as they left it.
async fn in_browsers(base: &str, t: &Target) -> Result<String, String> {
    let owner = Admin::open_sized(base, 1440, 900, false).await.map_err(|e| format!("no browser: {e}"))?;
    let member = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(m) => m,
        Err(e) => {
            owner.close().await;
            return Err(format!("no second browser: {e}"));
        }
    };
    let result = run(&owner, &member, t).await;
    let at = (owner.path().await, member.path().await);
    owner.close().await;
    member.close().await;
    result.map_err(|e| format!("{e} (at {at:?})"))
}

async fn run(owner: &Admin, member: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let made = t.call(Request::new("POST", "/roles").token(Some(&token)).body(json!({"name": "Panel switch"}))).await;
    let role = made.data()["id"].as_str().map(String::from).ok_or_else(|| format!("no role: {}", made.text))?;
    let user = make_user(t, &token, MEMBER, &[&role]).await;
    let result = match &user {
        Ok(_) => proofs(owner, member, t, &token, &role).await,
        Err(e) => Err(e.clone()),
    };
    if let Ok(id) = user {
        let _ = t.call(Request::new("DELETE", &format!("/users/{id}")).token(Some(&token))).await;
    }
    let _ = t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(&token))).await;
    result
}

async fn proofs(owner: &Admin, member: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    owner.goto("/admin/").await?;
    owner.sign_in("admin@example.com", crate::password::demo()).await?;
    let dir = crate::shots::review_dir(1334).await?;
    let on = open_tab(owner, role).await?;
    shoot(owner, &dir, "role-admin-switch-on").await?;
    switch(owner, false).await?;
    shoot(owner, &dir, "role-admin-switch-off").await?;
    saved(owner, t, token, role, false).await?;
    let provider = provider_refusals(member, &dir).await?;
    let refused = refused_sign_in(member, t, &dir).await?;
    switch(owner, true).await?;
    saved(owner, t, token, role, true).await?;
    member.goto("/admin/").await?;
    member.sign_in(MEMBER, PASSWORD).await?;
    let reader = reader_view(member, t, token, role, &dir).await?;
    switch(owner, false).await?;
    saved(owner, t, token, role, false).await?;
    let reload = renewal_refused(member, &dir).await?;
    // The refusal ended that session, so the second page load needs a new one.
    switch(owner, true).await?;
    saved(owner, t, token, role, true).await?;
    member.sign_in(MEMBER, PASSWORD).await?;
    switch(owner, false).await?;
    saved(owner, t, token, role, false).await?;
    let both = renewal_refused_beside_an_address(member).await?;
    let administrator = no_switch(owner).await?;
    let signed_in = signed_in_role(owner, t, token, &dir).await?;
    Ok(format!("{on}; {provider}; {refused}; the member got in once it was on again; {reader}; {reload}; {both}; {administrator}; {signed_in}; pictures at 1440, 390 and 360 px"))
}

/// Open the Details tab of the role, where the switch stands.
async fn open_details(a: &Admin, role: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-admin-access]").await?;
    a.settled().await
}

/// A new role has the switch on, with its help line.
async fn open_tab(a: &Admin, role: &str) -> Result<String, String> {
    open_details(a, role).await?;
    let [label, help, checked]: [String; 3] = a.eval(READ).await?;
    if label != "May use the admin" || help != HELP || checked != "true" {
        return Err(format!("the switch reads {label:?}, help {help:?}, checked {checked:?}"));
    }
    Ok("a role's Details tab has the switch on, with its help line".into())
}

const READ: &str = "(() => { const s = document.querySelector('[data-testid=role-admin-access]'); \
    return [s?.querySelector('.switch-label')?.innerText.trim() || '', s?.querySelector('.switch-desc')?.innerText.trim() || '', s?.getAttribute('aria-checked') || '']; })()";

/// Press the switch until it reads `on`, then save in the header. Call `saved` before the next switch: its page load also takes the
/// message of this save away, which the next one would take for its own.
async fn switch(a: &Admin, on: bool) -> Result<(), String> {
    let now: [String; 3] = a.eval(READ).await?;
    if (now[2] == "true") != on {
        a.click("[data-testid=role-admin-access]").await?;
    }
    a.click("[data-testid=role-details-save]").await?;
    a.wait_toast("Role saved").await
}

/// The API holds the value, and a fresh page reads it back.
async fn saved(a: &Admin, t: &Target, token: &str, role: &str, on: bool) -> Result<(), String> {
    let got = t.call(Request::new("GET", &format!("/roles/{role}")).token(Some(token))).await;
    open_details(a, role).await?;
    let [_, _, checked]: [String; 3] = a.eval(READ).await?;
    if got.data()["admin_access"] != json!(on) || (checked == "true") != on {
        return Err(format!("after the save the API says {} and the switch reads {checked:?}, not {on}", got.text));
    }
    Ok(())
}

/// The Details tab of any role, whether it has the switch or not.
async fn open_any(a: &Admin, role: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-details]").await?;
    a.settled().await
}

/// The Administrator role and the anonymous role have no switch and no value of it: one always may, the other never signs in.
async fn no_switch(a: &Admin) -> Result<String, String> {
    for role in [ADMINISTRATOR_ROLE_ID, ANON_ROLE] {
        open_any(a, role).await?;
        if a.count("[data-testid=role-admin-access], [data-testid=role-admin-access-read]").await > 0 {
            return Err(format!("the role {role} shows \"May use the admin\""));
        }
    }
    Ok("the Administrator role and the anonymous role show no switch".into())
}

/// The member may read roles for a moment: the Details tab says the value in words, with a line of help that fits both values.
async fn reader_view(m: &Admin, t: &Target, token: &str, role: &str, dir: &Path) -> Result<String, String> {
    let grant = json!({"role": role, "collection": "headla:roles", "privilege": "select", "effect": "allow"});
    let given = t.call(Request::new("POST", "/permissions").token(Some(token)).body(grant)).await;
    if given.status >= 300 {
        return Err(format!("the grant to read roles: {} {}", given.status, given.text));
    }
    open_any(m, role).await?;
    let value = m.text("[data-testid=role-admin-access-read]").await?;
    let help = m.text("[data-testid=role-admin-access-help]").await?;
    if value != "Yes" || help != READER_HELP || m.count("[data-testid=role-admin-access]").await > 0 {
        return Err(format!("a reader reads {value:?} with the help {help:?}"));
    }
    shoot_with(m, dir, "role-admin-switch-reader", READER_LOOK).await?;
    reader_help_in_each_language(m, t).await?;
    Ok("a reader reads \"Yes\" with a help line of at most two lines in both languages".into())
}

/// The help under the plain value takes at most two lines on a phone in Arabic too. The member's own account changes its
/// language (it is deleted at the end), and English comes back last.
async fn reader_help_in_each_language(m: &Admin, t: &Target) -> Result<(), String> {
    let login = t.call(Request::new("POST", "/auth/login").body(json!({"email": MEMBER, "password": PASSWORD}))).await;
    let token = login.data()["access_token"].as_str().map(String::from).ok_or_else(|| format!("no token of the member: {}", login.status))?;
    for tag in ["ar", "en"] {
        language::pick(m, tag).await?;
        language::saved_is(t, &token, &json!(tag)).await?;
        for (w, h) in SIZES {
            m.resize(w, h).await?;
            m.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
            let faults: Vec<String> = m.eval(READER_LOOK).await?;
            if !faults.is_empty() {
                return Err(format!("the reader's Details tab in {tag} at {w} px: {}", faults.join("; ")));
            }
        }
        m.resize(1440, 900).await?;
    }
    Ok(())
}

/// The value, its label and its help start at one edge (the right one in Arabic), none of them is cut off, and the help takes at most two
/// lines.
const READER_LOOK: &str = "(() => { const out = []; const v = document.querySelector('[data-testid=role-admin-access-read]'); if (!v) return ['no value']; \
    const start = e => { const b = e.getBoundingClientRect(); return document.documentElement.dir === 'rtl' ? b.right : b.left; }; const help = document.querySelector('[data-testid=role-admin-access-help]'); \
    [help, v.closest('dd').previousElementSibling].forEach(e => { if (Math.abs(start(e) - start(v)) > 1) out.push(`${e.innerText} does not start under the value`); \
      if (e.scrollWidth > e.clientWidth + 1) out.push(`${e.innerText} is cut off`); }); \
    if (help.getBoundingClientRect().height > 2.5 * parseFloat(getComputedStyle(help).lineHeight)) out.push(`${help.innerText} takes more than two lines`); \
    const key = document.querySelector('[data-testid=role-key-read]'); if (key.getBoundingClientRect().height > 1.5 * v.getBoundingClientRect().height) out.push(`${key.innerText} is ${key.getBoundingClientRect().height} px high, unlike a value`); \
    return out; })()";

/// The built-in signed-in role keeps its words but has the switch and Save (its value decides for people with no role of their own):
/// turn it off, see the API hold it, and put it back on whatever happens.
async fn signed_in_role(a: &Admin, t: &Target, token: &str, dir: &Path) -> Result<String, String> {
    let role = AUTHENTICATED_ROLE;
    open_details(a, role).await?;
    let read = a.count("[data-testid=role-name-read]").await;
    let boxes = a.count("[data-testid=role-details] input[type=text], [data-testid=role-details] textarea").await;
    let note = a.text("[data-testid=role-details] > .description").await?;
    if note.contains("and cannot be changed") || !note.contains("Its name, description and key cannot be changed") {
        return Err(format!("beside the switch of the signed-in role stands {note:?}"));
    }
    shoot(a, dir, "role-admin-switch-signed-in").await?;
    let off = async {
        switch(a, false).await?;
        let got = t.call(Request::new("GET", &format!("/roles/{role}")).token(Some(token))).await;
        if got.data()["admin_access"] != json!(false) {
            return Err(format!("the signed-in role was saved as {}", got.text));
        }
        Ok(())
    }
    .await;
    let back = t.call(Request::new("PATCH", &format!("/roles/{role}")).token(Some(token)).body(json!({"admin_access": true}))).await;
    off?;
    if read != 1 || boxes != 0 || back.status != 200 {
        return Err(format!("the signed-in role shows {read} plain names and {boxes} boxes (put back: {})", back.status));
    }
    Ok("the built-in signed-in role has the switch and Save, and keeps its words".into())
}

/// The switch and its help start at the left edge of the boxes above, are not cut off, and are 44 px high on a phone.
const LOOK: &str = "(() => { const out = []; const s = document.querySelector('[data-testid=role-admin-access]'); if (!s) return ['no switch']; \
    const box = document.querySelector('[data-testid=role-description-input]'); const r = s.getBoundingClientRect(); \
    if (box && Math.abs(box.getBoundingClientRect().left - r.left) > 1) out.push(`the switch starts at ${r.left}, the boxes at ${box.getBoundingClientRect().left}`); \
    if (innerWidth <= 600 && r.height < 44) out.push(`the switch is ${r.height} px high on a phone`); \
    s.querySelectorAll('.switch-label, .switch-desc').forEach(e => { if (e.scrollWidth > e.clientWidth + 1) out.push('a line of the switch is cut off'); }); \
    return out; })()";

/// On every Details tab: the four tabs fit, the help of the switch is one line, the label of the switch
/// is drawn as the other labels of the tab, the values are drawn with the letters of a sentence (figures
/// of one width put gaps around the hyphen of "signed-in"), and each help line stands as far below its value as the others.
const TAB_LOOK: &str = "(() => { const out = []; const row = document.querySelector('.role-page [role=tablist]'); \
    if (row.scrollWidth > row.clientWidth) out.push(`the tabs need ${row.scrollWidth} px and have ${row.clientWidth}`); \
    const help = document.querySelector('[data-testid=role-admin-access] .switch-desc'); \
    if (help && help.getBoundingClientRect().height > 1.5 * parseFloat(getComputedStyle(help).lineHeight)) out.push(`${help.innerText} wraps`); \
    const own = document.querySelector('[data-testid=role-admin-access] .switch-label'), other = document.querySelector('[data-testid=role-details] :is(.label, .details-read dt)'); \
    const drawn = e => { const c = getComputedStyle(e); return [c.fontSize, c.fontWeight, c.color].join(' '); }; \
    if (!other) out.push('no other label to compare with'); \
    else if (own && drawn(own) !== drawn(other)) out.push(`the label of the switch is ${drawn(own)}, the label ${other.innerText} is ${drawn(other)}`); \
    document.querySelectorAll('.details-read dd').forEach(d => { if (getComputedStyle(d).fontVariantNumeric !== 'normal') out.push(`${d.innerText} is drawn with figures of one width`); }); \
    const gaps = [...document.querySelectorAll('.details-read .key-read')].map(d => [d.children[0].getBoundingClientRect().top - d.previousElementSibling.getBoundingClientRect().bottom, \
      d.children[1].getBoundingClientRect().top - d.children[0].getBoundingClientRect().top].map(Math.round).join('+')); \
    if (new Set(gaps).size > 1) out.push(`the values and help lines are spaced ${gaps.join(' and ')}`); return out; })()";

async fn shoot(a: &Admin, dir: &Path, name: &str) -> Result<(), String> {
    shoot_with(a, dir, name, LOOK).await
}

async fn shoot_with(a: &Admin, dir: &Path, name: &str, look: &str) -> Result<(), String> {
    // A toast in the corner would cover the help line of the switch on a phone.
    a.wait_until("the notification to go", "!document.querySelector('[data-testid^=toast]')").await?;
    let look = format!("[...{look}, ...{TAB_LOOK}]");
    measured::light_shots_at(a, dir, name, &look, &SIZES).await?;
    a.resize(1440, 900).await
}
