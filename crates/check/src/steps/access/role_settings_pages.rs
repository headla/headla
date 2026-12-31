//! The pages `role-settings` opens (issue #546; a helper of that step, with no step of its own): what the "Settings reader" sees on
//! the roles, users, API tokens and data model pages, what the admin sees on the same pages, and the pictures of the reader's pages.

use crate::driver::Admin;

/// The notice every read-only settings page shows.
const NOTICE: &str = "[data-testid=page-read-only]";

/// The controls of the selection of a list: none for a person who may not change or delete.
const SELECT: [&str; 2] = ["[data-testid=select-row]", "[data-testid=select-all]"];

/// The enabled controls (a field, a switch, a button) in `within`: none in a form a person may only read. The fields are still
/// there to read, so the step also checks that `within` holds at least one field. A field in a disabled fieldset keeps `disabled`
/// false, so the browser's own `:disabled` decides.
fn enabled_in(within: &str) -> String {
    format!(
        "(() => {{ const box = document.querySelector('{within}'); if (!box) return '{within} missing'; const all = [...box.querySelectorAll('input:not([type=hidden]), textarea, select, button')]; if (!all.length) return '{within} has no field to read'; return all.filter((e) => !e.matches(':disabled')).map((e) => e.dataset.testid || e.getAttribute('aria-label') || e.textContent.trim() || e.tagName).join(', '); }})()"
    )
}

/// The selectors of `ids` that the page draws.
async fn drawn(a: &Admin, ids: &[&str]) -> Vec<String> {
    let mut out = vec![];
    for id in ids {
        if a.count(id).await > 0 {
            out.push((*id).to_string());
        }
    }
    out
}

/// Open `path`, wait for `ready` and the notice, and fail when one of `absent` is drawn.
async fn page(a: &Admin, path: &str, ready: &str, absent: &[&str]) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(ready).await.map_err(|e| format!("{path}: {e}"))?;
    a.wait(NOTICE).await.map_err(|e| format!("{path} has no read-only notice: {e}"))?;
    a.settled().await?;
    let shown = drawn(a, absent).await;
    if !shown.is_empty() {
        return Err(format!("{path} draws {shown:?} for a person who may only read it"));
    }
    Ok(())
}

/// Pick the tab `key` and wait for it to be the selected one and for `part` to show; then nothing in `form` (when given) is enabled.
async fn tab(a: &Admin, key: &str, part: &str, form: Option<&str>) -> Result<(), String> {
    a.click(&format!("[data-testid=tab-{key}]")).await?;
    a.wait(&format!("[data-testid=tab-{key}][aria-selected=true]")).await.map_err(|e| format!("the tab {key} did not switch: {e}"))?;
    a.wait(part).await.map_err(|e| format!("the tab {key} shows no {part}: {e}"))?;
    a.settled().await?;
    if let Some(form) = form {
        let on: String = a.eval(&enabled_in(form)).await?;
        if !on.is_empty() {
            return Err(format!("the tab {key} has controls a reader can use: {on}"));
        }
    }
    Ok(())
}

/// The change controls (a field, a switch, a button) on a role's Details tab: none for a reader, who reads the name and description as
/// plain words (issue #546 review: no greyed-out field or switch).
const DETAILS_CONTROLS: &str = "[...document.querySelectorAll('[data-testid=role-details] :is(input, textarea, select, button, [role=switch])')].map((e) => e.dataset.testid || e.tagName).join(', ')";

