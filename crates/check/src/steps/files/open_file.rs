//! Issue #1470: the address of the media library says which file is open. Picking a file sets it, closing the details takes it away and gives the
//! keyboard back to the button of the file, so the same file opens again from a link, and removing the open file leaves the library.
//! The closest step, `media-library` (`library.rs`), opens a file by its address and by a click; its file is almost full.

use super::api::{get, picture, upload};
use super::library::shot;
use crate::clean;
use crate::driver::Admin;
use crate::target::Target;

crate::steps::auto_step!("file-address", 398, |c, r| {
    if let Some(admin) = c.admin {
        let fails = clean::as_admin(c.target, NAMES, async |token| run(admin, c.target, token).await).await;
        r.record_fails("file-address", &fails, "picking a file sets its address, closing it goes back to the library and to the button of the file, the same file opens again, a card keeps its size when it is picked, the cards fill the row as the search box above them does, the open details leave no empty room beside the files, the words of the upload box stand on one line, and every empty box of the details says what to type");
    }
});

const FILE: &str = "selftest-file-address.png";
const NAMES: clean::Names<'static> = clean::Names {
    files: &[FILE],
    ..clean::Names::NONE
};

const DETAILS: &str = "!!document.querySelector('[data-testid=media-details]')";

/// The page is at `path` and the details are open or not.
async fn at(a: &Admin, what: &str, path: &str, open: bool) -> Result<(), String> {
    let js = format!("location.pathname === '{path}' && {DETAILS} === {open}");
    match a.wait_until(what, &js).await {
        Ok(()) => Ok(()),
        Err(e) => Err(format!("{e} (at {})", a.path().await)),
    }
}

/// A small picture uploaded as `name`: its key.
pub(crate) async fn stored_picture(t: &Target, token: &str, name: &str) -> Result<i64, String> {
    let file = upload(t, Some(token), name, &picture()).await;
    let id = file.data()["id"].as_i64();
    id.ok_or_else(|| format!("the upload was refused: {}", file.text))
}

/// A picture for the review of the whole page: the window grows by what the page would scroll, so nothing is cut off, and is `size` again.
pub(super) async fn shot_whole(a: &Admin, size: (u32, u32), name: &str) -> Result<(), String> {
    let left: u32 = a.eval("(m => { m.scrollTop = 0; return Math.max(0, m.scrollHeight - m.clientHeight); })(document.querySelector('.main'))").await?;
    a.resize(size.0, size.1 + left).await?;
    shot(a, name).await?;
    a.resize(size.0, size.1).await
}

/// How many lines the words of the upload box take.
const PROMPT_LINES: &str = "(e => { const r = document.createRange(); r.selectNodeContents(e); return new Set([...r.getClientRects()].map(b => Math.round(b.top))).size; })(document.querySelector('[data-testid=media-upload] .drop-prompt'))";

/// The width of the card of the file, with the frame its shadow draws outside it.
fn card_width(tile: &str) -> String {
    format!("(e => {{ const s = getComputedStyle(e).boxShadow; return Math.round(e.getBoundingClientRect().width) + (s === 'none' || s.includes('inset') ? '' : ' and a frame outside'); }})(document.querySelector('{tile}'))")
}

/// How much of a card (0 to 0.5) is left when the row under the search box is filled with cards and the space between them: 0 when they fill it.
fn left_over(tile: &str) -> String {
    format!("(() => {{ const w = s => document.querySelector(s).getBoundingClientRect().width, g = parseFloat(getComputedStyle(document.querySelector('[data-testid=media-grid]')).columnGap), n = (w('.media-toolbar') + g) / (w('{tile}') + g); return Math.abs(n - Math.round(n)); }})()")
}

/// The files and the open details leave no empty room: the details stand beside the files and end where the search row does, or the files take
/// the whole row and the details stand below them.
const NO_EMPTY_ROOM: &str = "(() => { const b = s => document.querySelector(s).getBoundingClientRect(), g = b('[data-testid=media-grid]'), d = b('[data-testid=media-details]'), t = b('.media-toolbar'), near = (x, y) => Math.abs(x - y) < 2; return d.top >= g.bottom ? near(g.width, t.width) && near(d.width, t.width) : near(d.right, t.right) && d.left > g.right && d.left - g.right < 24; })()";

/// How many columns of cards the library has.
const COLUMNS: &str = "getComputedStyle(document.querySelector('.media-layout')).gridTemplateColumns.split(' ').filter(c => parseFloat(c) > 0).length";

/// The boxes of the details that say nothing when they are empty.
const SILENT: &str = "[...document.querySelectorAll('[data-testid=media-details] :is(input[type=text], textarea)')].filter(e => !e.placeholder).map(e => e.dataset.testid).join(' ')";

/// At each width: the words of the upload box take one line, the cards fill their row, the card is as wide with its details open as without
/// them, and the details leave no empty room beside the files. At 905 px the sidebar leaves room for two columns only.
async fn sizes(a: &Admin, page: &str, tile: &str) -> Result<(), String> {
    for (w, h, columns) in [(390, 844, 2), (905, 900, 2), (1440, 900, 5)] {
        a.resize(w, h).await?;
        a.goto("/admin/files").await?;
        a.wait(tile).await?;
        let lines: u32 = a.eval(PROMPT_LINES).await?;
        if lines != 1 {
            return Err(format!("the words of the upload box take {lines} lines at {w} px"));
        }
        let shown: u32 = a.eval(COLUMNS).await?;
        if shown != columns {
            return Err(format!("the library has {shown} columns of cards at {w} px, not {columns}"));
        }
        let left: f64 = a.eval(&left_over(tile)).await?;
        if left > 0.02 {
            return Err(format!("the cards leave {left:.2} of a card empty beside them at {w} px"));
        }
        let closed: String = a.eval(&card_width(tile)).await?;
        a.click(tile).await?;
        at(a, "the address of the picked file", page, true).await?;
        a.settled().await?;
        let open: String = a.eval(&card_width(tile)).await?;
        if closed != open {
            return Err(format!("the card is {closed} px wide, and {open} with its details open, at {w} px"));
        }
        if !a.eval::<bool>(NO_EMPTY_ROOM).await? {
            return Err(format!("the files and the open details leave empty room beside them at {w} px"));
        }
        let silent: String = a.eval(SILENT).await?;
        if !silent.is_empty() {
            return Err(format!("the empty boxes {silent} do not say what to type"));
        }
    }
    a.resize(1280, 800).await
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let id = stored_picture(t, token, FILE).await?;
    let (page, tile) = (format!("/admin/files/{id}"), format!("[data-testid=file-{id}]"));
    sizes(a, &page, &tile).await?;
    a.goto("/admin/files").await?;
    a.wait(&tile).await?;
    a.click(&tile).await?;
    at(a, "the address of the picked file", &page, true).await?;
    a.click("[data-testid=media-details-close]").await?;
    at(a, "the library after closing", "/admin/files", false).await?;
    a.wait_until("the focus on the file", &format!("document.activeElement === document.querySelector('{tile}')")).await?;
    // The address of the same file once more, as a search hit or the activity log gives it.
    a.eval::<bool>("(history.back(), true)").await?;
    at(a, "the same file again", &page, true).await?;
    a.click("[data-testid=media-delete]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_toast("File deleted").await?;
    at(a, "the library after removing", "/admin/files", false).await?;
    match get(t, Some(token), &format!("/files/{id}")).await.status {
        404 => Ok(()),
        other => Err(format!("the removed file answered {other}")),
    }
}
