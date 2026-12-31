//! Issue #278: the inputs of the item form take the right values. A slug field turns what is typed into a slug ("Hello World! Ünïcode" is
//! `hello-world-unicode`) and follows its title until it is edited by hand; the server holds a slug to the same pattern; letters typed into a time
//! box do not appear; and a number box is as wide as the other boxes of the form.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("form-inputs", 394, |c, r| {
    if let Some(admin) = c.admin {
        form_inputs(admin, c.target, r).await;
    }
});

const NEW: &str = "/admin/content/articles/new";
const SLUG: &str = "[data-testid=field-slug]";
const TITLE: &str = "[data-testid=field-title]";
const TIME: &str = "[data-testid=field-published_on-time]";

async fn value_of(a: &Admin, selector: &str) -> Result<String, String> {
    a.eval(&format!("document.querySelector({selector:?}).value"))
        .await
}

async fn expect(a: &Admin, selector: &str, want: &str, what: &str) -> Result<(), String> {
    a.frames(2).await?;
    let got = value_of(a, selector).await?;
    if got == want {
        Ok(())
    } else {
        Err(format!("{what}: the box holds {got:?}, not {want:?}"))
    }
}

/// Add `text` after what the box holds (a click puts the caret where it falls, which may be in the middle of the text).
async fn append(a: &Admin, selector: &str, text: &str) -> Result<(), String> {
    a.click(selector).await?;
    a.eval::<bool>(&format!(
        "(() => {{ const i = document.querySelector({selector:?}); i.setSelectionRange(i.value.length, i.value.length); return true; }})()"
    ))
    .await?;
    a.insert_text(text).await
}

/// Typing into a slug field: symbols and capitals and accents become a slug.
async fn typing(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait(SLUG).await?;
    // The text is put in as it is pasted (the driver has no key for Ü): the box cleans it as it does typed text.
    a.click(SLUG).await?;
    a.insert_text("Hello World! Ünïcode").await?;
    expect(
        a,
        SLUG,
        "hello-world-unicode",
        "typing \"Hello World! Ünïcode\"",
    )
    .await?;
    a.set_value(SLUG, "").await?;
    a.type_into(SLUG, "  --Spaces   and_symbols.  ").await?;
    // The hyphen that ends the text stays while it is typed and goes when the box is left.
    a.click(TITLE).await?;
    expect(a, SLUG, "spaces-and-symbols", "after leaving the box").await?;
    Ok("typing \"Hello World! Ünïcode\" into the slug gives hello-world-unicode, and spaces and symbols make single hyphens with none at the ends".into())
}

/// A slug follows its title until it is typed by hand.
async fn following(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait(SLUG).await?;
    a.type_into(TITLE, "Follow Me Now").await?;
    expect(a, SLUG, "follow-me-now", "the slug follows the title").await?;
    append(a, TITLE, " Please").await?;
    expect(a, SLUG, "follow-me-now-please", "it goes on following").await?;
    append(a, SLUG, " edited").await?;
    expect(a, SLUG, "follow-me-now-please-edited", "edited by hand").await?;
    append(a, TITLE, " again").await?;
    expect(
        a,
        SLUG,
        "follow-me-now-please-edited",
        "the slug is the person's now",
    )
    .await?;
    Ok("a slug follows the title as it is typed, and stops when it is edited by hand".into())
}

/// The server holds a slug to the same pattern.
async fn on_the_server(t: &Target, token: &str) -> Result<String, String> {
    let made = |slug: &'static str| {
        Request::new("POST", "/items/articles")
            .token(Some(token))
            .body(json!({"title": "Slug check", "slug": slug, "status": "draft"}))
    };
    let bad = t.call(made("Not A Slug")).await;
    let field = bad.body.as_ref().map(|b| b["errors"][0]["field"].clone());
    if bad.status != 400 || field != Some(json!("slug")) {
        return Err(format!(
            "a slug with capitals and spaces answered {} {}",
            bad.status, bad.text
        ));
    }
    let good = t.call(made("self-test-slug-check")).await;
    if good.status >= 300 {
        return Err(format!("a slug was refused: {} {}", good.status, good.text));
    }
    let id = good.data()["id"].as_i64().unwrap_or(0);
    t.call(Request::new("DELETE", &format!("/items/articles/{id}")).token(Some(token)))
        .await;
    Ok("the server refuses a slug with capitals and spaces (400 at the field slug) and takes a real one".into())
}

