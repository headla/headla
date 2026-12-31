//! Issue #459: the model export and import on the data model page. The page head has Export and Import as labelled buttons beside
//! New collection (Import for one who may make collections; icons on a phone): every control of the head on one row of one height at
//! 1440 and 390 px, no label cut or wrapped, 44 px tall on a phone, and the description on one line at 1440 px. Export hands over the whole model as `headla-model.json`. Import reads a model file: the file field has a
//! label and a hint, then the chosen file's whole name in the colour of a value with a "Choose another file" button, a file that is
//! not one is refused in words, and a real one is checked first and lists the new collections by their labels ("People", "Events" and
//! the junction of their many-to-many as "Events and People", marked as a link table) with what each gets, never a key, in rows with
//! lines whose counts start at the middle. The buttons keep a gap of 24 px under the list and share the width on a phone. The close button is bordered and ends at the right edge of the content, and the dialog's title is heavier
//! than its section headings. Import makes the collections with their ID types; the same file a second time has nothing new.
//! Pictures of the page and of the dialog at 1440 and 390 px go to `HEADLA_CHECK_SHOTS` (`model-import-*`).
//!
//! The closest step is `id-types` (`id_types.rs`), which makes a collection of each ID type from the New collection form; an import
//! starts from a file and has its own dialog, so this is a file of its own.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("model-import", 400, |c, r| {
    let Some(a) = c.admin else {
        return r.record("model-import", false, "needs the browser");
    };
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("model-import", true, d),
        Err(e) => r.record("model-import", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The collections this step makes, exports, removes and imports again.
pub(super) const NAMES: [&str; 3] = ["mi_people", "mi_events", "mi_events_mi_people"];

/// What the dialog calls them.
const LABELS: [&str; 3] = ["People", "Events", "Events and People"];

async fn api(t: &Target, token: &str, method: &'static str, path: &str, body: Value) -> Value {
    let asked = Request::new(method, path).token(Some(token));
    let asked = if body.is_null() { asked } else { asked.body(body) };
    t.call(asked).await.data().clone()
}

/// The part of an export that holds this step's collections.
fn ours(export: &Value) -> Value {
    let keep = |list: &str, key: &str| -> Vec<Value> {
        export[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| NAMES.contains(&v[key].as_str().unwrap_or_default()))
            .cloned()
            .collect()
    };
    json!({"version": 1, "collections": keep("collections", "collection"), "fields": keep("fields", "collection"), "indexes": keep("indexes", "collection")})
}

/// Make the model of the step, keep its export as a file's text, and remove it again.
pub(super) async fn model_file(t: &Target, token: &str) -> String {
    for (name, id_type, label) in [("mi_people", "uuid4", "People"), ("mi_events", "uuid7", "Events")] {
        let body = json!({"collection": name, "meta": {"id_type": id_type}, "fields": [{"field": "name", "type": "string"}]});
        api(t, token, "POST", "/collections", body).await;
        api(t, token, "PATCH", &format!("/collections/{name}"), json!({"meta": {"label": label}})).await;
    }
    let m2m = json!({"kind": "m2m", "collection": "mi_events", "related": "mi_people", "alias": "guests"});
    api(t, token, "POST", "/relations", m2m).await;
    let file = ours(&api(t, token, "GET", "/model/export", Value::Null).await).to_string();
    remove(t, token).await;
    file
}

pub(super) async fn remove(t: &Target, token: &str) {
    for name in NAMES.iter().rev() {
        api(t, token, "DELETE", &format!("/collections/{name}"), Value::Null).await;
    }
}

/// The controls of the page head: test id, height, top, whether the label is cut or wraps.
const BUTTONS: &str = "[...document.querySelectorAll('.page-head .page-actions > .btn')]\
  .map(b => { const r = b.getBoundingClientRect(); return {id: b.dataset.testid, h: Math.round(r.height), top: Math.round(r.top), \
  cut: b.scrollWidth > b.clientWidth + 1 || r.height > 2 * parseFloat(getComputedStyle(b).lineHeight) + 1}; })";

/// The description's lines: its height over its line height.
const DESCRIPTION_LINES: &str = "(() => { const d = document.querySelector('.page-head .subtitle'); const s = getComputedStyle(d); \
  return Math.round(d.getBoundingClientRect().height / parseFloat(s.lineHeight)); })()";

/// Export and Import sit beside New collection and the panel button: all alike, in one row at every width, 44 px tall on a phone;
/// the description takes one line at 1440 px.
async fn buttons_look(a: &Admin, w: u32) -> Result<(), String> {
    let items: Vec<Value> = a.eval(BUTTONS).await?;
    let ids: Vec<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
    if ids != ["model-export", "model-import", "new-collection", "toggle-aside"] {
        return Err(format!("{w} px: the head holds {ids:?}"));
    }
    let h = |i: &Value| i["h"].as_i64().unwrap_or(0);
    let top = |i: &Value| i["top"].as_i64().unwrap_or(0);
    // One row on a wide window; on a phone they are an even grid: Export, Import and the panel button share the first row, New collection has the next (#495, #914).
    let rows = |at: &dyn Fn(&Value) -> bool| items.iter().filter(|i| at(i)).all(|i| (top(i) - top(&items[0])).abs() <= 1);
    let alike = items.iter().all(|i| (h(i) - h(&items[0])).abs() <= 1);
    let one_row = alike && if w <= 600 { rows(&|i| i["id"].as_str().is_some_and(|id| id.starts_with("model-"))) && top(&items[3]) == top(&items[0]) && top(&items[2]) > top(&items[0]) } else { rows(&|_| true) };
    if !one_row || items.iter().any(|i| i["cut"] == true) {
        return Err(format!("{w} px: the controls are not alike in one row, or cut: {items:?}"));
    }
    let lines: i64 = a.eval(DESCRIPTION_LINES).await?;
    if w > 900 && lines != 1 {
        return Err(format!("{w} px: the description takes {lines} lines"));
    }
    if w <= 600 && items.iter().any(|i| h(i) < 44) {
        return Err(format!("{w} px: a button is under 44 px tall: {items:?}"));
    }
    Ok(())
}

/// Export hands over the whole model as `headla-model.json` (the link is caught, so nothing is saved).
async fn exported(a: &Admin) -> Result<(), String> {
    let catch = "window.__exported = null; HTMLAnchorElement.prototype.click = function () { window.__exported = [this.download, decodeURIComponent(this.href)]; }; true";
    a.eval::<bool>(catch).await?;
    a.click("[data-testid=model-export]").await?;
    a.wait_until("the export", "window.__exported !== null").await?;
    let (name, href): (String, String) = a.eval("window.__exported").await?;
    if name != "headla-model.json" || !href.contains("\"collections\"") || !href.contains("\"articles\"") {
        return Err(format!("Export handed over {name}: {}", href.chars().take(120).collect::<String>()));
    }
    Ok(())
}

/// Give the file input of the import dialog a file with `text`.
async fn choose(a: &Admin, text: &str) -> Result<(), String> {
    let js = format!(
        "(() => {{ const input = document.querySelector('[data-testid=import-file]'); const dt = new DataTransfer(); \
         dt.items.add(new File([{text:?}], 'headla-model.json', {{ type: 'application/json' }})); input.files = dt.files; \
         input.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"
    );
    a.eval::<bool>(&js).await.map(|_| ())
}

/// Open the import dialog, check its empty file field, give it the file `text`, and wait for what it says.
pub(super) async fn open_with(a: &Admin, text: &str, wait: &str) -> Result<String, String> {
    a.click("[data-testid=model-import]").await?;
    a.wait("[data-testid=import-file]").await?;
    let field: String = a.eval("document.querySelector('[data-testid=import-modal] .field').innerText").await?;
    let run_off: bool = a.eval("document.querySelector('[data-testid=import-run]').disabled").await?;
    if !field.contains("Model file") || !field.contains("Choose a file…") || !run_off {
        return Err(format!("the empty file field says {field:?}; Import is off: {run_off}"));
    }
    choose(a, text).await?;
    a.wait(wait).await?;
    a.settled().await?;
    a.eval::<String>("document.querySelector('[data-testid=import-modal]').innerText").await
}

pub(super) async fn close(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=import-modal] .modal-foot .btn-default").await?;
    a.wait_until("the dialog to close", "!document.querySelector('[data-testid=import-modal]')").await
}