/// The roles: the list without New, the Editor role without its menu, and its four tabs, each switching and showing its part.
async fn roles(a: &Admin, editor: &str) -> Result<(), String> {
    page(a, "/admin/roles", "[data-testid^=role-row-]", &["[data-testid=new-role]"]).await?;
    page(a, &format!("/admin/roles/{editor}"), "[data-testid=role-page]", &["[data-testid=page-menu]"]).await?;
    tab(a, "members", "[data-testid=member-row]", None).await?;
    let members = drawn(a, &["[data-testid=member-pick]", "[data-testid=member-row] button"]).await;
    tab(a, "permissions", "[data-testid=permissions-table] [data-level]", None).await?;
    let cells = drawn(a, &["[data-testid=permissions-table] button"]).await;
    tab(a, "two-factor", "[data-testid=role-two-factor]", Some("[data-testid=role-two-factor]")).await?;
    let invites = a.text_attr("[data-testid=role-addresses-input-input]", "placeholder").await?;
    if !invites.is_empty() {
        return Err(format!("the empty list of allowed addresses invites a reader to type: {invites:?}"));
    }
    tab(a, "details", "[data-testid=role-details-read]", None).await?;
    let details = drawn(a, &["[data-testid=role-details-save]", "[data-testid=role-delete]"]).await;
    let controls: String = a.eval(DETAILS_CONTROLS).await?;
    if !controls.is_empty() {
        return Err(format!("the reader's Details tab of a role draws change controls: {controls}"));
    }
    if !members.is_empty() || !cells.is_empty() || !details.is_empty() {
        return Err(format!("a role draws, for a reader: members {members:?}, permissions {cells:?}, details {details:?}"));
    }
    Ok(())
}

/// The users: the list without New and selection, and a person's tabs with nothing to change.
async fn users(a: &Admin) -> Result<(), String> {
    page(a, "/admin/users", "[data-testid=user-row]", &[&["[data-testid=new-user]"][..], &SELECT[..]].concat()).await?;
    a.click("[data-testid=user-row]").await?;
    a.wait("[data-testid=user-tab-profile]").await?;
    let absent = ["[data-testid=user-save]", "[data-testid=page-menu]"];
    page(a, &a.eval::<String>("location.pathname").await?, "[data-testid=user-tab-profile]", &absent).await?;
    // The notice on one person's page names that person, not all the users (review of #555).
    let said = a.text(&format!("{NOTICE} .alert-title")).await?;
    if said.trim() != "You can only read this user" {
        return Err(format!("the read-only notice on a person's page says {said:?}"));
    }
    tab(a, "profile", "[data-testid=user-tab-profile]", Some("[data-testid=user-tab-profile]")).await?;
    tab(a, "roles", "[data-testid=user-tab-roles]", Some("[data-testid=user-tab-roles]")).await?;
    // The notice says why nothing can be changed; a reason per role would speak of roles the reader could give (issue #1155).
    let reasons = a.count("[data-testid^=user-role-reason-]").await;
    if reasons > 0 {
        return Err(format!("the Roles tab of a person gives a reader {reasons} reasons beside the read-only notice"));
    }
    tab(a, "sessions", "[data-testid=sessions-card]", None).await?;
    let sessions = drawn(a, &["[data-testid=signout-everywhere]", "[data-testid^=session-signout-]", "[data-testid=reset-two-factor]"]).await;
    // The reader may not see the activity log, so the person's page has no Activity tab that could only fail.
    let activity = a.count("[data-testid=tab-activity]").await;
    if !sessions.is_empty() || activity != 0 {
        return Err(format!("the page of a person draws, for a reader: {sessions:?}, {activity} Activity tabs"));
    }
    new_user(a).await
}

/// The new-user form, opened by its address by a person who may not add users: the no-access screen of a page whose need is not met,
/// or (when that guard lets it through) the notice with no form under it (#1480); never Save (#546 review).
async fn new_user(a: &Admin) -> Result<(), String> {
    a.goto("/admin/users/new").await?;
    a.wait(&format!("[data-testid=no-access], {NOTICE}")).await.map_err(|e| format!("/admin/users/new: {e}"))?;
    a.settled().await?;
    if a.count("[data-testid=user-save]").await > 0 {
        return Err("the new-user form offers Save to a person who may not add users".into());
    }
    let boxes = a.count("[data-testid=user-tab-profile], main :is(input, [role=checkbox])").await;
    if boxes > 0 {
        return Err(format!("the new-user page draws {boxes} parts of a form that a reader cannot save"));
    }
    Ok(())
}

