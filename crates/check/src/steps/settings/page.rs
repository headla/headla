//! The Settings page (issue #106): a list of sections on the left, a line of help and a badge on public settings, and one save bar
//! that is there only while something is changed. A setting is changed, saved and put back with the keyboard only, nothing moves
//! when the bar comes, and axe-core finds nothing on the page.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

crate::steps::auto_step!("settings-page", 381, |c, r| {
    if let Some(admin) = c.admin {
        settings_page(admin, c.target, r).await;
    }
});

const FIELD: &str = "password-length-input";

/// The top of an element, to see that nothing moved.
async fn top(a: &Admin, selector: &str) -> Result<f64, String> {
    a.eval(&format!(
        "document.querySelector({selector:?}).getBoundingClientRect().top"
    ))
    .await
}

/// Wait for the save bar; when it does not come, the wait's error and what the field holds.
async fn save_bar(a: &Admin) -> Result<(), String> {
    let Err(e) = a.wait("[data-testid=save-bar]").await else {
        return Ok(());
    };
    let value: String = a
        .eval(&format!(
            "document.querySelector('[data-testid={FIELD}]')?.value ?? 'missing'"
        ))
        .await
        .unwrap_or_default();
    Err(format!("{e}; the field holds {value:?}"))
}

/// Type a number into the field the keyboard has reached.
async fn type_number(a: &Admin, value: &str) -> Result<(), String> {
    a.eval::<bool>("(document.activeElement.select(), true)")
        .await?;
    a.insert_text(value).await
}

/// The examples of the API (in the API examples section of Settings and in the dialog of the API tokens page): four, each with a title, a Copy button of
/// its own and a command in a box that wraps, so no line is cut off, and none shows this machine's own address.
const EXAMPLES: &str = "(() => { const e = [...document.querySelectorAll('[data-testid=api-example]')]; const code = x => x.querySelector('.code-block'); \
    return { n: e.length, copy: e.filter(x => !!x.querySelector('[data-testid=api-examples-copy]')).length, titled: e.filter(x => !!x.querySelector('.api-example-caption')?.innerText).length, \
      cut: e.filter(x => code(x).scrollWidth > code(x).clientWidth + 1).length, wrapped: e.filter(x => getComputedStyle(code(x)).whiteSpace === 'pre-wrap').length, \
      local: e.filter(x => code(x).innerText.includes('127.0.0.1')).length }; })()";

#[derive(serde::Deserialize)]
struct Examples {
    n: usize,
    copy: usize,
    titled: usize,
    cut: usize,
    wrapped: usize,
    local: usize,
}

async fn examples_ok(a: &Admin, place: &str) -> Result<(), String> {
    let e: Examples = a.eval(EXAMPLES).await?;
    if e.n != 4 || e.copy != 4 || e.titled != 4 || e.cut != 0 || e.wrapped != 4 || e.local != 0 {
        return Err(format!(
            "the API examples in {place}: {} examples, {} Copy buttons, {} titles, {} cut off, {} wrapped, {} with a local address",
            e.n, e.copy, e.titled, e.cut, e.wrapped, e.local
        ));
    }
    Ok(())
}

async fn api_dialog(a: &Admin) -> Result<String, String> {
    examples_ok(a, "the API examples section of Settings").await?;
    a.goto("/admin/tokens").await?;
    a.wait("[data-testid=api-examples-open]").await?;
    a.click("[data-testid=api-examples-open]").await?;
    a.wait("[data-testid=api-examples-copy]").await?;
    examples_ok(a, "the dialog of the API tokens page").await?;
    a.press("Escape").await?;
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=project-card]").await?;
    Ok("the four examples of the API have a title, a Copy button and a wrapped command each, in the API examples section of Settings and in the dialog of the API tokens page, and none shows a local address".into())
}

/// The row of sections: six of them for an administrator (Project, Security, Email, Files, Sign-in and API examples, which is the last; the person's
/// own account is not project setup and is not one of them, review of issue #343), the first is the current
/// one, each moves the focus to its heading and becomes the current one.
async fn sections(a: &Admin) -> Result<String, String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=project-card]").await?;
    a.wait_until(
        "the settings to load",
        &format!("!!document.querySelector('[data-testid={FIELD}]')"),
    )
    .await?;
    let items: usize = a.count("[data-testid^=settings-nav-]").await;
    let last: String = a
        .eval("[...document.querySelectorAll('[data-testid^=settings-nav-]')].pop()?.dataset.testid ?? ''")
        .await?;
    let account = a.count("[data-testid=settings-nav-appearance], [data-testid=account-card]").await;
    if items != 6 || last != "settings-nav-system" || account != 0 {
        return Err(format!("the list of sections has {items} entries (the last is {last:?}, {account} for the account), not 6 with API examples last"));
    }
    let current: String = a
        .eval("[...document.querySelectorAll('[data-testid^=settings-nav-][aria-current=true]')].map(b => b.dataset.testid).join(',')")
        .await?;
    if current != "settings-nav-project" {
        return Err(format!("the current section is {current:?}, not Project"));
    }
    let look = crate::steps::access::roles_layout::tab_look("[data-testid=settings-nav] .tab-row", "[aria-current=true]");
    if !a.eval::<bool>(&look).await? {
        return Err("the row of sections is not the shared row of tabs of a role (underlined, no track)".into());
    }
    // The state of the server is not a setting: it is the page Server status of the hub, not a card of this page (issue #341).
    let apart: bool = a
        .eval("!document.querySelector('[data-testid=system-status]') && !!document.querySelector('[data-testid=system-card]')")
        .await?;
    if !apart {
        return Err("the server status is still a card of the Settings page".into());
    }
    a.eval::<bool>("(document.querySelector('[data-testid=settings-nav-security]').focus(), true)")
        .await?;
    a.press("Enter").await?;
    a.wait_until(
        "the heading of Security",
        "document.activeElement?.id === 'settings-security-title'",
    )
    .await?;
    if a.count("[data-testid=save-bar]").await != 0 {
        return Err("the save bar is there before anything changed".into());
    }
    let now: String = a
        .eval("[...document.querySelectorAll('[data-testid^=settings-nav-][aria-current=true]')].map(b => b.dataset.testid).join(',')")
        .await?;
    if now != "settings-nav-security" {
        return Err(format!("after Security the current section is {now:?}"));
    }
    let api = api_dialog(a).await?;
    Ok(format!("a row of 6 sections with System last (it holds the examples of the API; the server status is a page of its own); Project is the current one, and Enter on Security moves the focus to its heading and makes it the current one; {api}"))
}

