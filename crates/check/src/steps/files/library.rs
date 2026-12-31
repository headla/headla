//! Issue #3 in the browser: the media library at `/admin/files`. Three files uploaded through the API show in the grid (the picture is drawn, fetched with
//! the sign-in token), and so is one of too many pixels to be resized (issue #287: its original), the list view and the search find a file by name, the details of a file show its name and save a new title, and Delete
//! (after the question) takes the file away. The files this step makes are removed again.

use super::api::{get, picture, upload};
use super::open_file::shot_whole;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Response, Target};
use headla_testkit::pictures::LARGE_WEBP;
use serde_json::json;

crate::steps::auto_step!("media-library", 398, |c, r| {
    if let Some(admin) = c.admin {
        media_library(admin, c.target, r).await;
    }
});

const GRID: &str = "[data-testid=media-grid]";
const LIST: &str = "[data-testid=media-list]";

/// A picture of the grid that has been drawn.
const DRAWN: &str = "[...document.querySelectorAll('[data-testid=media-grid] img')].some(i => i.complete && i.naturalWidth > 0 && i.offsetWidth > 0)";

/// What the pictures of the grid are, for the message of a step that did not see one drawn: how many there are, and for each its address,
/// whether it finished and its size. (A picture that the page may not show, or that does not decode, finishes with a size of 0.)
const PICTURES: &str = "JSON.stringify([...document.querySelectorAll('[data-testid=media-grid] img, [data-testid=media-grid] .asset-missing, [data-testid=media-grid] .asset-loading')].map(i => i.tagName === 'IMG' ? [i.src.slice(0, 40), i.complete, i.naturalWidth, i.offsetWidth] : i.className))";

/// The different sizes of the thumbnails of the grid, a space between them: one size when a document's icon fills its tile as a picture does.
const THUMBS: &str = "[...new Set([...document.querySelectorAll('[data-testid=media-grid] .media-thumb')].map(e => Math.round(e.offsetWidth) + 'x' + Math.round(e.offsetHeight)))].join(' ')";

/// The heights (rounded) of the search box and of the two view buttons, a space between them: one height when the controls of the row match.
const TOOLBAR_HEIGHTS: &str = "[...new Set(['[data-testid=media-search]', '[data-testid=media-view-grid]', '[data-testid=media-view-list]'].map(s => Math.round(document.querySelector(s).getBoundingClientRect().height)))].join(' ')";

/// The empty space, in pixels, between the right edge of the last tile of the grid and the left edge of the details panel (the cards use the room).
const GAP_TO_DETAILS: &str = "Math.round(document.querySelector('[data-testid=media-details]').getBoundingClientRect().left - Math.max(...[...document.querySelectorAll('[data-testid=media-grid] > li')].map(e => e.getBoundingClientRect().right)))";

/// The widest card of the grid, in pixels (rounded).
const CARD_WIDTH: &str = "Math.max(...[...document.querySelectorAll('[data-testid=media-grid] > li')].map(e => Math.round(e.getBoundingClientRect().width)))";

/// The widest empty space, in pixels, between two cards that stand side by side: the cards are packed, with the panel open too.
const GAP_BETWEEN: &str = "(r => Math.max(0, ...r.slice(1).map((c, i) => c.top === r[i].top ? Math.round(c.left - r[i].right) : 0)))([...document.querySelectorAll('[data-testid=media-grid] > li')].map(e => e.getBoundingClientRect()))";

/// The borders of the two view buttons, a space between them: one look when the unselected button is as framed as the selected one.
const SWITCH_BORDERS: &str = "[...new Set(['[data-testid=media-view-grid]', '[data-testid=media-view-list]'].map(s => getComputedStyle(document.querySelector(s)).borderTopWidth))].join(' ')";

/// The grid with one match is a card no wider than 272 px (a 1440 px window does not make one giant square), then the search is cleared.
async fn one_match_card(a: &Admin, w: u32) -> Result<(), String> {
    a.type_into("[data-testid=media-search]", "Library notes").await?;
    a.wait_until("one card", &format!("document.querySelectorAll('{GRID} > li').length === 1")).await?;
    let width: i64 = a.eval(CARD_WIDTH).await?;
    if width > 272 {
        return Err(format!("the one card of a search is {width} px wide at {w} px"));
    }
    // The driver only appends to the box, so the page is loaded again to clear the search.
    a.goto("/admin/files").await?;
    a.wait(GRID).await?;
    a.wait_until("all cards", &format!("document.querySelectorAll('{GRID} > li').length > 1")).await
}

/// The cards stand side by side with the gap of the grid (16 px) and no more.
async fn packed(a: &Admin, w: u32) -> Result<(), String> {
    match a.eval::<i64>(GAP_BETWEEN).await? {
        0..=20 => Ok(()),
        gap => Err(format!("two cards stand {gap} px apart at {w} px")),
    }
}