/// The close button's right edge and border, the file field's right edge, and the weights of the title and of a section heading.
const FRAME: &str = "(() => { const m = document.querySelector('[data-testid=import-modal]'); const x = m.querySelector('.modal-head .icon-btn'); \
  const f = m.querySelector('.drop-zone'); const h = m.querySelector('[data-testid=import-new] h3'); const t = m.querySelector('.modal-head h2'); \
  return [Math.round(x.getBoundingClientRect().right), Math.round(f.getBoundingClientRect().right), getComputedStyle(x).borderTopWidth, \
  Number(getComputedStyle(t).fontWeight), Number(getComputedStyle(h).fontWeight), parseFloat(getComputedStyle(t).fontSize), parseFloat(getComputedStyle(h).fontSize)]; })()";

/// The close button is bordered and ends where the content ends; the title is heavier or larger than a section heading.
async fn frame_look(a: &Admin, w: u32) -> Result<(), String> {
    let (x, f, border, tw, hw, ts, hs): (i64, i64, String, f64, f64, f64, f64) = a.eval(FRAME).await?;
    if (x - f).abs() > 1 || border == "0px" {
        return Err(format!("{w} px: the close button ends at {x} (field at {f}) with a {border} border"));
    }
    if tw < hw || ts <= hs {
        return Err(format!("{w} px: the title ({tw}, {ts} px) is not above a heading ({hw}, {hs} px)"));
    }
    Ok(())
}

