//! Issue #1857: two collections with keys of 63 characters, the most a key has, are linked in the admin. The form names the link table and
//! its fields as the server makes them, nothing of it leaves the dialog at 390 and 1440 px, and the relation is made.
//! The closest step, `data-model` (`editor.rs`), links two collections with short keys in one long scenario of a blog; its names are
//! never cut.
//! The Indexes card of the link table has no Delete for the pair index, and says why (issue #1980).
//! The link table then keeps the key of its `link_order` (issue #1840): the panel of that field offers no rename, the panel of a link does.

use super::ui;
use crate::clean;
use crate::driver::Admin;
use crate::steps::files::library::shot;
use crate::target::{Request, Target};
use headla::libs::core::model::recipes::m2m::{junction_key, link_key};
use serde_json::{json, Value};

crate::steps::auto_step!("long-keys", 397, |c, r| {
    if let Some(admin) = c.admin {
        let (one, two) = keys();
        let link = junction_key(&one, &two, |_| None);
        let names = clean::Names {
            collections: &[link.as_str(), one.as_str(), two.as_str()],
            ..clean::Names::NONE
        };
        let fails = clean::as_admin(c.target, names, async |token| run(admin, c.target, token, [&one, &two, &link]).await).await;
        r.record_fails("long-keys", &fails, "two collections with keys of 63 characters were linked; the form named the link table as it was made, inside the dialog at 390 and 1440 px, and only the order of its links offers no rename");
    }
});

/// Two keys of 63 characters that share the first 60.
fn keys() -> (String, String) {
    let long = |end: &str| format!("{}{end}", "long_key_x".repeat(6));
    (long("one"), long("two"))
}

/// What of the relation form leaves the dialog or is wider than its own box; empty when nothing does.
const OUTSIDE: &str = "(() => { \
    const sketch = document.querySelector('[data-testid=relation-sketch]'); \
    const box = sketch.closest('[role=dialog]').getBoundingClientRect(); \
    const all = [sketch, ...sketch.querySelectorAll('.rel-box, .rel-name, .rel-field'), document.querySelector('[data-testid=relation-sentence]')]; \
    const wrong = all.filter(e => { const r = e.getBoundingClientRect(); return r.left < box.left || r.right > box.right || r.right > innerWidth || e.scrollWidth > e.clientWidth + 1; }); \
    return wrong.map(e => e.className + ' ' + e.textContent.slice(0, 20)).join(', '); })()";

async fn run(a: &Admin, t: &Target, token: &str, [one, two, link]: [&str; 3]) -> Result<(), String> {
    for name in [one, two] {
        let made = json!({"collection": name, "fields": [{"field": "title", "type": "string"}]});
        let made = Request::new("POST", "/collections").token(Some(token)).body(made);
        let answer = t.call(made).await;
        if answer.status != 200 {
            return Err(format!("a key of 63 characters answered {}: {}", answer.status, answer.text));
        }
    }
    a.goto(&format!("/admin/model/{one}")).await?;
    a.wait("[data-testid=fields-table]").await?;
    let (said, sql) = ui::relation(a, "m2m", two, None).await?;
    let fields = [link_key(one), link_key(two)];
    let expected = [link, &fields[0], &fields[1]];
    if let Some(missing) = expected.iter().find(|n| !said.contains(**n) || !sql.contains(&format!("\"{n}\""))) {
        return Err(format!("{missing} is not in the sentence \"{said}\" and the SQL {sql}"));
    }
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.eval::<bool>("(() => { document.querySelector('[data-testid=relation-sentence]').scrollIntoView({ block: 'end' }); return true; })()").await?;
        shot(a, &format!("long-keys-{w}")).await?;
        let outside: String = a.eval(OUTSIDE).await?;
        if !outside.is_empty() {
            return Err(format!("at {w} px this leaves the dialog: {outside}"));
        }
    }
    a.resize(1280, 800).await?;
    ui::save(a).await?;
    let made = t.data(token, "GET", &format!("/fields/{link}"), Value::Null).await;
    let made: Vec<&str> = made.as_array().into_iter().flatten().filter_map(|f| f["field"].as_str()).collect();
    if made != ["id", &fields[0], &fields[1], "link_order"] {
        return Err(format!("the link table has the fields {made:?}"));
    }
    link_order_keeps_its_key(a, link, &fields[0]).await?;
    pair_index_keeps_its_place(a, link).await
}