/// The files the step uses: (the picture's key, the document's key, the key of a picture too large to be resized).
async fn make(t: &Target, token: &str) -> Result<(i64, i64, i64), String> {
    let pic = upload(t, Some(token), "Library picture.png", &picture()).await;
    let doc = upload(
        t,
        Some(token),
        "Library notes.pdf",
        b"%PDF-1.7 a small document",
    )
    .await;
    let large = upload(t, Some(token), "Library large photo.webp", LARGE_WEBP).await;
    let id = |r: &Response| r.data()["id"].as_i64();
    match (id(&pic), id(&doc), id(&large)) {
        (Some(p), Some(d), Some(l)) => Ok((p, d, l)),
        _ => Err(format!(
            "the files could not be uploaded: {} {} {}",
            pic.text, doc.text, large.text
        )),
    }
}

/// Both files are in the grid, the picture is drawn, and the list shows them too.
async fn views(a: &Admin, ids: (i64, i64, i64)) -> Result<String, String> {
    a.goto("/admin/files").await?;
    a.wait(GRID).await?;
    a.wait_until("the two files", &format!("!!(document.querySelector('[data-testid=file-{}]') && document.querySelector('[data-testid=file-{}]'))", ids.0, ids.1)).await?;
    if let Err(e) = a.wait_until("the picture drawn", DRAWN).await {
        let seen: String = a.eval(PICTURES).await.unwrap_or_default();
        return Err(format!("{e}: the pictures of the grid are {seen}"));
    }
    too_large_to_resize(a, ids.2).await?;
    a.click("[data-testid=media-view-list]").await?;
    a.wait(LIST).await?;
    let pressed: String = a
        .eval(
            "document.querySelector('[data-testid=media-view-list]').getAttribute('aria-pressed')",
        )
        .await?;
    if pressed != "true" {
        return Err(format!("the list view button says aria-pressed {pressed}"));
    }
    Ok("both files are in the grid, the picture is drawn, one too large to be resized is drawn from its original, and the list view shows them".into())
}

/// The picture of 7300 pixels across is drawn from its original in the grid and in its details, at both widths; with `HEADLA_CHECK_SHOTS` set
/// each is saved for a review.
async fn too_large_to_resize(a: &Admin, id: i64) -> Result<(), String> {
    let tile = format!("[data-testid=file-{id}]");
    let whole = |of: &str| {
        format!("(i => !!i && i.complete && i.naturalWidth === 7300)(document.querySelector('{of}'))")
    };
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.wait_until("the original in the grid", &whole(&format!("{tile} img")))
            .await?;
        shot(a, &format!("library-grid-{w}")).await?;
        let sizes: String = a.eval(THUMBS).await?;
        if sizes.contains(' ') {
            return Err(format!("the thumbnails at {w} px differ in size: {sizes}"));
        }
        let heights: String = a.eval(TOOLBAR_HEIGHTS).await?;
        if heights.contains(' ') {
            return Err(format!("the search box and the view buttons at {w} px differ in height: {heights}"));
        }
        let borders: String = a.eval(SWITCH_BORDERS).await?;
        if borders.contains(' ') {
            return Err(format!("the two view buttons at {w} px differ in border: {borders}"));
        }
        packed(a, w).await?;
        one_match_card(a, w).await?;
        a.click(&tile).await?;
        a.wait("[data-testid=media-details]").await?;
        packed(a, w).await?;
        if w >= 900 {
            let gap: i64 = a.eval(GAP_TO_DETAILS).await?;
            if gap > 40 {
                return Err(format!("the grid leaves {gap} px empty before the details at {w} px"));
            }
        }
        a.wait_until("the original in the details", &whole("img[data-testid=media-preview]"))
            .await?;
        shot_whole(a, (w, h), &format!("library-details-{w}")).await?;
        a.click("[data-testid=media-details-close]").await?;
    }
    a.resize(1280, 800).await
}

pub(crate) async fn shot(a: &Admin, name: &str) -> Result<(), String> {
    if let Some(file) = crate::env::review_shot(name) {
        a.settled().await?;
        a.screenshot(&file).await?;
    }
    Ok(())
}

/// The search finds the document by its name and nothing else.
async fn searching(a: &Admin) -> Result<String, String> {
    a.type_into("[data-testid=media-search]", "Library notes")
        .await?;
    a.wait_until(
        "one row",
        &format!("document.querySelectorAll('{LIST} tbody tr').length === 1"),
    )
    .await?;
    let text = a.text(&format!("{LIST} tbody")).await?;
    if !text.contains("Library notes") {
        return Err(format!("the search found {text:?}"));
    }
    Ok("the search finds a file by its name".into())
}