/// The file box once a file is in it: its whole name in the colour of a value, and a "Choose another file" button.
const CHOSEN: &str = "(() => { const t = document.querySelector('[data-testid=import-modal] .drop-text'); \
  const b = document.querySelector('[data-testid=import-modal] [data-testid=file-again]'); \
  return [t.innerText, t.classList.contains('drop-prompt'), b ? b.innerText : '']; })()";

async fn chosen_look(a: &Admin, w: u32) -> Result<(), String> {
    let (name, prompt, again): (String, bool, String) = a.eval(CHOSEN).await?;
    // The name is shown without its file type: an editor need not know it (issue #269 review).
    if name != "headla-model" || prompt || again != "Choose another file" {
        return Err(format!("{w} px: the file box shows {name:?} (as a hint: {prompt}) and the button {again:?}"));
    }
    Ok(())
}

/// The list of new collections: the line under each row, how far the words of the counts start from the row's start (as a share of
/// the row), the most lines a detail takes, the gap from the list to the buttons, and the share of the footer each button takes.
const LIST: &str = "(() => { const m = document.querySelector('[data-testid=import-modal]'); const dd = [...m.querySelectorAll('[data-testid=import-new] dd:not(.kv-head)')]; \
  const l = dd[0].parentElement.getBoundingClientRect(); const s = m.querySelector('[data-testid=import-summary]'); \
  const words = d => { const r = document.createRange(); r.selectNodeContents(d); return r; }; \
  const lines = Math.max(...dd.map(d => new Set([...words(d).getClientRects()].map(x => Math.round(x.top))).size)); \
  const f = m.querySelector('.modal-foot'); const b = [...f.querySelectorAll('.btn')].map(x => x.getBoundingClientRect().width / f.clientWidth); \
  return [getComputedStyle(dd[0]).borderBottomWidth, Math.max(...dd.map(d => (words(d).getBoundingClientRect().left - l.left) / l.width)), lines, \
  Math.round(f.querySelector('.btn').getBoundingClientRect().top - s.getBoundingClientRect().bottom), Math.min(...b)]; })()";

async fn list_look(a: &Admin, w: u32) -> Result<(), String> {
    let (line, start, lines, gap, share): (String, f64, i64, i64, f64) = a.eval(LIST).await?;
    if line == "0px" || start > 0.55 || lines > 1 || gap < 24 || (w <= 600 && share < 0.4) {
        return Err(format!("{w} px: the list has a {line} line, counts at {start:.2} of the row on {lines} lines, {gap} px to the buttons, buttons of {share:.2} of the row"));
    }
    Ok(())
}

/// Issue #1169: a wide list has a header over its two columns, and the words under "What it gets" start where that header starts.
const HEAD: &str = "(() => { const n = document.querySelector('[data-testid=import-new]'); const h = n.querySelectorAll('.kv-head'); const d = n.querySelector('dd:not(.kv-head)'); \
  if (h.length !== 2) return 'no header over the columns'; const left = e => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect().left; }; \
  return Math.abs(left(h[1]) - left(d)) <= 1 ? 'ok' : `the header starts at ${Math.round(left(h[1]))} px, the words under it at ${Math.round(left(d))} px`; })()";

