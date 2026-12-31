//! The admin's content list on two million posts (issue #525), as a person sees it: a headless browser signs in, opens the list
//! of the posts three times, and reads the time from the start of each page load until the first row of the list is painted. That
//! holds what the large API scenario `large_admin_list` leaves out: starting the admin, its requests and drawing the rows.

use super::super::{number, Measured};
use crate::driver::Admin;

/// The number this reports, with a budget in `bench/large-budgets.json`.
pub const NUMBER: &str = "large_admin_page_ms";

/// The content list of the posts in the admin.
pub const PATH: &str = "/admin/content/bench_posts";

/// How many times the list is opened; the slowest counts.
const LOADS: usize = 3;

/// A promise of the milliseconds since the page load began, at the first frame painted after a row of the list is there; refused
/// when no row is there after 25 seconds.
pub const ROWS_PAINTED: &str = "new Promise((done, fail) => { const began = Date.now(); \
    const look = () => document.querySelector('[data-testid=item-row]') \
        ? requestAnimationFrame(() => done(performance.now())) \
        : Date.now() - began > 25000 ? fail(new Error('no row of the content list was drawn')) : requestAnimationFrame(look); \
    look(); })";

/// Open the content list `LOADS` times in a signed-in browser; the slowest time to its painted rows. Needs Chromium
/// (`HEADLA_CHROMIUM`).
pub async fn measure(base: &str) -> Result<Vec<Measured>, String> {
    let page = Admin::open(base).await?;
    let result = async {
        page.sign_in("admin@example.com", crate::password::demo())
            .await?;
        let mut slowest: f64 = 0.0;
        for _ in 0..LOADS {
            page.goto(PATH).await?;
            let ms: f64 = page.eval(ROWS_PAINTED).await?;
            slowest = slowest.max(ms);
        }
        Ok(vec![number(
            NUMBER,
            "Admin content list painted with its rows (slowest of 3)",
            "ms",
            slowest,
        )])
    }
    .await;
    page.close().await;
    result
}
