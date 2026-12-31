//! Issue #1470: a collection of the project that got its key before Headla reserved it (here `settings`). The API says it is the project's, its
//! content page says that it has to be renamed instead of showing Headla's own settings, and after the rename its items are there again.
//! The closest step, `rename` (`rename.rs`), renames collections made through the API, which refuses such a key; this one stores it as an
//! earlier version could, so it needs the server in the process.

use super::rename::api;
use crate::clean;
use crate::driver::Admin;
use crate::steps::files::library::shot;
use crate::target::{Request, Target};
use headla::libs::core::model::types;
use headla::libs::core::{Audit, Caller, Collection, Field, ANON_ROLE};
use serde_json::{json, Value};

crate::steps::auto_step!(local "reserved-key", 396, |c, r| {
    if let Some(admin) = c.admin {
        let fails = clean::as_admin(c.target, NAMES, async |token| run(admin, c.target, token).await).await;
        r.record_fails("reserved-key", &fails, "a collection whose key Headla uses itself is the project's, says that it needs another key, at 390 and 1440 px, and shows its items after the rename");
    }
});

const OLD: &str = "settings";
const NEW: &str = "kept_settings";
const NAMES: clean::Names<'static> = clean::Names {
    collections: &[OLD, NEW],
    ..clean::Names::NONE
};

/// Are the warning and its button whole in the window?
const INSIDE: &str = "[...new Set(['reserved-key', 'reserved-key-open'].map(t => { const r = document.querySelector(`[data-testid=${t}]`).getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.height > 0; }))].join(' ')";

/// The collection as an earlier version could store it. A change of a role then makes every instance read the data model again.
async fn store(t: &Target, token: &str) -> Result<(), String> {
    let local = t.local().ok_or("the step needs the server in the process")?;
    let old = Collection {
        collection: OLD.into(),
        id_type: "number".into(),
        icon: "folder".into(),
        fields: vec![Field::primary_key(), Field::new("title", types::string::TYPE)],
        ..Collection::default()
    };
    let audit = Audit::new(&Caller::system(None), "create", "collections", OLD);
    let made = local.repos.schema.create_collection(&old, audit).await;
    made.map_err(|e| format!("the collection could not be stored: {e}"))?;
    let reload = Request::new("PATCH", &format!("/roles/{ANON_ROLE}")).token(Some(token)).body(json!({}));
    match t.call(reload).await.status {
        200 => Ok(()),
        other => Err(format!("the data model could not be read again: {other}")),
    }
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    store(t, token).await?;
    let said = api(t, token, "GET", &format!("/collections/{OLD}"), Value::Null).await;
    if said.data()["system"] != json!(false) {
        return Err(format!("/collections calls it a system collection: {}", said.text));
    }
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        for page in [format!("/admin/content/{OLD}"), format!("/admin/content/{OLD}/new")] {
            a.goto(&page).await?;
            a.wait("[data-testid=reserved-key-open]").await?;
        }
        let inside: String = a.eval(INSIDE).await?;
        if inside != "true" {
            return Err(format!("the warning is not whole in the window at {w} px"));
        }
        if a.count("[data-testid=items-table], .item-card, [data-testid=error-alert]").await > 0 {
            return Err("the content page shows more than the warning".into());
        }
        shot(a, &format!("reserved-key-content-{w}")).await?;
        a.click("[data-testid=reserved-key-open]").await?;
        a.wait_until("the data model", &format!("location.pathname === '/admin/model/{OLD}'")).await?;
        a.wait("[data-testid=reserved-key]").await?;
        shot(a, &format!("reserved-key-model-{w}")).await?;
    }
    renamed(a, t, token).await?;
    a.resize(1280, 800).await
}

/// The rename from the page of the data model ends the warning, and an item is made and shown under the new key.
async fn renamed(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.type_into("main [data-testid=rename-to]", NEW).await?;
    a.click("main [data-testid=rename-preview]").await?;
    a.wait("main [data-testid=rename-impact]").await?;
    a.click("main [data-testid=rename-confirm]").await?;
    a.wait_until("the new address", &format!("location.pathname === '/admin/model/{NEW}'")).await?;
    if a.count("[data-testid=reserved-key]").await > 0 {
        return Err("the warning stays after the rename".into());
    }
    let made = api(t, token, "POST", &format!("/items/{NEW}"), json!({"title": "Still here"})).await;
    if made.status != 200 {
        return Err(format!("an item of the renamed collection answered {}: {}", made.status, made.text));
    }
    a.goto(&format!("/admin/content/{NEW}")).await?;
    a.wait_until("the item in the list", "document.querySelector('[data-testid=item-row]')?.innerText.includes('Still here')").await
}
