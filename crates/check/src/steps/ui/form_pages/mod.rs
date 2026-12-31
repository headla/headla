//! Form pages (issue #495): every page of the admin that edits one thing has a readable column, and the item page a rail of details beside
//! it. The step opens each page of the sweep at 2560, 1440, 1024 and 390 px; the pages that say they are form pages (`data-kind` on the page
//! frame, which comes from the routes, so no second list of them is kept here) are measured (`audit`): no page is wider than its kind, no
//! input wider than the form column, fields side by side start at the same height, and the details stand beside the writing column from
//! 1200 px and under it below. The item page of an article also has Title first and Slug right after it, and a read-only value (Views) as
//! text. A test page with a fault of each rule has to fail (`audit::proof`). With `HEADLA_CHECK_SHOTS` set it takes the article page,
//! light and dark, at each width.

mod audit;

use crate::driver::Admin;
use crate::report::Report;
use crate::steps::ui::a11y::open_still as open;

crate::steps::auto_step!("form-pages", 277, |c, r| {
    let began = std::time::Instant::now();
    match tokio::time::timeout(LIMIT, sweep(c.base)).await {
        Ok(done) => record(r, done, began.elapsed()),
        Err(_) => r.record_timed("form-pages", false, format!("did not finish in {} s", LIMIT.as_secs()), began.elapsed()),
    }
});

/// The longest the sweep may take: it opens every page four times.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(420);

/// The widths of the sweep: a very wide screen, a desktop, a small laptop and a phone.
const WIDTHS: [(u32, u32); 4] = [(2560, 1300), (1440, 900), (1024, 800), (390, 844)];

/// The most pages the crawl collects, and how deep it follows links from the first page.
const MAX_PAGES: usize = 120;
const DEPTH: usize = 3;

/// The links of the open page that stay in the admin, as paths without query or fragment, and the shape of each path (numbers and ids
/// replaced by `:id`), so the crawl visits one page of each shape and not every row of a list.
const LINKS: &str = "[...new Set([...document.querySelectorAll('a[href^=\"/admin/\"]')].map(a => a.getAttribute('href').split(/[?#]/)[0]))]";

/// The shape of a path: one segment that is a number or an id stands for any.
fn shape(path: &str) -> String {
    let id = |s: &str| s.chars().all(|c| c.is_ascii_digit()) || (s.len() >= 32 && s.contains('-') && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    path.split('/').map(|s| if !s.is_empty() && id(s) { ":id" } else { s }).collect::<Vec<_>>().join("/")
}

/// The kind of the page that is open (`list`, `form`, `form-rail`), empty when there is no page frame.
const KIND: &str = "document.querySelector('.page[data-kind]')?.getAttribute('data-kind') ?? ''";

/// What the article's item page shows at the top: the keys of the first two fields of the writing column, whether the read-only Views
/// is text and not a box, and whether the title of the head shows whole.
const ARTICLE: &str = "(() => { const keys = [...document.querySelectorAll('.item-main [data-testid^=field-box-]')].slice(0, 2).map(e => e.getAttribute('data-testid')); \
    const views = document.querySelector('[data-testid=field-box-views]'); \
    const text = !!views && !!views.querySelector('[data-testid=field-views-value]') && !views.querySelector('input, select, textarea'); \
    const rail = !!document.querySelector('.item-details [data-testid=field-box-views]'); \
    const t = document.querySelector('.page-head.sticky .title'), whole = !!t && t.scrollHeight <= t.clientHeight + 1; \
    return keys.join(',') + '|' + text + '|' + rail + '|' + whole; })()";

/// What the sweep found: the pages measured, the form pages among them, and the faults.
struct Found {
    proof: String,
    measured: usize,
    forms: Vec<String>,
    faults: Vec<String>,
}

async fn sweep(base: &str) -> Result<Found, String> {
    let a = Admin::open_sized(base, WIDTHS[0].0, WIDTHS[0].1, false).await?;
    let found = measure_all(&a).await;
    a.close().await;
    found
}

async fn measure_all(a: &Admin) -> Result<Found, String> {
    let proof = audit::proof(a).await?;
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    let mut found = Found { proof, measured: 0, forms: vec![], faults: vec![] };
    a.resize(WIDTHS[1].0, WIDTHS[1].1).await?;
    // The pages come from the app itself: every link of the admin, followed from its first page, one page of each shape.
    let pages = crawl(a).await?;
    for (width, height) in WIDTHS {
        a.resize(width, height).await?;
        for path in &pages {
            let place = format!("{path} at {width} px");
            if let Err(e) = page(a, path, &place, width, &mut found).await {
                found.faults.push(format!("{place}: {e}"));
            }
        }
    }
    found.forms.sort();
    found.forms.dedup();
    Ok(found)
}

/// Follow the links of the admin from its first page: one page of each shape, to `DEPTH` links deep and `MAX_PAGES` pages.
async fn crawl(a: &Admin) -> Result<Vec<String>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut pages: Vec<String> = Vec::new();
    let mut next = vec!["/admin/".to_string()];
    for _ in 0..DEPTH {
        let mut after = Vec::new();
        for path in next {
            if pages.len() >= MAX_PAGES || !seen.insert(shape(&path)) || path.contains("sign-out") {
                continue;
            }
            open(a, &path).await?;
            let links: Vec<String> = a.eval(LINKS).await?;
            pages.push(path);
            after.extend(links);
        }
        next = after;
    }
    Ok(pages)
}

