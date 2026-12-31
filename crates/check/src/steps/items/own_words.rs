//! The words of the content (issue #316): Articles say "New article", "Article created", "Article saved" and "Article deleted" (the names the
//! collection gives its items), not "Create item"; the same in both admin languages for the list, the new page, the item page and the
//! messages. Technical fields say what they are for in plain words (a slug, Markdown with a link to a short guide), a time zone is said in
//! words, a switch says "Yes" or "No" under its name (issue #341), icon buttons are named by what they do, and no name has "(#1)" after it.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Request;
use serde_json::json;

crate::steps::auto_step!("own-words", 386, |c, r| {
    if let Some(admin) = c.admin {
        own_words(admin, c.target, r).await;
    }
});

/// What the admin writes for Articles in one language (the names of the collection, Article and Articles, are the project's own words and stay).
struct Words {
    tag: &'static str,
    new: &'static str,
    search: &'static str,
    created: &'static str,
    saved: &'static str,
    deleted: &'static str,
    edit: &'static str,
    hide_menu: &'static str,
}

const LANGUAGES: [Words; 2] = [
    Words { tag: "en", new: "New article", search: "Search articles", created: "Article created", saved: "Article saved", deleted: "Article deleted", edit: "Edit article", hide_menu: "Hide menu" },
    Words { tag: "ar", new: "article جديد", search: "ابحث في articles", created: "تم إنشاء Article", saved: "تم حفظ Article", deleted: "تم حذف Article", edit: "تعديل article", hide_menu: "إخفاء القائمة" },
];

/// What an attribute of the first element that matches says.
async fn attr(a: &Admin, selector: &str, name: &str) -> Result<String, String> {
    a.text_attr(selector, name).await
}

/// The marks that set a name apart from the words around it (issue #1324) are no words: they are left out of what is compared.
fn same(what: &str, got: &str, want: &str) -> Result<(), String> {
    let got = got.replace(['\u{2068}', '\u{2069}'], "");
    if got == want {
        Ok(())
    } else {
        Err(format!("{what} says {got:?}, not {want:?}"))
    }
}

/// The list: the button, the search box and the button of the menu are in the words of the content and of the language.
async fn list(a: &Admin, w: &Words) -> Result<(), String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=new-item]").await?;
    same("the new button", &attr(a, "[data-testid=new-item]", "aria-label").await?, w.new)?;
    same("the search box", &attr(a, "[data-testid=search]", "aria-label").await?, w.search)?;
    same("the menu button", &attr(a, "[data-testid=toggle-nav]", "aria-label").await?, w.hide_menu)
}

/// The new page: the heading, the crumb and the title of the tab, then a saved article and its message.
async fn new_page(a: &Admin, w: &Words) -> Result<(), String> {
    a.click("[data-testid=new-item]").await?;
    a.wait("[data-testid=field-title]").await?;
    let heading: String = a.eval("document.querySelector('h1').innerText.trim()").await?;
    same("the heading of the new page", &heading, w.new)?;
    let tab: String = a.eval("document.title.replace(/[\\u2068\\u2069]/g, '')").await?;
    if !tab.contains(w.new) || !tab.contains("Articles") {
        return Err(format!("the title of the tab is {tab:?}"));
    }
    a.type_into("[data-testid=field-title]", &format!("Words {}", w.tag)).await?;
    a.set_value("[data-testid=field-slug]", &format!("words-{}", w.tag)).await?;
    a.click("[data-testid=save]").await?;
    a.wait_toast(w.created).await
}

/// From the list that a save returns to, open the article this step made.
async fn open_row(a: &Admin, w: &Words) -> Result<(), String> {
    a.wait("[data-testid=search]").await?;
    a.type_into("[data-testid=search]", &format!("Words {}", w.tag)).await?;
    a.wait_until(
        "the article in the list",
        "document.querySelectorAll('[data-testid=item-row]').length === 1",
    )
    .await?;
    a.click("[data-testid=item-row]").await?;
    a.wait("[data-testid=field-title]").await
}