/// The API tokens and the data model: no New, no selection, no field action, no index action, no rename, and the collection
/// settings to read with nothing to change. Gives what the model menu needed to open (issue #556).
async fn tokens_and_model(a: &Admin) -> Result<String, String> {
    let tokens = [&["[data-testid=new-token]", "[data-testid=empty-new-token]"][..], &SELECT[..]].concat();
    // The step made a token, so the table has a row on which a selection would be drawn.
    page(a, "/admin/tokens", "[data-testid=token-row]", &tokens).await?;
    page(a, "/admin/model", "[data-testid=collection-row]", &["[data-testid=new-collection]"]).await?;
    let model = [
        "[data-testid=new-field]",
        "[data-testid^=field-edit-]",
        "[data-testid^=field-delete-]",
        "[data-testid^=sort-handle-]",
        "[data-testid^=field-menu-]",
        "[data-testid=new-index]",
        "[data-testid=index-delete]",
        "[data-testid=collection-settings-save]",
        "[data-testid=rename-preview]",
    ];
    // The step's own collection has an index on two fields: a row on which an index Delete could be drawn (issue #729).
    let notes = format!("/admin/model/{}", super::role_settings::NOTES);
    page(a, &notes, "[data-testid=index-row]", &model).await?;
    page(a, "/admin/model/articles", "[data-testid=field-row]", &model).await?;
    let menu = only_open_items(a).await?;
    let on: String = a.eval(&enabled_in("[data-testid=collection-settings]")).await?;
    if !on.is_empty() {
        return Err(format!("the collection settings have controls a reader can use: {on}"));
    }
    Ok(menu)
}

/// The "more" menu of the articles' model page: the reader may read the articles, so it holds Open items and nothing that changes.
/// Gives what the menu needed to open (issue #556).
async fn only_open_items(a: &Admin) -> Result<String, String> {
    let menu = a.open_menu("[data-testid=page-menu]", "[data-testid=page-menu-list] [data-testid=open-items]").await.map_err(|e| format!("the model menu has no Open items: {e}"))?;
    let entries: String = a.eval("[...document.querySelectorAll('[data-testid=page-menu-list] [role=menuitem]')].map((e) => e.dataset.testid).join(', ')").await?;
    a.press("Escape").await?;
    if entries != "open-items" {
        return Err(format!("the model menu offers a reader: {entries}"));
    }
    Ok(menu)
}

/// Everything the reader may see, read-only; what the model menu needed to open (issue #556).
pub(super) async fn reader(a: &Admin, editor: &str) -> Result<String, String> {
    roles(a, editor).await?;
    users(a).await?;
    tokens_and_model(a).await
}

/// The admin finds the controls the reader does not, and no notice: the checks above cannot pass on a page that hides everything.
pub(super) async fn admin(a: &Admin, editor: &str) -> Result<(), String> {
    let role = format!("/admin/roles/{editor}");
    let notes = format!("/admin/model/{}", super::role_settings::NOTES);
    let wanted: [(&str, &str, &[&str]); 7] = [
        ("/admin/roles", "[data-testid^=role-row-]", &["[data-testid=new-role]"]),
        (&role, "[data-testid=role-page]", &["[data-testid=page-menu]", "[data-testid=permissions-table] button"]),
        ("/admin/users", "[data-testid=user-row]", &["[data-testid=new-user]", "[data-testid=select-row]"]),
        ("/admin/tokens", "[data-testid=token-row]", &["[data-testid=new-token]", "[data-testid=select-row]"]),
        ("/admin/model", "[data-testid=collection-row]", &["[data-testid=new-collection]"]),
        ("/admin/model/articles", "[data-testid=field-row]", &["[data-testid=new-field]", "[data-testid=collection-settings-save]", "[data-testid=rename-preview]"]),
        (&notes, "[data-testid=index-row]", &["[data-testid=index-delete]", "[data-testid=new-index]"]),
    ];
    for (path, ready, ids) in wanted {
        a.goto(path).await?;
        a.wait(ready).await?;
        a.settled().await?;
        let shown = drawn(a, ids).await;
        if shown.len() != ids.len() || a.count(NOTICE).await > 0 {
            return Err(format!("the admin at {path} finds only {shown:?} of {ids:?}, or a read-only notice"));
        }
    }
    Ok(())
}

