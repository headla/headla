//! The renames of the `rename` step in the activity log (issues #225, #425): the API lists both as `rename` with the old and the
//! new key, the Item cell reads them by their keys with the arrow joined to both, and the panel of each names the change "Name", as a word and not a key, from the
//! old key to the new one. Split from `rename.rs`, the closest step, which builds the case but has no room left under 300 lines.

use super::rename::api;
use crate::driver::Admin;
use crate::target::Target;
use serde_json::Value;
use std::path::Path;

/// The rows of the renames, as text (the Item cell and the badge of each).
const RENAMED_ROW: &str = "[data-testid=activity-row]:has([data-code=rename])";
const RENAMED_ITEMS: &str = "[...document.querySelectorAll('[data-testid=activity-row]')].filter(r => r.querySelector('[data-code=rename]')).map(r => r.innerText).join('\\n')";

/// The API lists both renames as `rename`, each with the old and the new key.
async fn in_the_api(t: &Target, token: &str) -> Result<(), String> {
    let list = api(t, token, "GET", "/activity?action=rename", Value::Null).await;
    let rows = list.data().as_array().cloned().unwrap_or_default();
    let want = [
        ("collections", "rn_articles", "rn_posts", "rn_articles"),
        ("fields", "rn_posts.state", "status", "state"),
    ];
    for (coll, item, before, after) in want {
        let found = rows.iter().any(|r| {
            r["action"] == "rename"
                && r["collection"] == coll
                && r["item"] == item
                && r["before"]["key"] == before
                && r["after"]["key"] == after
        });
        if !found {
            return Err(format!("no rename of {item} from {before} to {after}: {}", list.text));
        }
    }
    Ok(())
}

/// The old and the new key of each rename as its Item cell reads them: keys only, the arrow joined to both by no-break spaces.
const COLLECTION_WORDS: &str = "rn_posts\u{a0}→\u{a0}rn_articles";
const FIELD_WORDS: &str = "rn_posts: status\u{a0}→\u{a0}state";

/// The Item cells of the renames read the old and the new key, never a label beside a key, and the badge says "Renamed".
async fn in_the_list(a: &Admin) -> Result<(), String> {
    a.goto("/admin/activity").await?;
    a.wait(RENAMED_ROW).await?;
    let items = a.eval::<String>(RENAMED_ITEMS).await?;
    for words in [COLLECTION_WORDS, FIELD_WORDS] {
        if !items.contains(words) {
            return Err(format!("the Item cell does not read \"{words}\" with the arrow joined to both keys: {items:?}"));
        }
    }
    if items.contains("Rn posts") {
        return Err(format!("the Item cell names the collection by a label beside the field keys: {items}"));
    }
    if items.contains("rn_posts.state") {
        return Err(format!("the Item cell still shows the dotted key: {items}"));
    }
    if !items.contains("Renamed") {
        return Err(format!("the activity page does not label the rename \"Renamed\": {items}"));
    }
    Ok(())
}

/// True when the panel's "Name" row reads `old` before and `new` after, and "Name" is written as a word (not in the code face).
fn panel_reads(old: &str, new: &str) -> String {
    let value = |side: &str| {
        format!("document.querySelector('[data-testid=change-{side}-Name] .change-value')?.textContent")
    };
    format!(
        "{} === '{old}' && {} === '{new}' && document.querySelector('[data-testid=change-Name] .change-field')?.classList.contains('mono') === false",
        value("before"),
        value("after")
    )
}

/// The panel's title has no outline, also while it holds the focus, and its headline keeps the old and the new key together (issue #425).
fn panel_looks_right(words: &str) -> String {
    format!(
        "(() => {{ const t = document.querySelector('[data-testid=app-aside] .aside-title'); return !!t && getComputedStyle(t).outlineStyle === 'none' && t.textContent.includes('{words}'); }})()"
    )
}

/// Open the panel of the rename whose row reads `words`.
async fn open_panel(a: &Admin, words: &str) -> Result<(), String> {
    let click = format!(
        "(() => {{ const r = [...document.querySelectorAll('[data-testid=activity-row]')].find(r => r.querySelector('[data-code=rename]') && r.innerText.includes('{words}')); const b = r && r.querySelector('[data-testid=row-preview]'); if (b) b.click(); return !!b; }})()"
    );
    if !a.eval::<bool>(&click).await? {
        return Err(format!("no rename row reads \"{words}\""));
    }
    Ok(())
}

/// The open panel at 1440 and 390 px, kept in `dir`.
async fn shoot(a: &Admin, dir: &str, name: &str) -> Result<(), String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.screenshot(Path::new(&format!("{dir}/{name}-{w}.png"))).await?;
    }
    a.resize(1280, 800).await
}

/// Both renames are logged and shown as renames; the panel of each shows its own old and new key (issues #225, #425).
pub(super) async fn logged_as_renamed(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    in_the_api(t, token).await?;
    in_the_list(a).await?;
    open_panel(a, COLLECTION_WORDS).await?;
    a.wait_until("the panel reads rn_posts → rn_articles", &panel_reads("rn_posts", "rn_articles"))
        .await?;
    shoot(a, "shots/review-225", "activity-rename").await?;
    open_panel(a, FIELD_WORDS).await?;
    a.wait_until("the panel reads status → state", &panel_reads("status", "state"))
        .await?;
    if !a.eval::<bool>(&panel_looks_right(FIELD_WORDS)).await? {
        return Err("the panel title shows an outline, or its headline splits status → state".into());
    }
    shoot(a, "shots/review-425", "activity-field-rename").await?;
    Ok("both renames are logged as rename; the Item cell reads the old and the new key, joined by the arrow; the panel of each names \"Name\" as a word, from the old key to the new".into())
}