/// The details show the name, and a new title and name are saved (the API holds them); the name gets the ending of the file's type (issue #1494).
async fn details(a: &Admin, t: &Target, token: &str, doc: i64) -> Result<String, String> {
    a.click(&format!("[data-testid=file-{doc}]")).await?;
    a.wait("[data-testid=media-details]").await?;
    let name: String = a
        .eval("document.querySelector('[data-testid=media-filename]').value")
        .await?;
    if name != "Library notes.pdf" {
        return Err(format!("the details show the name {name:?}"));
    }
    // The caret goes to the end first: a click puts it where the middle of the box is, which moves with the width of the box.
    a.click("[data-testid=media-title]").await?;
    a.press("End").await?;
    let before: String = a.eval("(() => { const e = document.querySelector('[data-testid=media-title]'); return e.value + ' @' + e.selectionStart + ' box ' + Math.round(e.getBoundingClientRect().width); })()").await?;
    let title_box = a.page.find_element("[data-testid=media-title]").await.map_err(|e| e.to_string())?;
    title_box.type_str(" renamed").await.map_err(|e| e.to_string())?;
    a.click("[data-testid=media-filename]").await?;
    a.press("End").await?;
    let name_box = a.page.find_element("[data-testid=media-filename]").await.map_err(|e| e.to_string())?;
    name_box.type_str(".exe").await.map_err(|e| e.to_string())?;
    a.click("[data-testid=media-save]").await?;
    a.wait_toast("Saved").await?;
    let fitting = "document.querySelector('[data-testid=media-filename]').value === 'Library notes.pdf.exe.pdf' && document.querySelector('[data-testid=media-save]').disabled";
    a.wait_until("the name with the ending of a PDF, and nothing left to save", fitting).await?;
    let held = t
        .call(Request::new("GET", &format!("/files/{doc}")).token(Some(token)))
        .await;
    let title = held.data()["title"].as_str().unwrap_or("").to_string();
    if !title.ends_with("renamed") {
        return Err(format!("the API holds the title {title:?} (before typing: {before})"));
    }
    Ok("the details show the file name and save a new title and name, whose ending fits the file".into())
}

/// Delete asks, and the file is gone for the API as well.
async fn deleting(a: &Admin, t: &Target, token: &str, doc: i64) -> Result<String, String> {
    a.click("[data-testid=media-delete]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_toast("File deleted").await?;
    let gone = get(t, Some(token), &format!("/assets/{doc}")).await;
    if gone.status != 404 {
        return Err(format!("the deleted file answered {}", gone.status));
    }
    Ok("Delete asked first and took the file away".into())
}

/// The address of one file opens its details, and so does the address its content page had (issue #1378); one that is not there says so. The
/// sidebar counts the files, which it asks `/files` for.
async fn by_address(a: &Admin, picture: i64) -> Result<String, String> {
    let shown = "(document.querySelector('[data-testid=media-filename]') || {}).value === 'Library picture.png'";
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        for path in [format!("/admin/content/files/{picture}"), format!("/admin/files/{picture}")] {
            a.goto(&path).await?;
            a.wait_until(&format!("the details of the file at {path}"), shown).await?;
        }
        shot_whole(a, (w, h), &format!("library-address-{w}")).await?;
        a.goto("/admin/files/999999999").await?;
        a.wait("[data-testid=file-missing]").await?;
        if !a.text("[data-testid=file-missing]").await?.contains("Choose another file") {
            return Err(format!("the message of a missing file does not say what to do at {w} px"));
        }
        shot(a, &format!("library-missing-{w}")).await?;
        let open: bool = a.eval("!!document.querySelector('[data-testid=media-details]')").await?;
        if open {
            return Err("a file that is not there shows details".into());
        }
        let gap: i64 = a.eval("Math.round(document.querySelector('.media-layout').getBoundingClientRect().top - document.querySelector('[data-testid=file-missing]').getBoundingClientRect().bottom)").await?;
        if gap < 12 {
            return Err(format!("the message stands {gap} px above the files at {w} px"));
        }
        a.click("[data-testid=file-missing-close]").await?;
        a.wait_until("the library without the message", "location.pathname === '/admin/files' && !document.querySelector('[data-testid=file-missing]')").await?;
    }
    a.wait_until("the count of the files", "/[1-9]/.test(document.querySelector('[data-testid=nav-files]').innerText)").await?;
    a.resize(1280, 800).await?;
    Ok("the address of a file opens its details, a missing one says so, and the sidebar counts the files".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let ids = make(t, &token).await?;
    let steps = async {
        let one = views(a, ids).await?;
        let two = searching(a).await?;
        let three = details(a, t, &token, ids.1).await?;
        let four = deleting(a, t, &token, ids.1).await?;
        let five = by_address(a, ids.0).await?;
        Ok::<String, String>(format!("{one}; {two}; {three}; {four}; {five}"))
    }
    .await;
    // Whatever happened, the files of this step go.
    for id in [ids.0, ids.1, ids.2] {
        t.call(
            Request::new("DELETE", &format!("/files/{id}"))
                .token(Some(&token))
                .body(json!({})),
        )
        .await;
    }
    steps
}

pub(crate) async fn media_library(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("media-library", true, d),
        Err(e) => r.record(
            "media-library",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