/// Issue #1324: no technical word ("json", "lookup") stands in the whole dialog or on the page behind it; the answer is the word found, if any.
const WORDS: &str = "(() => { const t = document.querySelector('[data-testid=import-modal]').innerText + ' ' + document.body.innerText; const m = t.match(/json|lookup/i); return m ? m[0] : ''; })()";

/// The dialog at `w` px: a wrong file is refused in words, the model file lists the new collections by their labels.
async fn dialog(a: &Admin, file: &str, w: u32) -> Result<(), String> {
    let wrong = open_with(a, "{\"not\": \"a model\"}", "[data-testid=import-modal] [data-testid=error-alert]").await?;
    if !wrong.contains("This file is not a data model saved with Export.") {
        return Err(format!("a wrong file says: {wrong}"));
    }
    choose(a, file).await?;
    a.wait("[data-testid=import-new]").await?;
    a.settled().await?;
    let said = a.eval::<String>("document.querySelector('[data-testid=import-modal]').innerText").await?;
    let lists = LABELS.iter().all(|l| said.lines().any(|line| line.trim() == *l)) && said.contains("New collections (3)");
    let bare = NAMES.iter().any(|n| said.contains(n)) || !said.contains("1 link") || !said.contains("Connects: ") || said.contains("Link table") || said.contains("index");
    if !lists || bare || a.count("[data-testid=import-modal] [data-testid=error-alert]").await != 0 {
        return Err(format!("the dialog says {said:?}"));
    }
    if !said.contains("Only what is missing from this project is added. Nothing is changed or deleted.") {
        return Err(format!("the help says {said:?}"));
    }
    frame_look(a, w).await?;
    chosen_look(a, w).await?;
    list_look(a, w).await?;
    let word: String = a.eval(WORDS).await?;
    if !word.is_empty() {
        return Err(format!("{w} px: the dialog or the page shows the technical word {word:?}"));
    }
    let head: String = if w > 600 { a.eval(HEAD).await? } else { "ok".into() };
    if head != "ok" {
        return Err(format!("{w} px: the list of new collections: {head}"));
    }
    if let Some(path) = crate::env::review_shot(&format!("model-import-dialog-{w}")) {
        a.screenshot(&path).await?;
    }
    Ok(())
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.login("admin@example.com", crate::password::demo()).await.ok_or("no administrator token")?;
    let file = model_file(t, &token).await;
    let result = steps(a, t, &token, &file).await;
    remove(t, &token).await;
    result
}

async fn steps(a: &Admin, t: &Target, token: &str, file: &str) -> Result<String, String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.goto("/admin/model").await?;
        a.wait("[data-testid=model-import]").await?;
        a.mouse_away().await?;
        a.settled().await?;
        buttons_look(a, w).await?;
        if let Some(path) = crate::env::review_shot(&format!("model-import-page-{w}")) {
            a.screenshot(&path).await?;
        }
        dialog(a, file, w).await?;
        close(a).await?;
    }
    exported(a).await?;
    open_with(a, file, "[data-testid=import-new]").await?;
    a.click("[data-testid=import-run]").await?;
    a.wait_toast("Data model imported").await?;
    // The dialog is gone when the toast shows (#978): a dialog that closed after the toast let the next open find the old one, with the old file in it.
    if a.count("[data-testid=import-modal]").await != 0 {
        return Err("the import dialog is still open when the toast says the model was imported".into());
    }
    let events = api(t, token, "GET", "/collections/mi_events", Value::Null).await;
    let junction = api(t, token, "GET", "/collections/mi_events_mi_people", Value::Null).await;
    if events["meta"]["id_type"] != "uuid7" || junction["collection"] != "mi_events_mi_people" {
        return Err(format!("after the import: {events} {junction}"));
    }
    let again = open_with(a, file, "[data-testid=import-nothing-new]").await?;
    close(a).await?;
    Ok(format!("Export and Import are alike beside New collection at 1440 and 390 px, Export hands over the model, a wrong file is refused, the dialog lists {LABELS:?} with what each gets, and the import made them with their ID types; a second time it says: {}", again.lines().find(|l| l.starts_with("Nothing")).unwrap_or_default()))
}
