//! The kinds Image and File (issue #1379): the sheet of a new field offers them, one step makes the field and its link to the files, and the
//! file chooser of the item form takes a picture that is uploaded in it. The step adds an Image field "Banner" to a collection of its own,
//! checks what is stored (the link to `files`, the control `image`), opens the new item, uploads a picture from the chooser, sees that a search
//! with no match still says so, chooses the picture, saves, and reads the picture back through the item. Pictures at 1440 and 390 px.
//! The chooser is opened with the list of files answered as empty (the demo always has its cover pictures, and the step must not delete them):
//! it says "No pictures yet", and the picture is uploaded from that state, at 1440 and 390 px.

use crate::driver::{Admin, Scratch};
use crate::report::Report;
use crate::target::Target;
use crate::steps::items::form_changes::shot;
use serde_json::{json, Value};

crate::steps::auto_step!("image-field-kind", 386, |c, r| {
    if let Some(admin) = c.admin {
        image_field_kind(admin, c.target, r).await;
    }
});

const COLLECTION: &str = "image_things";
const CHOOSE: &str = "[data-testid=field-banner-choose]";

/// Answer every read of the file list as empty, as a project with no file would (the page's own `fetch` is wrapped; uploads go through).
const NO_FILES: &str = "(() => { const f = window.fetch; window.fetch = (r, o) => { const u = String((r && r.url) || r); const m = ((o && o.method) || (r && r.method) || 'GET').toUpperCase(); if (m === 'GET' && /\\/files\\?/.test(u)) return Promise.resolve(new Response(JSON.stringify({data: [], meta: {matching: 0}}), {status: 200, headers: {'content-type': 'application/json'}})); return f(r, o); }; return true; })()";

/// Hold back every read of the file list until `__release()` is called (on top of `NO_FILES`, which answers it as empty).
const HOLD_FILES: &str = "(() => { const f = window.fetch; window.__held = []; window.fetch = (r, o) => { const u = String((r && r.url) || r); const m = ((o && o.method) || (r && r.method) || 'GET').toUpperCase(); if (m === 'GET' && /\\/files\\?/.test(u)) return new Promise(done => window.__held.push(() => done(f(r, o)))); return f(r, o); }; window.__release = () => { window.__held.splice(0).forEach(go => go()); return true; }; return true; })()";

const EMPTY: &str = "(document.querySelector('[data-testid=file-chooser-empty]')?.innerText || '')";

/// Clearing a search that had no match: while the answer to the cleared search is on its way, the list shown still belongs to the old
/// search, so the text keeps saying "No file matches"; once the answer comes it says "No pictures yet" (issue #1379, the empty text follows the
/// shown answer, not the box).
async fn cleared_search_waits_for_its_answer(a: &Admin) -> Result<(), String> {
    a.eval::<bool>(HOLD_FILES).await?;
    a.set_value("[data-testid=file-chooser-search]", "").await?;
    a.wait_until("the request of the cleared search", "window.__held.length > 0").await?;
    let waiting = a.eval::<String>(EMPTY).await?;
    if !waiting.contains("No file matches") {
        return Err(format!("while the answer of the cleared search is on its way the text says {waiting:?}, not that no file matches"));
    }
    a.eval::<bool>("window.__release()").await?;
    a.wait_until("the text of the cleared search", &format!("{EMPTY}.includes('No pictures yet')")).await
}

/// The chooser of a project with no file says what to do, in words an editor reads.
async fn says_no_pictures_yet(a: &Admin) -> Result<(), String> {
    a.wait("[data-testid=file-chooser-empty]").await?;
    let said = a.text("[data-testid=file-chooser-empty]").await?;
    if !said.contains("No pictures yet") || !said.contains("chosen at once") || said.contains("pick it here") {
        return Err(format!("the chooser with no picture says {said:?}"));
    }
    let title = a.text("[data-testid=file-chooser] h2, [data-testid=file-chooser] [role=heading]").await.unwrap_or_default();
    if !title.contains("Choose a picture") {
        return Err(format!("the title of the picture chooser says {title:?}"));
    }
    Ok(())
}

/// Add the field by its kind: no data type and no collection to pick.
async fn add_image_field(a: &Admin) -> Result<(), String> {
    a.goto(&format!("/admin/model/{COLLECTION}")).await?;
    a.wait("[data-testid=fields-table]").await?;
    a.click("[data-testid=new-field]").await?;
    a.wait("[data-testid=field-kind]").await?;
    a.choose("[data-testid=field-kind]", "c:image").await?;
    a.type_into("[data-testid=field-label]", "Banner").await?;
    let target = a.text("[data-testid=relation-target]").await?;
    if !target.contains("Files") {
        return Err(format!("the Image kind did not point at the files: the target says {target:?}"));
    }
    shot(a, "image-kind-sheet-1440").await?;
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await
}

/// What the API holds for the new field: a link to the files, edited with the image control, and its relation.
async fn stored(t: &Target, token: &str) -> Result<(), String> {
    let f = t.data(token, "GET", &format!("/fields/{COLLECTION}/banner"), Value::Null).await;
    let wanted = (json!("files"), json!("image"));
    let got = (f["schema"]["foreign_key_table"].clone(), f["meta"]["control"].clone());
    if got != wanted {
        return Err(format!("the field is stored as {got:?}, not {wanted:?}: {f}"));
    }
    let relations = t.data(token, "GET", "/relations", Value::Null).await.to_string();
    if !relations.contains(COLLECTION) || !relations.contains("banner") {
        return Err("the field has no relation to the files".into());
    }
    Ok(())
}

