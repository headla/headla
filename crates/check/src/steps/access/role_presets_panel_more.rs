//! Parts of the "Fill in" block step (issue #1444), run after the parts of `role_presets_panel.rs`: a preset saved as null comes through a
//! save as it was and a new row with no value still holds Done; a refusal of the server is said under the row it is about and not in the
//! general alert; a link row picks the item from a list and saves its key.
//!
//! The closest step is `role-presets-panel` (`role_presets_panel.rs`), whose parts these are. They could not stay in its file, which
//! would pass 300 lines, and they need a grant that holds a preset before the panel opens, which its own parts do not make.

use super::role_presets_panel::open_edit;
use super::roles_keys::stored;
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

/// Save a grant of the role's edit of the articles through the API, with these presets.
async fn grant_with(t: &Target, token: &str, role: &str, presets: Value) -> Result<(), String> {
    let body = json!({"role": role, "collection": "articles", "privilege": "update", "presets": presets});
    let r = t.call(Request::new("POST", "/permissions").token(Some(token)).body(body)).await;
    match r.status {
        200 => Ok(()),
        s => Err(format!("the grant was refused with {s}: {}", r.text)),
    }
}

/// The grant the API holds now, as far as its presets go.
async fn presets_now(t: &Target, token: &str, role: &str) -> Value {
    stored(t, token, role).await.0["presets"].clone()
}

/// Is Done held (the panel marks it `aria-disabled`)?
async fn done_held(a: &Admin) -> Result<bool, String> {
    let held: String = a.eval("document.querySelector('[data-testid=panel-save]').getAttribute('aria-disabled') || ''").await?;
    Ok(held == "true")
}

/// A saved null preset stays through a save of another change; a new row with no value is still refused.
async fn null_kept(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<String, String> {
    grant_with(t, token, role, json!({"published_on": null})).await?;
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    open_edit(a).await?;
    a.wait("[data-testid=panel-fill-row-published_on]").await?;
    if done_held(a).await? || a.count("[data-testid=panel-fill-hint]").await != 0 {
        return Err("a saved null preset holds Done".into());
    }
    a.choose("[data-testid=panel-fill-add]", "views").await?;
    a.wait_until("the hint", "!!document.querySelector('[data-testid=panel-fill-hint]')").await?;
    if !done_held(a).await? {
        return Err("a new row with no value does not hold Done".into());
    }
    a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-remove-views]').click(), true)").await?;
    a.choose("[data-testid=panel-fill-add]", "status").await?;
    a.choose("[data-testid=field-status]", "published").await?;
    a.click("[data-testid=panel-save]").await?;
    let want = json!({"published_on": null, "status": "published"});
    for _ in 0..30 {
        if presets_now(t, token, role).await == want {
            // The cell counts both before the panel is opened again: it draws its rows from what the page has read.
            let note = "document.querySelector('[data-testid=level-articles-update-note]')?.innerText === '2 filled in'";
            a.wait_until("the cell to count both presets", note).await?;
            return Ok("a saved null preset came through a save of another row as null".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("the grant holds {}, not {want}", presets_now(t, token, role).await))
}

/// Every row puts its value control the same distance under its row's top (the date row too), and the panel scrolls to its end with the
/// last control (the picker that adds a field) clear of the card of the foot.
const MEASURE: &str = "(() => { const top = (e, r) => e.getBoundingClientRect().top - r.getBoundingClientRect().top; \
    const gaps = ['status', 'author', 'published_on'].map(k => { const r = document.querySelector(`[data-testid=panel-fill-row-${k}]`); \
        const c = r && r.querySelector('.select-box, .field-box, input'); return c ? top(c, r) : -1; }); \
    if (gaps.some(g => g < 0) || Math.max(...gaps) - Math.min(...gaps) > 1) return 'value controls start at ' + gaps.join(', ') + ' px under their rows'; \
    const body = document.querySelector('.modal.side .modal-body'); body.scrollTop = body.scrollHeight; \
    const last = document.querySelector('[data-testid=panel-fill-add]').closest('.select-box').getBoundingClientRect(); \
    const card = document.querySelector('.panel-summary').getBoundingClientRect(); \
    return last.bottom <= card.top + 0.5 ? 'ok' : 'the last control ends ' + (last.bottom - card.top) + ' px under the top of the card'; })()";

/// The block with a link row at two widths, and what must not happen to it: a cut-off word or a row over the edge of the panel.
async fn pictures(a: &Admin) -> Result<(), String> {
    let dir = crate::shots::review_dir(1444).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-row-author]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let over: bool = a.eval("(() => { const b = document.querySelector('[data-testid=panel-fill]'); return b.scrollWidth > b.clientWidth + 1 || [...b.querySelectorAll('.fill-mode, .label')].some(e => e.scrollWidth > e.clientWidth + 1); })()").await?;
        let seen: String = a.eval(MEASURE).await?;
        a.screenshot(&dir.join(format!("fill-in-link-{w}x{h}.png"))).await?;
        if seen != "ok" {
            a.resize(1280, 800).await?;
            return Err(format!("at {w} px the Fill in block is laid out unevenly: {seen}"));
        }
        if over {
            a.resize(1280, 800).await?;
            return Err(format!("at {w} px the link row runs over its block or cuts a word off"));
        }
    }
    a.resize(1280, 800).await
}