/// The item page: the crumb says what it is, a saved change says "saved", and a deleted one says "deleted".
async fn item_page(a: &Admin, w: &Words) -> Result<(), String> {
    open_row(a, w).await?;
    // The collection's name in the crumb is set apart from the words around it (Unicode isolates, issue #1324); they are no words, so they are left out.
    let page: String = a.eval("document.body.innerText.replace(/[\\u2068\\u2069]/g, '')").await?;
    if !page.contains(w.edit) {
        return Err(format!("the item page does not say {:?}", w.edit));
    }
    a.type_into("[data-testid=field-title]", " v2").await?;
    a.click("[data-testid=save]").await?;
    a.wait_toast(w.saved).await?;
    open_row(a, w).await?;
    a.click("[data-testid=delete-item]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_toast(w.deleted).await
}

/// One language: the list, the new page and the item page, in its words.
async fn language(a: &Admin, t: &crate::target::Target, token: &str, w: &Words) -> Result<(), String> {
    let set = Request::new("PATCH", "/users/me/preferences")
        .token(Some(token))
        .body(json!({ "language": w.tag }));
    t.call(set).await;
    list(a, w).await.map_err(|e| format!("{}: the list: {e}", w.tag))?;
    new_page(a, w).await.map_err(|e| format!("{}: the new page: {e}", w.tag))?;
    item_page(a, w).await.map_err(|e| format!("{}: the item page: {e}", w.tag))
}

/// Reviews 2 and 3 of issue #109: the zone note has the size and colour of the field's other help (the slug's), and Change time zone
/// is a button of the row of Now and Clear: as high as Now, on its line, bordered, with its globe. On a wide window "UTC" follows the
/// time in its box, and the two boxes are one width with their values whole.
async fn note_in_one_row(a: &Admin) -> Result<(), String> {
    let row: Vec<bool> = a
        .eval("(() => { const w = document.querySelector('.zone-own'), l = document.querySelector('.date-quick > .zone-own-link'), \
            n = l && l.parentElement.querySelector('.btn'), h = document.querySelector('[data-testid=field-box-slug] .description'); \
            if (!w || !l || !n || !h) return [false]; const s = e => getComputedStyle(e), r = e => e.getBoundingClientRect(); \
            return [s(w).fontSize === s(h).fontSize, s(w).color === s(h).color, Math.abs(r(l).height - r(n).height) < 1, \
                Math.abs(r(l).top - r(n).top) < 1, parseFloat(s(l).borderTopWidth) > 0, !!l.querySelector('svg'), \
                (z => !!z && z.innerText === 'UTC')(document.querySelector('.datetime-input.with-zone .time-box > .field-unit')), \
                (b => b.length === 2 && Math.abs(r(b[0]).width - r(b[1]).width) < 1 && b.every(x => { const i = x.querySelector('input'); return i && i.scrollWidth <= i.clientWidth + 1; })) \
                ([...document.querySelectorAll('.datetime-input.with-zone > .field-box')])]; })()")
        .await?;
    if row.iter().any(|ok| !ok) {
        return Err(format!("the zone note and its button (help's size, help's colour, as high as Now, on Now's line, bordered, globe; UTC in the time box, two boxes of one width, each value whole): {row:?}"));
    }
    Ok(())
}

/// Plain help and plain words on the form of an article (English): what a slug is, Markdown with its guide, the note of the time zone, a
/// switch that says a state, buttons named by what they do, and no number after a name.
async fn plain_help(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait("[data-testid=field-slug]").await?;
    a.wait("[data-testid=field-box-featured]").await?;
    let q = |js: &str| format!("(() => {{ const e = {js}; return e ? e.innerText.replace(/\\s+/g, ' ').trim() : ''; }})()");
    let slug: String = a.eval(&q("document.querySelector('[data-testid=field-box-slug]')")).await?;
    let body: String = a.eval(&q("document.querySelector('[data-testid=field-box-body]')")).await?;
    let featured: String = a.eval(&q("document.querySelector('[data-testid=field-box-featured]')")).await?;
    let zone: String = a.eval(&q("document.querySelector('.zone-note')")).await?;
    let lines: f64 = a.eval("document.querySelector('.zone-note').children.length").await?;
    if !slug.contains("The end of the page address, made from the title") {
        return Err(format!("the slug says {slug:?}"));
    }
    if !body.contains("Add simple marks, such as bold or italics, to format it") || a.count("[data-testid=field-body-guide]").await != 1 {
        return Err(format!("Markdown says {body:?} and has no link to a guide"));
    }
    // The switch does not say the name of the field again (issue #341): the label "Featured", then "Yes" or "No".
    if !(featured.ends_with(" No") || featured.ends_with(" Yes")) || featured.matches("Featured").count() != 1 {
        return Err(format!("the switch says {featured:?}"));
    }
    // One note under the boxes (reviews 2 and 3 of issue #109, which replaced "Time zone: UTC." of #250): the zone the boxes are typed
    // in, where the person's zone comes from, and the moment with its month's name, so a day typed as numbers is never read as another.
    let moment = zone.strip_prefix("Times are in UTC (from your browser). This is ").unwrap_or_default();
    let words = moment.contains(" at ") && moment.split(' ').nth(1).is_some_and(|m| m.chars().all(char::is_alphabetic));
    if lines != 1.0 || !words || !moment.ends_with('.') {
        return Err(format!("the time zone note says {zone:?} in {lines} parts"));
    }
    note_in_one_row(a).await?;
    let gap: f64 = a
        .eval("(() => { const n = document.querySelector('.zone-note'), b = n.parentElement.querySelector('.date-quick'); return b ? b.getBoundingClientRect().top - n.getBoundingClientRect().bottom : 99; })()")
        .await?;
    if gap < 10.0 {
        return Err(format!("the zone note is {gap} px above Now and Clear (at least 10)"));
    }
    let under: bool = a
        .eval("(() => { const n = document.querySelector('.zone-note'), b = document.querySelector('.datetime-input .field-box'); return !!n && !!b && n.getBoundingClientRect().top >= b.getBoundingClientRect().bottom; })()")
        .await?;
    let at: String = a.eval(&q("document.querySelector('.datetime-at')")).await?;
    if !under || at != "at" {
        return Err(format!("the zone note is under the boxes: {under}; between day and time: {at:?}"));
    }
    // The words typed in the tags box (and its placeholder) start as far in as those of the title box (issue #267): the box's edge
    // and padding with the box of words inside it, against the title box's edge and padding.
    let inset: Vec<f64> = a
        .eval("(() => { const px = (e, p) => e ? parseFloat(getComputedStyle(e)[p]) : -99, t = document.querySelector('[data-testid=field-title]'), b = document.querySelector('.tags-box'), i = document.querySelector('.tags-box .tags-text'); return [px(t, 'borderLeftWidth') + px(t, 'paddingLeft'), px(b, 'borderLeftWidth') + px(b, 'paddingLeft') + px(i, 'borderLeftWidth') + px(i, 'paddingLeft')]; })()")
        .await?;
    if inset.len() != 2 || (inset[0] - inset[1]).abs() > 0.5 {
        return Err(format!("the tags box and the title box start their words at different insets (title, tags): {inset:?}"));
    }
    let hint: String = a.eval("document.querySelector('[data-testid=toggle-aside]').getAttribute('aria-label')").await?;
    if hint != "Show details" && hint != "Hide details" {
        return Err(format!("the details button is called {hint:?}"));
    }
    let page: String = a.eval("document.body.innerText").await?;
    if page.contains("(#") || page.contains("Toggle the") {
        return Err("the page has a number after a name or the word Toggle".into());
    }
    Ok("slug and Markdown (with a guide link) say what they are for, the note says the moment in words and its zone on one line under the boxes with \"at\" between day and time, the switch says Yes or No, the buttons are named by what they do, and no name has a number after it".into())
}

async fn run(a: &Admin, t: &crate::target::Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        for w in &LANGUAGES {
            language(a, t, &token, w).await?;
        }
        // The help is read in English again.
        let reset = Request::new("PATCH", "/users/me/preferences").token(Some(&token)).body(json!({ "language": "en" }));
        t.call(reset).await;
        plain_help(a).await.map_err(|e| format!("plain help: {e}"))
    }
    .await;
    let clear = Request::new("PATCH", "/users/me/preferences")
        .token(Some(&token))
        .body(json!({ "language": null }));
    t.call(clear).await;
    // A failed run leaves no article behind.
    let left = Request::new("GET", "/items/articles?fields=id&filter[title][_starts_with]=Words")
        .token(Some(&token));
    for item in t.call(left).await.data().as_array().cloned().unwrap_or_default() {
        let gone = Request::new("DELETE", &format!("/items/articles/{}", item["id"])).token(Some(&token));
        t.call(gone).await;
    }
    result.map(|help| format!("Articles say New article, Article created, Article saved and Article deleted in English and Arabic (list, new page, item page); {help}"))
}

pub(crate) async fn own_words(a: &Admin, t: &crate::target::Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("own-words", true, d),
        Err(e) => {
            let said = a
                .eval::<String>("document.body.innerText.replace(/\\s+/g, ' ').slice(0, 500)")
                .await
                .unwrap_or_default();
            r.record("own-words", false, format!("{e} (at {}; the page says: {said})", a.path().await))
        }
    }
}
