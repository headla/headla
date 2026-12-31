//! The policies of a role on its page (issue #1369): the Details tab lists the attached policies with "Detach" and offers the others in
//! "Attach policy"; the Access table shows the cell a policy grants as All "from <policy>", and its menu leads to the policy; a "No" of a second policy
//! wins and the cell shows Blocked from it; detaching takes the cells away. A grant of the role's own that a policy beats (a "No" over its
//! All, an All over its Some) stays marked in the menu, as for a base (issue #1471); "In plain words" counts the policies (issue #1558). The Administrator role shows no such section. Light pictures at 1440,
//! 390 and 360 px go to `shots/review-1369/`.
//!
//! The closest step is `role-based-on-page` (`role_based_on_page.rs`), which does the same for a base; it cannot be extended: its roles
//! are made on a base chain, and nothing there makes a policy. The API side is `role-policies` (`policies.rs`), whose helpers make the
//! policies here. What the step makes is removed at the end and before it starts (`clean::around`).

use super::based_on::expect;
use super::policies::{made, policy};
use super::role_based_on_page::{in_browser_of, CELL_LOOK as BUTTONS_LOOK};
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::steps::ui::faults::measured;
use crate::target::Target;
use headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;
use serde_json::{json, Value};

crate::steps::auto_step!("role-policies-page", 288, |c, r| {
    if c.admin.is_some() {
        let said = in_browser_of(c.base, c.target, |a, t| Box::pin(run(a, t))).await;
        r.record("role-policies-page", said.is_ok(), said.unwrap_or_else(|e| e));
    }
});

const ROLE: &str = "Policy page 1369";
const OPEN: &str = "Readers 1369";
const BARRED: &str = "Barred 1369";
const NAMES: Names<'static> = Names { roles: &[ROLE], policies: &[OPEN, BARRED], ..Names::NONE };
const SIZES: [(u32, u32); 3] = [(1440, 900), (390, 844), (360, 800)];
const NOTE: &str = "[data-testid=level-files-select-note]";
const GRANT: &str = "[data-testid=grant-files-select]";
const CELL: &str = "[data-testid=level-files-select]";

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let proofs = async { proofs(a, t, &token).await.err().into_iter().collect() };
    let fails = clean::around(t, &token, NAMES, proofs).await;
    if fails.is_empty() {
        return Ok("the Details tab attaches and detaches policies; the table shows All from the policy, then Blocked from a second policy that says No, \
                   its menu opens the policies of the role, and nothing once both are detached; a grant of the role's own stays marked in the menu under a policy's No and under a policy's All; the plain words count the policies; the Administrator role has no section; pictures at 1440, 390 and 360 px".into());
    }
    Err(fails.join("; "))
}

/// The cell's level and where it comes from (empty: its own).
async fn cell(a: &Admin) -> Result<(String, String), String> {
    let [level, from]: [String; 2] = a.eval(&format!("(() => {{ const c = document.querySelector({CELL:?}); return [c?.dataset.level || '', c?.dataset.inherited || '']; }})()")).await?;
    Ok((level, from))
}

async fn open_role(a: &Admin, role: &str, tab: &str, wait: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click(&format!("[data-testid=tab-{tab}]")).await?;
    a.wait(wait).await?;
    a.settled().await
}

/// Attach the policy through the API.
async fn attach(t: &Target, token: &str, role: &str, policy: &str) -> Result<Value, String> {
    expect(t, token, ("PUT", &format!("/roles/{role}/access-policies/{policy}"), Value::Null), 200).await
}

/// Each inherited cell holds its words: they may stand on two lines on a phone, but none is cut off or leaves the button, and the buttons
/// are of one height. (The base step measures a single line: its names are short.)
const CELL_LOOK: &str = "(() => { document.querySelector('[data-testid=grant-row-files]').scrollIntoView({ block: 'center', behavior: 'instant' }); \
    const out = [], hs = new Set(); document.querySelectorAll('[data-inherited] .level-btn').forEach(b => { \
    const t = b.querySelector('.level-text').getBoundingClientRect(), r = b.getBoundingClientRect(), n = b.querySelector('.level-note'); hs.add(Math.round(r.height)); \
    if (n.scrollWidth > n.clientWidth + 1 || n.scrollHeight > n.clientHeight + 1) out.push(`${n.innerText} is cut off`); \
    if (t.left < r.left - 1 || t.right > r.right + 1 || t.top < r.top - 1 || t.bottom > r.bottom + 1) out.push(`${b.innerText} does not fit its button`); }); \
    if (hs.size > 1) out.push('the buttons are not of one height'); if (!document.querySelector('[data-inherited]')) out.push('no inherited cell'); return out; })()";