/// A new item, its chooser opened on a project with no file: it says "No pictures yet".
async fn open_empty_chooser(a: &Admin) -> Result<(), String> {
    a.goto(&format!("/admin/content/{COLLECTION}/new")).await?;
    a.wait(CHOOSE).await?;
    a.type_into("[data-testid=field-title]", "With a banner").await?;
    a.eval::<bool>(NO_FILES).await?;
    let label = a.text(CHOOSE).await?;
    if !label.contains("Choose picture") {
        return Err(format!("the button of an Image field says {label:?}"));
    }
    a.click(CHOOSE).await?;
    a.wait("[data-testid=file-chooser]").await?;
    says_no_pictures_yet(a).await
}

/// Remove has the border, the ground and the height of the button beside it (issue #1522).
const ALIKE: &str = "(() => { const g = t => { const e = document.querySelector(`[data-testid=field-banner-${t}]`), c = getComputedStyle(e); return [c.borderTopWidth, c.borderTopColor, c.backgroundColor, e.offsetHeight, e.offsetTop].join(); }; return g('choose') === g('remove'); })()";

/// The chooser: a search with no match says so; from the empty chooser a picture is uploaded and chosen at once.
async fn choose_from_chooser(a: &Admin) -> Result<(), String> {
    open_empty_chooser(a).await?;
    a.type_into("[data-testid=file-chooser-search]", "zzzz-nothing").await?;
    a.wait_until("the answer of a search with no match", "(document.querySelector('[data-testid=file-chooser-empty]')?.innerText || '').includes('No file matches')").await?;
    cleared_search_waits_for_its_answer(a).await?;
    open_empty_chooser(a).await?;
    shot(a, "image-kind-chooser-empty-1440").await?;
    let picture = Scratch::write_bytes("selftest-banner.png", &headla_testkit::pictures::striped())?;
    a.choose_file("[data-testid=media-file-input]", picture.path()).await?;
    a.wait_until(
        "the picture chosen",
        "document.querySelector('[data-testid=file-chooser]') === null && !!document.querySelector('[data-testid=field-banner-name]') && !document.querySelector('[data-testid=field-banner-name]').dataset.placeholder",
    )
    .await?;
    drop(picture);
    let alike: bool = a.eval(ALIKE).await?;
    if !alike {
        return Err("Remove and Change picture do not look like two buttons of one row".into());
    }
    shot(a, "image-kind-chosen-1440").await
}

/// The same chooser at phone width: it fits the screen and its buttons are touch targets.
async fn at_phone(a: &Admin) -> Result<(), String> {
    a.at_phone(async || {
        a.goto(&format!("/admin/content/{COLLECTION}/new")).await?;
        a.wait(CHOOSE).await?;
        a.eval::<bool>(NO_FILES).await?;
        a.click(CHOOSE).await?;
        a.wait("[data-testid=file-chooser]").await?;
        says_no_pictures_yet(a).await?;
        let fits: bool = a.eval("document.documentElement.scrollWidth <= innerWidth").await?;
        let small: i64 = a
            .eval("[...document.querySelectorAll('[data-testid=file-chooser] button, [data-testid=file-chooser] .drop-again')].filter(b => b.offsetWidth > 0 && b.getBoundingClientRect().height < 44).length")
            .await?;
        shot(a, "image-kind-chooser-empty-390").await?;
        if !fits || small != 0 {
            return Err(format!("at 390 px the chooser {} and {small} buttons are under 44 px high", if fits { "fits" } else { "is wider than the screen" }));
        }
        Ok(())
    })
    .await
}

async fn saved_item(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    choose_from_chooser(a).await?;
    a.click("[data-testid=save]").await?;
    a.wait_until("the item saved", "location.pathname === '/admin/content/image_things'").await?;
    let read = t.data(token, "GET", &format!("/items/{COLLECTION}?fields=title,banner.filename"), Value::Null).await;
    let name = read[0]["banner"]["filename"].as_str().unwrap_or_default().to_string();
    if name != "selftest-banner.png" {
        return Err(format!("the saved item holds the picture {name:?}: {read}"));
    }
    // The list shows what the field holds: the picture's name, not its number.
    a.wait_until("the picture's name in the list", "document.querySelector('main, body').innerText.includes('selftest-banner')").await?;
    Ok(())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let fields = json!([{"field": "title", "type": "string"}]);
    t.data(&token, "POST", "/collections", json!({"collection": COLLECTION, "fields": fields})).await;
    let result = async {
        add_image_field(a).await.map_err(|e| format!("adding the field: {e}"))?;
        stored(t, &token).await.map_err(|e| format!("what is stored: {e}"))?;
        saved_item(a, t, &token).await.map_err(|e| format!("the item: {e}"))?;
        at_phone(a).await.map_err(|e| format!("the phone: {e}"))?;
        Ok("an Image field was made by picking its kind (the field and its link to the files in one request); a picture was uploaded from the chooser, chosen, saved and read back".into())
    }
    .await;
    t.data(&token, "DELETE", &format!("/collections/{COLLECTION}"), Value::Null).await;
    // The picture the step uploaded is removed again.
    let files = t.data(&token, "GET", "/files?search=selftest-banner&fields=id", Value::Null).await;
    for f in files.as_array().cloned().unwrap_or_default() {
        t.data(&token, "DELETE", &format!("/files/{}", f["id"]), Value::Null).await;
    }
    result
}

pub(crate) async fn image_field_kind(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("image-field-kind", true, d),
        Err(e) => {
            let said = a
                .eval::<String>("(document.querySelector('[role=dialog]') || document.body).innerText.replace(/\\s+/g, ' ').slice(0, 600)")
                .await
                .unwrap_or_default();
            r.record(
                "image-field-kind",
                false,
                format!("{e} (at {}; the page says: {said}; the console: {:?})", a.path().await, a.console_errors()),
            )
        }
    }
}
