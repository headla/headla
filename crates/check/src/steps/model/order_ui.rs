//! Putting fields and collections in order by dragging (issue #490), as a person does it: with the mouse, with the keyboard and with a
//! finger on a phone; the order is read from the API and again after a reload, a refused save puts the order back with a message, and
//! the pictures (the handle, a row being dragged, the drop line; light and dark, 1440 and 390 px) are taken when the run names a folder.
//! The data model step (`editor.rs`) calls it: it already has the collection whose fields are moved.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};
use std::time::Duration;

/// What the server answers in place of a save it refuses (a 503, "The server is busy. Try again in a moment."), in base64.
const BUSY: &str = "eyJ0aXRsZSI6IlNlcnZpY2UgVW5hdmFpbGFibGUiLCJzdGF0dXMiOjUwMywiZGV0YWlsIjoiVGhlIHNlcnZlciBpcyBidXN5LiBUcnkgYWdhaW4gaW4gYSBtb21lbnQuIiwiY29kZSI6IlNFUlZJQ0VfVU5BVkFJTEFCTEUiLCJlcnJvcnMiOltdfQ==";

/// The `data-id` of every row of the list, in the order the page draws them.
async fn drawn(a: &Admin, row: &str) -> Result<Vec<String>, String> {
    a.eval(&format!("[...document.querySelectorAll('[data-testid={row}]')].map(r => r.dataset.id)")).await
}

