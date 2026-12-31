//! A part of the "Fill in" block step (issue #1552): a link row whose larger read fails keeps the items it had, says so under the row, offers
//! to try again, and still takes a key typed in its box.
//!
//! The closest part is `more_items` in `role_presets_panel_more.rs`, which sets up the same full list; it is in its own file because that
//! one would pass 300 lines, and it needs the page's requests for more items to fail, which `more_items` does not.

use super::role_presets_panel::open_edit;
use super::roles_keys::stored;
use crate::driver::Admin;
use crate::target::Target;
use serde_json::json;

/// Make every request whose address holds `part` fail with 500.
fn fail(part: &str) -> String {
    format!(
        "(() => {{ window.__fetch0 = window.__fetch0 || window.fetch; \
         window.fetch = (u, o) => String((u && u.url) || u).includes({part:?}) \
         ? Promise.resolve(new Response('{{}}', {{ status: 500 }})) : window.__fetch0(u, o); return true; }})()"
    )
}

/// Let the requests through again.
const HEAL: &str = "(() => { if (window.__fetch0) { window.fetch = window.__fetch0; } return true; })()";

/// Leave the key box so its text is sent (the box takes focus first, as a person's tab key would leave it).
const LEAVE: &str = "(() => { const e = document.querySelector('[data-testid=panel-fill-key-author]'); \
    const i = e.matches('input') ? e : e.querySelector('input'); i.focus(); i.blur(); return true; })()";

pub(super) async fn failed_read(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<String, String> {
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=access-panel]')").await?;
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    open_edit(a).await?;
    a.wait("[data-testid=panel-fill-more-author]").await?;
    a.choose("[data-testid=field-author]", "1").await?;
    let outcome = kept_and_keyed(a).await;
    a.eval::<bool>(HEAL).await?;
    outcome?;
    a.click("[data-testid=panel-fill-retry-author]").await?;
    a.wait_until("the message to go", "!document.querySelector('[data-testid=panel-fill-load-failed-author]')").await?;
    a.click("[data-testid=panel-save]").await?;
    for _ in 0..30 {
        if stored(t, token, role).await.0["presets"]["author"] == json!(3) {
            return Ok("a failed read of more items is said under the row with a button to try again, the row names the picked item and the one whose key is typed all the while, and a retry reads the items again".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("the key 3 typed after a failed read was not saved: {}", stored(t, token, role).await.0["presets"]))
}

/// While every read of the authors fails, the row names the item that was picked, and then the one whose key is typed, by the key it stores.
/// When only the larger read fails (`limit=5&`: the field's limit is 1 here), the row names the item again and the message stays.
async fn kept_and_keyed(a: &Admin) -> Result<(), String> {
    a.eval::<bool>(&fail("/items/authors")).await?;
    a.click("[data-testid=panel-fill-more-author]").await?;
    a.wait("[data-testid=panel-fill-load-failed-author]").await?;
    if a.count("[data-testid^=panel-fill-more]").await != 0 || a.count("[data-testid=panel-fill-retry-author]").await != 1 {
        return Err("after a failed read the row offers \"Load more items\" or has no \"Try again\"".into());
    }
    a.wait_until("the picked item to stay in the row", &row_says("=== '1'")).await?;
    // In another form than the row stores: the row holds 3.
    a.type_into("[data-testid=panel-fill-key-author]", "003").await?;
    a.eval::<bool>(LEAVE).await?;
    a.wait_until("the key to be taken", "(document.querySelector('[data-testid=panel-fill-key-author] input, input[data-testid=panel-fill-key-author]') || {}).value === ''").await?;
    a.wait_until("the typed item to be in the row", &row_says("=== '3'")).await?;
    a.eval::<bool>(&fail("limit=5&")).await?;
    a.click("[data-testid=panel-fill-retry-author]").await?;
    a.wait_until("the name of the typed item", &row_says(".length > 3")).await?;
    match a.count("[data-testid=panel-fill-load-failed-author]").await {
        1 => Ok(()),
        n => Err(format!("a larger read that failed is said {n} times under the row")),
    }
}

/// Is the text of the control of the author as `test` asks?
fn row_says(test: &str) -> String {
    format!("(document.querySelector('[data-testid=field-author]')?.innerText || '').trim() {test} && !document.querySelector('[data-testid=field-author]').innerText.includes('No author')")
}