/// A refused preset is said under its row, and the general alert is left out; a link row saves the key of the item picked.
async fn refused_and_link(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<String, String> {
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=access-panel]')").await?;
    open_edit(a).await?;
    a.choose("[data-testid=panel-fill-add]", "views").await?;
    a.type_into("[data-testid=field-views]", "1.5").await?;
    a.click("[data-testid=panel-save]").await?;
    a.wait("[data-testid=panel-fill-refused-views]").await?;
    let general = a.count("[data-testid=error-alert]").await;
    if general != 0 {
        return Err("the refusal of a preset is also in the general alert".into());
    }
    let kept = presets_now(t, token, role).await;
    if kept != json!({"published_on": null, "status": "published"}) {
        return Err(format!("a refused save changed the presets: {kept}"));
    }
    a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-remove-views]').click(), true)").await?;
    a.choose("[data-testid=panel-fill-add]", "author").await?;
    a.choose("[data-testid=field-author]", "1").await?;
    pictures(a).await?;
    a.click("[data-testid=panel-save]").await?;
    let want = json!({"published_on": null, "status": "published", "author": 1});
    for _ in 0..30 {
        if presets_now(t, token, role).await == want {
            return Ok("a refused preset is said under its row with no general alert; a link row picks an item from a list and saves its key".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("the grant holds {}, not {want}", presets_now(t, token, role).await))
}

/// The control and the options of `articles.author` as they are now, so the step can put both back (the seed gives it `default_to_me`).
pub(super) async fn author_meta(t: &Target, token: &str) -> (Value, Value) {
    let meta = t.data(token, "GET", "/fields/articles/author", Value::Null).await["meta"].clone();
    (meta["control"].clone(), meta["control_options"].clone())
}

/// Write the control and the options of `articles.author`.
pub(super) async fn author_set(t: &Target, token: &str, (control, options): &(Value, Value)) -> Result<(), String> {
    let meta = json!({"meta": {"control": control, "control_options": options}});
    let set = t.send(Some(token), "PATCH", "/fields/articles/author", meta).await;
    match set.status {
        200 => Ok(()),
        s => Err(format!("PATCH /fields/articles/author answered {s}: {}", set.text)),
    }
}

/// Set the limit of the items the link `articles.author` lists (issue #1552), changing only `limit`.
async fn author_limit(t: &Target, token: &str, limit: u64) -> Result<(), String> {
    let (control, mut options) = author_meta(t, token).await;
    if !options.is_object() {
        options = json!({});
    }
    options["limit"] = json!(limit);
    author_set(t, token, &(control, options)).await
}

/// A block with no link row has no "Show more items" button, even when an unused link has more items than its limit; a link row whose list
/// is full has one, and an item that was not listed before can be chosen after it is pressed.
async fn more_items(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<String, String> {
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=access-panel]')").await?;
    author_limit(t, token, 1).await?;
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    open_edit(a).await?;
    a.wait("[data-testid=panel-fill-row-author]").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-remove-author]').click(), true)").await?;
    a.wait_until("the row to go", "!document.querySelector('[data-testid=panel-fill-row-author]')").await?;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    if a.count("[data-testid^=panel-fill-more]").await != 0 {
        return Err("a block with no link row offers \"Show more items\"".into());
    }
    a.choose("[data-testid=panel-fill-add]", "author").await?;
    a.wait("[data-testid=panel-fill-more-author]").await?;
    let dir = crate::shots::review_dir(1552).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-more-author]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        a.screenshot(&dir.join(format!("fill-in-more-{w}x{h}.png"))).await?;
        // The end of the panel too: every row down to the picker with its foot, clear of the card of the summary.
        a.eval::<bool>("(document.querySelector('.modal.side .modal-body').scrollTop = 1e6, true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        a.screenshot(&dir.join(format!("fill-in-more-end-{w}x{h}.png"))).await?;
    }
    a.resize(1280, 800).await?;
    a.click("[data-testid=panel-fill-more-author]").await?;
    let mut last = String::new();
    for _ in 0..30 {
        match a.choose("[data-testid=field-author]", "2").await {
            Ok(()) => break,
            Err(e) => last = e,
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    a.click("[data-testid=panel-save]").await?;
    for _ in 0..30 {
        if presets_now(t, token, role).await["author"] == json!(2) {
            return Ok("no \"Show more items\" without a link row; with a full list it loads more and an item beyond the first can be chosen".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("the grant holds {} and not author 2 ({last})", presets_now(t, token, role).await))
}

pub(super) async fn parts(a: &Admin, t: &Target, who: (&str, &str)) -> Result<String, String> {
    let one = null_kept(a, t, who).await?;
    let two = refused_and_link(a, t, who).await?;
    let before = author_meta(t, who.0).await;
    let three = more_items(a, t, who).await;
    let four = match three {
        Ok(_) => super::role_presets_panel_link::failed_read(a, t, who).await,
        Err(_) => Ok(String::new()),
    };
    // The control and its options go back as they were, also after a failure.
    author_set(t, who.0, &before).await?;
    Ok(format!("{one}; {two}; {}; {}", three?, four?))
}