/// Public settings have the badge, private ones do not, and every setting has a line of help.
async fn badges(a: &Admin) -> Result<String, String> {
    let ok: bool = a
        .eval(
            "!!document.querySelector('[data-testid=public-project_name]') \
             && !!document.querySelector('[data-testid=public-signin_image_side]') \
             && !document.querySelector('[data-testid=public-password_min_length]') \
             && !document.querySelector('[data-testid=public-smtp_host]') \
             && [...document.querySelectorAll('.setting')].every(s => s.querySelector('.description'))",
        )
        .await?;
    if !ok {
        return Err("the Public badge or the line of help of a setting is wrong".into());
    }
    Ok("the Public badge is on the project name and the sign-in picture side only; every setting has a line of help".into())
}

/// Change, discard, change again and save, all with keys; the page does not move when the bar comes.
async fn keyboard(a: &Admin) -> Result<String, String> {
    a.eval::<bool>("(document.querySelector('#settings-security-title').focus(), true)")
        .await?;
    a.tab_to(FIELD, 6).await?;
    // Measured once the focus has scrolled the field into view (the section is below the first screen): from here the bar must not move the page.
    let before = top(a, "#settings-security").await?;
    let on = a.focused().await;
    type_number(a, "16").await?;
    if let Err(e) = save_bar(a).await {
        return Err(format!(
            "{e}; the keyboard was on {on:?}, now on {:?}",
            a.focused().await
        ));
    }
    a.settled().await?;
    let after = top(a, "#settings-security").await?;
    if (before - after).abs() > 1.0 {
        return Err(format!(
            "the page moved {}px when the save bar came",
            before - after
        ));
    }
    a.tab_to("settings-discard", 30).await?;
    a.press("Enter").await?;
    a.wait_until("the saved value back", &format!("document.querySelector('[data-testid={FIELD}]').value === '15' && !document.querySelector('[data-testid=save-bar]')"))
        .await?;
    a.eval::<bool>(&format!(
        "(document.querySelector('[data-testid={FIELD}]').focus(), true)"
    ))
    .await?;
    type_number(a, "16").await?;
    a.tab_to("project-save", 30).await?;
    a.press("Enter").await?;
    a.wait_toast("Settings saved").await?;
    a.wait_until("the bar to go", &format!("!document.querySelector('[data-testid=save-bar]') && document.querySelector('[data-testid={FIELD}]').value === '16'"))
        .await?;
    a.wait_until(
        "the message to go",
        "document.querySelectorAll('[data-testid^=toast]').length === 0",
    )
    .await?;
    // Put it back, again with the keyboard.
    a.eval::<bool>(&format!(
        "(document.querySelector('[data-testid={FIELD}]').focus(), true)"
    ))
    .await?;
    type_number(a, "15").await?;
    a.tab_to("project-save", 30).await?;
    a.press("Enter").await?;
    a.wait_toast("Settings saved").await?;
    a.wait_until("the saved 15", &format!("!document.querySelector('[data-testid=save-bar]') && document.querySelector('[data-testid={FIELD}]').value === '15'"))
        .await?;
    Ok("with Tab, Enter and typing only: the shortest password changed to 16, the change discarded with the bar's Discard, changed again and saved with its Save, then put back to 15; the page did not move when the bar came".into())
}

/// axe-core on the page, with the bar showing.
async fn axe(a: &Admin) -> Result<String, String> {
    a.goto("/admin/settings").await?;
    a.wait_until(
        "the settings to load",
        &format!("!!document.querySelector('[data-testid={FIELD}]')"),
    )
    .await?;
    a.set_value(&format!("[data-testid={FIELD}]"), "16").await?;
    save_bar(a)
        .await
        .map_err(|e| format!("{e} in the axe stage"))?;
    a.settled().await?;
    let found: Vec<String> = a.axe().await?.iter().map(|v| v.describe()).collect();
    a.set_value(&format!("[data-testid={FIELD}]"), "15").await?;
    if found.is_empty() {
        Ok("axe-core found 0 violations on the Settings page with the save bar showing".into())
    } else {
        Err(found.join(" | "))
    }
}

/// The page, with the settings it saves put back however it ends and the admin page loaded again after a failure (issue #463).
pub(crate) async fn settings_page(a: &Admin, t: &Target, r: &mut Report) {
    let checked = super::kept::kept_page(t, a, async {
        let s = sections(a).await?;
        let b = badges(a).await?;
        let k = keyboard(a).await?;
        let x = axe(a).await?;
        let c = super::section_row::phone(a).await?;
        let f = super::panel::check(a).await?;
        Ok(format!("{s}; {b}; {k}; {x}; {c}; {f}"))
    })
    .await;
    match checked {
        Ok(d) => r.record("settings-page", true, d),
        Err(e) => r.record("settings-page", false, e),
    }
}