/// Scroll the panel of a field to its last part.
const PANEL_END: &str = "(() => { document.querySelector('[data-testid=field-modal] .modal-foot').previousElementSibling.scrollIntoView({ block: 'end' }); \
    const all = [...document.querySelectorAll('[data-testid=field-modal], [data-testid=field-modal] *')]; all.forEach(e => { if (e.scrollHeight > e.clientHeight + 1 && getComputedStyle(e).overflowY !== 'visible') e.scrollTop = e.scrollHeight; }); return true; })()";

/// The panel of the `link_order` of the link table `link` has no "Rename key", and the panel of its `field` has.
async fn link_order_keeps_its_key(a: &Admin, link: &str, field: &str) -> Result<(), String> {
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/model/{link}")).await?;
    for (key, renames) in [(field, 1), ("link_order", 0)] {
        let edit = format!("[data-testid=field-edit-{key}]");
        a.wait(&edit).await?;
        a.click(&edit).await?;
        a.wait("[data-testid=field-modal] [data-testid=field-save]").await?;
        let shown = a.count("[data-testid=field-modal] [data-testid=rename-section]").await;
        if shown != renames {
            return Err(format!("the panel of {key} has {shown} parts to rename it, not {renames}"));
        }
        if renames == 0 {
            // The end of the panel, where the panel of another field has the part "Rename key".
            for (w, h) in [(1440, 900), (390, 844)] {
                a.resize(w, h).await?;
                a.eval::<bool>(PANEL_END).await?;
                shot(a, &format!("link-order-panel-{w}")).await?;
            }
        }
        a.click("[data-testid=field-modal] .modal-foot .btn-default").await?;
        a.wait_until("the panel to close", "!document.querySelector('[data-testid=field-modal]')").await?;
    }
    a.resize(1280, 800).await
}

/// The Indexes card of the link table `link` lists the pair index of its two links with its reason and without `index-delete`.
async fn pair_index_keeps_its_place(a: &Admin, link: &str) -> Result<(), String> {
    a.goto(&format!("/admin/model/{link}")).await?;
    a.wait("[data-testid=index-row]").await?;
    let rows = a.count("[data-testid=index-row]").await;
    let (said, deletes) = (a.count("[data-testid=index-row] [data-testid=index-stays]").await, a.count("[data-testid=index-row] [data-testid=index-delete]").await);
    if rows != 1 || said != 1 || deletes != 0 {
        return Err(format!("the pair index of the link table has {rows} rows, {said} reasons and {deletes} Delete buttons, not 1, 1 and 0"));
    }
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        // The summary panel of the collection covers the card on a phone.
        a.eval::<bool>("(() => { const x = document.querySelector('[data-testid=aside-close]'); if (x) x.click(); return true; })()").await?;
        a.eval::<bool>("(() => { document.querySelector('[data-testid=indexes-table]').scrollIntoView({ block: 'center' }); return true; })()").await?;
        shot(a, &format!("pair-index-{w}")).await?;
        let cut: bool = a.eval("(() => { const e = document.querySelector('[data-testid=index-stays]'); const c = e.closest('.dt-cell'); return e.getBoundingClientRect().right > c.getBoundingClientRect().right + 1 || e.scrollHeight > e.clientHeight + 1 || c.scrollWidth > c.clientWidth + 1 || e.getBoundingClientRect().right > innerWidth; })()").await?;
        if cut {
            return Err(format!("at {w} px the reason for the pair index is cut off"));
        }
        // The fields read as labels, not keys, nothing is cut, and the cells of the row share one top line.
        let tidy: bool = a.eval("(() => { const row = document.querySelector('[data-testid=index-row]'); const f = row.querySelector('.index-fields > span'); const cells = [...row.querySelectorAll(':scope > .dt-cell')].filter(c => c.offsetParent && c.textContent.trim()); const tops = cells.map(c => c.querySelector('span').getBoundingClientRect().top); return !f.textContent.includes('_') && cells.every(c => { const s = c.querySelector('span'); return s.scrollWidth <= s.clientWidth + 1 && s.getBoundingClientRect().right <= c.getBoundingClientRect().right + 1; }) && Math.max(...tops) - Math.min(...tops) < 2; })()").await?;
        if !tidy {
            return Err(format!("at {w} px the pair index shows keys, cuts its fields or lines its cells up unevenly"));
        }
    }
    // The cell shows all it has to say: no tooltip repeats it.
    a.hover("[data-testid=index-stays]").await?;
    a.wait_until("the pointer on the reason", "!!document.querySelector('[data-testid=index-stays]:hover')").await?;
    a.settled().await?;
    if a.count("[data-testid=tooltip]").await != 0 {
        return Err("a tooltip repeats the fields of the pair index, which stand whole in their cell".into());
    }
    a.resize(1280, 800).await
}