/// Open one page and, when it is a form page, measure it.
async fn page(a: &Admin, path: &str, place: &str, width: u32, found: &mut Found) -> Result<(), String> {
    open(a, path).await?;
    found.measured += 1;
    let kind: String = a.eval(KIND).await?;
    if !matches!(kind.as_str(), "form" | "form-rail") {
        return Ok(());
    }
    found.forms.push((*path).to_string());
    let faults: Vec<String> = a
        .eval(&format!("{}(document.querySelector('.page[data-kind]'))", audit::AUDIT))
        .await?;
    found.faults.extend(faults.into_iter().map(|f| format!("{place}: {f}")));
    if shape(path) == "/admin/content/articles/:id" {
        article(a, place, width, found).await?;
    }
    Ok(())
}

/// The article: Title first, Slug right after it, Views as text in the rail; and its picture when the run asks for pictures.
async fn article(a: &Admin, place: &str, width: u32, found: &mut Found) -> Result<(), String> {
    let seen: String = a.eval(ARTICLE).await?;
    let parts: Vec<&str> = seen.split('|').collect();
    if parts.first() != Some(&"field-box-title,field-box-slug") {
        found.faults.push(format!("{place}: the first fields are {:?}, not Title and then Slug", parts.first()));
    }
    if parts.get(1) != Some(&"true") || parts.get(2) != Some(&"true") {
        found.faults.push(format!("{place}: Views is not text in the details rail ({seen})"));
    }
    // The title of the head shows whole, never "Getting started..." beside room left empty (review of issue #109).
    if parts.get(3) != Some(&"true") {
        found.faults.push(format!("{place}: the title of the head is cut short"));
    }
    for dark in [false, true] {
        let name = if dark { "dark" } else { "light" };
        if let Some(file) = crate::env::review_shot(&format!("form-page-article-{name}-{width}")) {
            a.set_media(dark, false).await?;
            a.settled().await?;
            a.screenshot(&file).await?;
            a.set_media(false, false).await?;
        }
    }
    Ok(())
}

fn record(r: &mut Report, done: Result<Found, String>, took: std::time::Duration) {
    match done {
        Ok(f) => {
            // The article page and at least the settings page must be among the form pages the crawl found, or a lost route kind goes unseen.
            let missing: Vec<&str> = ["/articles/", "/settings"].into_iter().filter(|p| !f.forms.iter().any(|x| x.contains(p))).collect();
            if f.faults.is_empty() && missing.is_empty() {
                r.record_timed("form-pages", true, format!(
                    "{} page views at 2560, 1440, 1024 and 390 px, {} form pages: none wider than its column, no input wider than the form column, fields side by side start at one height, the details beside the writing column from 1200 px and under it below; Title then Slug first and Views as text on the article; {}",
                    f.measured, f.forms.len(), f.proof), took);
            } else {
                let mut all = f.faults;
                all.extend(missing.iter().map(|p| format!("{p} is not a form page (its route has no kind)")));
                r.record_timed("form-pages", false, format!("{} faults: {}", all.len(), all.join(" | ")), took);
            }
        }
        Err(e) => r.record_timed("form-pages", false, e, took),
    }
}