/// Each listed policy stays inside its row (its name is whole, Detach is on the same line), and the select starts at the edge of the
/// boxes above it.
const LIST_LOOK: &str = "(() => { const out = []; document.querySelectorAll('.role-policies li').forEach(li => { const n = li.querySelector('.role-policy-name'), b = li.querySelector('button'); \
    if (n.scrollWidth > n.clientWidth + 1) out.push(`${n.innerText} is cut off`); \
    if (b.getBoundingClientRect().right > li.getBoundingClientRect().right + 1) out.push('Detach leaves its row'); \
    if (b.getBoundingClientRect().height < 24) out.push('Detach is too small'); }); \
    const s = document.querySelector('[data-testid=role-policy-attach]'), box = document.querySelector('[data-testid=role-name-input]'); \
    if (s && Math.abs(s.getBoundingClientRect().left - box.getBoundingClientRect().left) > 1) out.push('the select does not start at the edge of the boxes'); return out; })()";

/// Give the role a grant of its own to read the files and attach `policy`, which beats it: the cell shows `level`, its menu offers every
/// level and marks `own`, the tooltip says `why`, and its last item leads to the policy. The grant and the policy stay.
async fn own_beaten(a: &Admin, t: &Target, token: &str, role: &str, policy: (&str, &str), (own, level, why): (&str, &str, &str)) -> Result<(), String> {
    let (id, name) = policy;
    let columns = if own == "some" { json!(["title"]) } else { Value::Null };
    let grant = json!({"role": role, "collection": "files", "privilege": "select", "effect": "allow", "columns": columns});
    expect(t, token, ("POST", "/permissions", grant), 200).await?;
    attach(t, token, role, id).await?;
    open_role(a, role, "permissions", CELL).await?;
    let (shown, note) = (cell(a).await?, a.text(NOTE).await?);
    if shown != (level.into(), id.into()) || !note.trim().ends_with(&format!("from {name}")) {
        return Err(format!("own {own} under {name}: the cell is {shown:?}, its note reads {note:?}"));
    }
    if own == "all" {
        plain_says(a, "never see files").await?;
    }
    let tip: String = a.eval(&format!("document.querySelector({GRANT:?}).title")).await?;
    if !tip.contains(why) || !tip.contains(ROLE) {
        return Err(format!("own {own} under {name}: the tooltip reads {tip:?}"));
    }
    let dir = crate::shots::review_dir(1369).await?;
    measured::light_shots_at(a, &dir, &format!("role-policies-own-{own}"), BUTTONS_LOOK, &SIZES).await?;
    a.resize(1440, 900).await?;
    a.click(GRANT).await?;
    a.wait("[data-testid=level-files-select-blocked]").await?;
    let menu: Vec<String> = a.eval("[...document.querySelectorAll('[data-testid=level-files-select-list] [role=menuitem]:not([data-testid*=-open-])')].map(i => i.dataset.testid.split('-').pop() + (i.getAttribute('aria-current') === 'true' ? '*' : ''))").await?;
    let want = ["no", "all", "some", "blocked"].map(|l| if l == own { format!("{l}*") } else { l.to_string() });
    if menu != want {
        return Err(format!("own {own} under {name}: the menu offers {menu:?}"));
    }
    a.click(&format!("[data-testid=level-files-select-open-{id}]")).await?;
    a.wait(&format!("[data-testid=role-policy-{id}]")).await.map(|_| ())
}

/// A grant of the role's own under a policy that denies, then under one that gives more (issue #1369); in the second the role's own
/// Blocked is set from the menu, and then it is the role that decides.
async fn own_grants(a: &Admin, t: &Target, token: &str, role: &str, open: &str, barred: &str) -> Result<(), String> {
    own_beaten(a, t, token, role, (barred, BARRED), ("all", "blocked", "blocks it")).await?;
    expect(t, token, ("DELETE", &format!("/roles/{role}/access-policies/{barred}"), Value::Null), 204).await?;
    choose(a, role, "no").await?;
    own_beaten(a, t, token, role, (open, OPEN), ("some", "all", "gives more")).await?;
    choose(a, role, "blocked").await?;
    if a.count(NOTE).await > 0 {
        return Err("the role's own Blocked still names a source".into());
    }
    Ok(())
}

/// "In plain words" says what the policies really give (issue #1558).
async fn plain_says(a: &Admin, words: &str) -> Result<(), String> {
    let said = a.text("[data-testid=plain-words]").await?;
    if said.contains(words) { Ok(()) } else { Err(format!("the plain words lack {words:?}: {said:?}")) }
}