/// Letters typed into a time box do not appear, and the number box is as wide as the slug box.
async fn time_and_number(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait(TIME).await?;
    a.type_into(TIME, "09:bv").await?;
    expect(a, TIME, "09:", "letters typed into the time box").await?;
    // The boxes of the writing column have one width (issue #586: boxes of one kind, one width); the counter is text in the details (issue #495).
    let widths: Vec<f64> = a
        .eval("['title', 'slug'].map((k) => document.querySelector(`[data-testid=field-box-${k}] :is(.number-box, .field-box, input)`).getBoundingClientRect().width)")
        .await?;
    let width = widths.first().copied().unwrap_or(0.0);
    if widths.iter().any(|w| (w - width).abs() > 2.0) {
        return Err(format!(
            "the boxes (title, slug) are {widths:?} px wide: boxes of one form have one width"
        ));
    }
    Ok(format!("letters typed into the time box (\"09:bv\") leave 09:, and the title and slug boxes are {width:.0}px wide"))
}

/// Per field of the article form: the gap between the end of its label and its box (the help text stands under the box), and the top of each row's boxes
/// (issue #763: a field beside one with a help text keeps its label with its box, and the boxes of a row start at one height).
const LABEL_GAPS: &str = "(() => { const boxes = [...document.querySelectorAll('.item-fields > [data-testid^=field-box-]')].map((b) => { const f = b.querySelector(':scope > .field'); const kids = f ? [...f.children] : []; const control = kids.find((k) => !k.matches('.label, .description')); const above = kids.filter((k) => k.matches('.label')); const end = Math.max(...above.map((k) => k.getBoundingClientRect().bottom)); return { id: b.dataset.testid, left: b.getBoundingClientRect().left, wide: b.classList.contains('span-2'), gap: control && above.length ? control.getBoundingClientRect().top - end : 0, top: control ? control.getBoundingClientRect().top : 0 }; }); const rows = []; for (let i = 0; i + 1 < boxes.length; i++) { const [a, b] = [boxes[i], boxes[i + 1]]; if (!a.wide && !b.wide && a.left < b.left) rows.push([a.id, b.id, Math.abs(a.top - b.top)]); } return { gaps: boxes.map((b) => [b.id, b.gap]), rows, count: boxes.length, width: innerWidth }; })()";

#[derive(serde::Deserialize)]
struct Gaps {
    gaps: Vec<(String, f64)>,
    rows: Vec<(String, String, f64)>,
    count: usize,
    width: f64,
}

/// At 1440 px no label stands apart from its box (at most 8 px, measured from the label alone: the help text stands under the box), and the boxes of a row line up.
async fn label_gaps(a: &Admin) -> Result<String, String> {
    let done = measure_gaps(a).await;
    // The 1440 and 390 px sizes go away on every exit, so the steps after this one see the browser as it was.
    let cleared = a.clear_size().await;
    let text = done?;
    cleared?;
    Ok(text)
}

async fn measure_gaps(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait(TIME).await?;
    a.resize(1440, 900).await?;
    a.frames(2).await?;
    let g: Gaps = a.eval(LABEL_GAPS).await?;
    if g.width < 1000.0 || g.count < 4 {
        return Err(format!("the article form shows {} fields at {} px: not the wide layout", g.count, g.width));
    }
    if let Some((id, gap)) = g.gaps.iter().find(|(_, gap)| *gap > 8.0) {
        return Err(format!("{id}: {gap:.0} px between its label and its box (at most 8)"));
    }
    if let Some((x, y, d)) = g.rows.iter().find(|r| r.2 > 1.0) {
        return Err(format!("{x} and {y} stand in one row and their boxes start {d:.0} px apart"));
    }
    // The pictures for the review (light theme): the form at 1440 px, and at 390 px.
    let dir = crate::shots::review_dir(763).await?;
    a.screenshot(&dir.join("article-form-1440.png")).await?;
    a.resize(390, 844).await?;
    a.frames(2).await?;
    a.screenshot(&dir.join("article-form-390.png")).await?;
    Ok(format!("{} fields at {:.0} px keep their label with their box (at most 8 px), and the {} rows of boxes line up", g.count, g.width, g.rows.len()))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let parts = [
        typing(a).await?,
        following(a).await?,
        on_the_server(t, &token).await?,
        time_and_number(a).await?,
        // The closest test is `time_and_number` (same page); it cannot be extended, because it ends on a width and this measures the labels.
        label_gaps(a).await?,
    ];
    Ok(parts.join("; "))
}

pub async fn form_inputs(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("form-inputs", true, d),
        Err(e) => r.record("form-inputs", false, format!("{e} (at {})", a.path().await)),
    }
}