/// The names the API lists, from `path`, under `key` (`field` or `collection`).
async fn listed(t: &Target, token: &str, path: &str, key: &str) -> Vec<String> {
    let list = t.data(token, "GET", path, Value::Null).await;
    list.as_array()
        .map(|l| l.iter().filter_map(|f| f[key].as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// Wait until the API lists `want`, else say what it lists.
async fn wait_for(t: &Target, token: &str, (path, key): (&str, &str), want: &[String]) -> Result<(), String> {
    let mut now = vec![];
    for _ in 0..60 {
        now = listed(t, token, path, key).await;
        if now == want {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(format!("{path} lists {now:?}, wanted {want:?}"))
}

/// `list` with the item `from` put at the place `to`.
fn moved(list: &[String], from: &str, to: usize) -> Vec<String> {
    let mut next: Vec<String> = list.iter().filter(|n| *n != from).cloned().collect();
    next.insert(to.min(next.len()), from.to_string());
    next
}

/// The page draws the rows in `want` after a reload.
async fn reloaded(a: &Admin, page: &str, row: &str, want: &[String]) -> Result<(), String> {
    a.goto(page).await?;
    a.wait(&format!("[data-testid={row}]")).await?;
    let shown = drawn(a, row).await?;
    let shown: Vec<String> = shown.into_iter().filter(|n| want.contains(n)).collect();
    if shown != want {
        return Err(format!("{page} draws {shown:?} after a reload, wanted {want:?}"));
    }
    Ok(())
}

fn handle(name: &str) -> String {
    format!("[data-testid=sort-handle-{name}]")
}

fn row(kind: &str, name: &str) -> String {
    format!("[data-testid={kind}-row][data-id={name}]")
}

/// Focus the handle of `name` and press each of `keys`: Space picks the row up, an arrow moves it, Space drops it, Escape puts it back.
async fn keys(a: &Admin, name: &str, keys: &[&str]) -> Result<(), String> {
    a.wait(&handle(name)).await?;
    let js = format!("(() => {{ const h = document.querySelector('{}'); h.scrollIntoView({{ block: 'center' }}); h.focus(); return true; }})()", handle(name));
    a.eval::<bool>(&js).await?;
    for key in keys {
        a.press(key).await?;
    }
    Ok(())
}

/// What the screen reader is told last.
async fn said(a: &Admin) -> Result<String, String> {
    a.text("[data-testid=sort-live]").await
}

/// Wait until the page draws the rows of `kind` that are in `want` in that order.
async fn wait_drawn(a: &Admin, kind: &str, want: &[String]) -> Result<(), String> {
    let mut shown = vec![];
    for _ in 0..60 {
        shown = drawn(a, &format!("{kind}-row")).await?.into_iter().filter(|n| want.contains(n)).collect();
        if shown == want {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(format!("the page draws {shown:?}, wanted {want:?}"))
}

/// The fields of `coll` are dragged with the mouse and moved with the keyboard, and the order is kept after a reload. Gives what was done.
pub async fn fields(a: &Admin, t: &Target, token: &str, coll: &str) -> Result<String, String> {
    let api = format!("/fields/{coll}");
    let page = format!("/admin/model/{coll}");
    for f in ["summary", "notes"] {
        t.data(token, "POST", &api, json!({"field": f, "type": "text"})).await;
    }
    let start = listed(t, token, &api, "field").await;
    let last = start.last().cloned().unwrap_or_default();
    a.goto(&page).await?;
    a.wait(&handle(&last)).await?;
    // The handle of the key field is not there: it keeps the first place.
    if a.count(&handle("id")).await != 0 {
        return Err("the key field has a handle".into());
    }
    // The mouse: the last field is dragged onto the upper half of the second row.
    let second = start[1].clone();
    a.drag_onto(&handle(&last), &row("field", &second), (0.5, 0.25)).await?;
    let want = moved(&start, &last, 1);
    wait_for(t, token, (&api, "field"), &want).await?;
    reloaded(a, &page, "field-row", &want).await?;
    // The keyboard: Space picks the field at the third place up, an arrow moves it up one place, Space drops it.
    let third = want[2].clone();
    keys(a, &third, &["Space", "ArrowUp"]).await?;
    let told = said(a).await?;
    if !told.contains("moved to position 2 of") {
        return Err(format!("the screen reader was told \"{told}\" when a field moved up"));
    }
    a.press("Space").await?;
    let by_keys = moved(&want, &third, 1);
    wait_for(t, token, (&api, "field"), &by_keys).await?;
    reloaded(a, &page, "field-row", &by_keys).await?;
    // Escape puts a field back: nothing is saved.
    keys(a, &third, &["Space", "ArrowDown"]).await?;
    a.press("Escape").await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let told = said(a).await?;
    if !told.contains("Move cancelled") || listed(t, token, &api, "field").await != by_keys {
        return Err(format!("Escape did not put the field back: \"{told}\""));
    }
    let last = by_keys.last().cloned().unwrap_or_default();
    refused(a, t, token, ("field", &api, &by_keys), (&last, &by_keys[1])).await?;
    Ok(format!("a field was dragged to place 2 and moved with the keys, the order {by_keys:?} was kept after a reload, and a refused save put the old order back"))
}

/// A save the server refuses puts the order back and says why: `dragged` is dropped on the upper half of `onto`. `was` is the order of
/// the list of `kind` before, and `api` its address.
async fn refused(a: &Admin, t: &Target, token: &str, (kind, api, was): (&str, &str, &[String]), (dragged, onto): (&str, &str)) -> Result<(), String> {
    let key = if kind == "field" { "field" } else { "collection" };
    a.wait(&handle(dragged)).await?;
    let mut held = a.hold(api).await?;
    a.drag_onto(&handle(dragged), &row(kind, onto), (0.5, 0.25)).await?;
    let sent = a.one_held(&mut held).await;
    // The new order shows while the save is on its way.
    let meanwhile: Vec<String> = drawn(a, &format!("{kind}-row")).await?.into_iter().filter(|n| was.contains(n)).collect();
    a.refuse(held, 503, BUSY).await;
    if !sent {
        return Err("a drop sent no save".into());
    }
    if meanwhile == was {
        return Err(format!("the row did not move while the save was on its way: {meanwhile:?}"));
    }
    a.wait_toast("The order was not saved").await?;
    wait_drawn(a, kind, was).await?;
    let now: Vec<String> = listed(t, token, api, key).await.into_iter().filter(|n| was.contains(n)).collect();
    if now != was {
        return Err(format!("a refused save changed the order of the server: {now:?}"));
    }
    Ok(())
}

/// The collections: a handle drags one beside another (into its folder) and to the top (out of the folder), the keyboard moves one, the
/// order is kept after a reload, and a refused save puts it back. Gives what was done.
pub async fn collections(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    for name in ["drag_a", "drag_b"] {
        t.make_collection(token, json!({"collection": name, "fields": [{"field": "title", "type": "string"}]})).await?;
    }
    t.data(token, "PATCH", "/collections/drag_a", json!({"meta": {"group": "Dragged"}})).await;
    a.goto("/admin/model").await?;
    a.wait(&handle("drag_b")).await?;
    // Into the folder: b is dropped on the lower half of a, which is in the folder Dragged.
    a.drag_onto(&handle("drag_b"), &row("collection", "drag_a"), (0.5, 0.75)).await?;
    wait_group(t, token, "drag_b", "Dragged").await?;
    let folder = "[...document.querySelectorAll('[data-testid=collection-row][data-id=drag_b] .dimmed')].some(c => c.innerText.trim() === 'Dragged')";
    a.wait_until("the folder of drag_b in the list", folder).await?;
    handle_is_free(a, "drag_b", false).await?;
    // Out of the folder: b is dropped on the upper half of the first row.
    let first = drawn(a, "collection-row").await?.first().cloned().unwrap_or_default();
    a.drag_onto(&handle("drag_b"), &row("collection", &first), (0.5, 0.2)).await?;
    wait_group(t, token, "drag_b", "").await?;
    let now = listed(t, token, "/collections", "collection").await;
    if now.first().map(String::as_str) != Some("drag_b") {
        return Err(format!("drag_b was dropped at the top, the API lists {now:?}"));
    }
    reloaded(a, "/admin/model", "collection-row", &now).await?;
    // The keyboard: Space, one arrow down, Space.
    keys(a, "drag_b", &["Space", "ArrowDown"]).await?;
    a.press("Space").await?;
    let by_keys = moved(&now, "drag_b", 1);
    wait_for(t, token, ("/collections", "collection"), &by_keys).await?;
    handle_is_free(a, "drag_b", true).await?;
    reloaded(a, "/admin/model", "collection-row", &by_keys).await?;
    refused(a, t, token, ("collection", "/collections", &by_keys), ("drag_b", "drag_a")).await?;
    Ok("a collection was dragged into a folder and out of it, moved with the keys, kept its place after a reload, and a refused save put the old order back".into())
}

/// After a drop the handle of `name` can be pressed again at its new place: its tooltip (issue #511) did not stay behind and cover it. A drop
/// with the mouse shows no tooltip at all; one with the keys (`by_keys`) may, beside the handle.
async fn handle_is_free(a: &Admin, name: &str, by_keys: bool) -> Result<(), String> {
    // The handle gets the focus 60 ms after the drop, and the list is drawn again when the server has answered.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let js = format!("(() => {{ const h = document.querySelector('{}'), r = h.getBoundingClientRect(), t = document.querySelector('#icon-tooltip'); \
        const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
        return h.contains(hit) ? (t ? 'tip' : '') : 'covered by ' + (hit ? hit.outerHTML.slice(0, 120) : 'nothing'); }})()", handle(name));
    match a.eval::<String>(&js).await?.as_str() {
        "" => Ok(()),
        "tip" if by_keys => Ok(()),
        "tip" => Err(format!("a drop with the mouse left the tooltip of the handle of {name} on the page")),
        covered => Err(format!("the handle of {name} cannot be pressed after a drop: {covered}")),
    }
}

/// Wait until the API says the collection `name` is in the folder `group` (empty: none).
async fn wait_group(t: &Target, token: &str, name: &str, group: &str) -> Result<(), String> {
    let mut seen = Value::Null;
    for _ in 0..60 {
        seen = t.data(token, "GET", &format!("/collections/{name}"), Value::Null).await["meta"]["group"].clone();
        if seen.as_str().unwrap_or("") == group {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(format!("{name} is in the folder {seen}, wanted {group:?}"))
}