/// Set the level of the cell from its menu and wait until the table shows it.
async fn choose(a: &Admin, role: &str, level: &str) -> Result<(), String> {
    open_role(a, role, "permissions", CELL).await?;
    a.click(GRANT).await?;
    a.click(&format!("[data-testid=level-files-select-{level}]")).await?;
    a.wait(&format!("{CELL}[data-level={level}]")).await.map(|_| ())
}

async fn proofs(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let (open, barred) = (policy(t, token, OPEN, "allow").await?, policy(t, token, BARRED, "deny").await?);
    let role = made(t, token, "/roles", json!({"name": ROLE})).await?;
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    attach_proofs(a, &role, &open, &barred).await?;
    table_proofs(a, t, token, &role, &open, &barred).await?;
    detach_proofs(a, &role, &open, &barred).await?;
    own_grants(a, t, token, &role, &open, &barred).await?;
    open_role(a, ADMINISTRATOR_ROLE_ID, "details", "[data-testid=role-details]").await?;
    if a.count("[data-testid=role-policies]").await > 0 {
        return Err("the Administrator role shows a Policies section".into());
    }
    Ok(())
}

/// The Details tab: a role with no policy says so, "Attach policy" offers both, and the attached one is listed.
async fn attach_proofs(a: &Admin, role: &str, open: &str, barred: &str) -> Result<(), String> {
    let dir = crate::shots::review_dir(1369).await?;
    open_role(a, role, "details", "[data-testid=role-policies]").await?;
    if a.count("[data-testid=role-policies-none]").await == 0 {
        return Err("a role with no policy does not say so".into());
    }
    let select = "[data-testid=role-policy-attach]";
    a.click(select).await?;
    a.wait(".popover [role=option]").await?;
    let options: Vec<String> = a.eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)").await?;
    // Close the list with the same press; `choose` opens it again.
    a.click(select).await?;
    a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    if !options.iter().any(|o| o == open) || !options.iter().any(|o| o == barred) {
        return Err(format!("\"Attach policy\" offers {options:?}"));
    }
    a.choose(select, open).await?;
    a.wait(&format!("[data-testid=role-policy-{open}]")).await?;
    a.settled().await?;
    measured::light_shots_at(a, &dir, "role-policies-details", LIST_LOOK, &SIZES).await?;
    a.resize(1440, 900).await
}

/// The Access table: All from the policy, its menu leads to the policy, and a second policy that says No wins.
async fn table_proofs(a: &Admin, t: &Target, token: &str, role: &str, open: &str, barred: &str) -> Result<(), String> {
    let dir = crate::shots::review_dir(1369).await?;
    open_role(a, role, "permissions", CELL).await?;
    let said = a.text(&format!("{CELL} .level-btn")).await?;
    if cell(a).await? != ("all".into(), open.to_string()) || !said.contains(&format!("from {OPEN}")) {
        return Err(format!("the cell of a policy is {:?} and reads {said:?}", cell(a).await?));
    }
    plain_says(a, "can see all files").await?;
    measured::light_shots_at(a, &dir, "role-policies-table", CELL_LOOK, &SIZES).await?;
    a.resize(1440, 900).await?;
    // The menu of the cell leads to where the policy is managed: the Policies block in the Details tab of this role, with the policy listed.
    a.pick_from_menu(GRANT, &format!("[data-testid=level-files-select-open-{open}]")).await?;
    a.wait(&format!("[data-testid=role-policy-{open}]")).await?;
    attach(t, token, role, barred).await?;
    open_role(a, role, "permissions", CELL).await?;
    if cell(a).await? != ("blocked".into(), barred.to_string()) {
        return Err(format!("with a policy that says No the cell is {:?}", cell(a).await?));
    }
    Ok(())
}

/// Detaching takes the cells away: first the second policy (All again), then the first (nothing).
async fn detach_proofs(a: &Admin, role: &str, open: &str, barred: &str) -> Result<(), String> {
    open_role(a, role, "details", "[data-testid=role-policies]").await?;
    a.click(&format!("[data-testid=role-policy-detach-{barred}]")).await?;
    a.wait_until("the policy to go", &format!("!document.querySelector('[data-testid=role-policy-{barred}]')")).await?;
    open_role(a, role, "permissions", CELL).await?;
    if cell(a).await?.0 != "all" {
        return Err(format!("after detaching the second policy the cell is {:?}", cell(a).await?));
    }
    open_role(a, role, "details", "[data-testid=role-policies]").await?;
    a.click(&format!("[data-testid=role-policy-detach-{open}]")).await?;
    a.wait("[data-testid=role-policies-none]").await?;
    open_role(a, role, "permissions", CELL).await?;
    if cell(a).await? != ("no".into(), String::new()) {
        return Err(format!("with nothing attached the cell is {:?}", cell(a).await?));
    }
    Ok(())
}