/// On the lists that keep only the panel button for a reader (roles, users, data model), that button stays on the title's row, also on
/// a phone, and does not drop to a row of its own. On the data model the reader's Export button (issue #459) keeps its word on a phone and the head
/// is stacked, so the panel button stays beside the buttons' row, not beside a squeezed title: the test is only that it is level with
/// the title or, in a stacked head, on the row of the buttons.
async fn lone_button_beside_title(a: &Admin, name: &str, w: u32) -> Result<(), String> {
    if !["roles", "users", "model"].contains(&name) {
        return Ok(());
    }
    let js = "(() => { const t = document.querySelector('.page-head .page-actions > .btn:not(.icon-btn)') ?? document.querySelector('[data-testid=page-title]'), b = document.querySelector('.page-head [data-testid=toggle-aside]'); if (!t || !b) return 'no title or panel button'; const q = t.getBoundingClientRect(), r = b.getBoundingClientRect(); return r.top < q.bottom && r.bottom > q.top ? '' : `the panel button is at ${Math.round(r.top)} px, the title or the labelled buttons at ${Math.round(q.top)} to ${Math.round(q.bottom)} px`; })()";
    let off: String = a.eval(js).await?;
    if !off.is_empty() {
        return Err(format!("the {name} list at {w} px: {off}"));
    }
    Ok(())
}

/// The reader's pages, light, at 1440 and 390 px: measured on every run, and pictured for a review.
pub(super) async fn pictures(a: &Admin, editor: &str) -> Result<(), String> {
    let role = format!("/admin/roles/{editor}");
    // The pages are measured on every run (`role_settings_look`); the pictures are taken only for a review.
    a.set_media(false, true).await?;
    let shots: [(&str, &str, &str, Option<&str>); 7] = [
        ("roles", "/admin/roles", "[data-testid^=role-row-]", None),
        ("role-permissions", &role, "[data-testid=permissions-table]", None),
        ("role-details", &role, "[data-testid=role-page]", Some("details")),
        ("users", "/admin/users", "[data-testid=user-row]", None),
        ("tokens", "/admin/tokens", "[data-testid=token-row]", None),
        ("model", "/admin/model", "[data-testid=collection-row]", None),
        ("model-articles", "/admin/model/articles", "[data-testid=field-row]", None),
    ];
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        for (name, path, ready, pick) in shots {
            a.goto(path).await?;
            a.wait(ready).await?;
            if let Some(key) = pick {
                a.click(&format!("[data-testid=tab-{key}]")).await?;
            }
            a.mouse_away().await?;
            a.settled().await?;
            lone_button_beside_title(a, name, w).await?;
            super::role_settings_look::check(a, name, w).await?;
            if let Some(file) = crate::env::review_shot(&format!("reader-{name}-light-{w}")) {
                a.screenshot(&file).await?;
            }
        }
        a.goto("/admin/users").await?;
        a.click("[data-testid=user-row]").await?;
        a.wait("[data-testid=user-tab-profile]").await?;
        a.settled().await?;
        super::role_settings_look::check(a, "user", w).await?;
        if let Some(file) = crate::env::review_shot(&format!("reader-user-light-{w}")) {
            a.screenshot(&file).await?;
        }
        a.click("[data-testid=tab-roles]").await?;
        a.wait("[data-testid=user-roles]").await?;
        a.mouse_away().await?;
        a.settled().await?;
        if let Some(file) = crate::env::review_shot(&format!("reader-user-roles-light-{w}")) {
            a.screenshot(&file).await?;
        }
    }
    Ok(())
}
