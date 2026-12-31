//! The filter builder (issue #40): the Filter button opens a panel; the conditions offered fit the kind of field; Add waits for a right value and
//! Enter adds; the filters are chips that read in words, an alternative joins the one before it (OR) and the rest are anded; the address carries
//! the filters, a click on a chip edits it, its cross removes it, Clear all and the empty state clear everything.

use super::filter_look;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("filter-builder", 397, |c, r| {
    filter_builder(c.base, c.target, r).await;
});

const ROWS: &str = "document.querySelectorAll('[data-testid=item-row]').length";
const CHIPS: &str = "[...document.querySelectorAll('[data-testid=filter-chip-edit]')].map(c => c.innerText.trim())";
const ADD_OFF: &str = "document.querySelector('[data-testid=filter-add]').disabled";

/// The titles of the rows, in order.
const TITLES: &str = "[...document.querySelectorAll('[data-testid=item-row]')].map(r => r.getAttribute('aria-label'))";

async fn rows_are(a: &Admin, n: usize) -> Result<(), String> {
    a.wait_until(&format!("{n} rows"), &format!("{ROWS} === {n}")).await
}

/// Percent-encode a query value.
fn enc(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The titles the API gives for a filter (what the list has to show), in the order of the list.
async fn api_titles(t: &Target, token: &str, filter: &Value) -> Vec<String> {
    let path = format!("/items/articles?fields=title&sort=id&limit=100&filter={}", enc(&filter.to_string()));
    let answer = t.call(Request::new("GET", &path).token(Some(token))).await;
    let list = answer.data().as_array().cloned().unwrap_or_default();
    list.iter().filter_map(|i| i["title"].as_str().map(String::from)).collect()
}

/// The list shows exactly these titles, as the API says for the same filter.
async fn rows_show(a: &Admin, want: &[String]) -> Result<(), String> {
    let js = format!("JSON.stringify({TITLES}) === {:?}", json!(want).to_string());
    a.wait_until(&format!("the rows {want:?}"), &js).await
}

fn either(status: &[&str], views: i64) -> Value {
    let alternatives: Vec<Value> = status.iter().map(|s| json!({"status": {"_eq": s}})).collect();
    json!({"_and": [{"_or": alternatives}, {"views": {"_lt": views.to_string()}}]})
}

async fn open_panel(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=filter-toggle]").await?;
    a.wait("[data-testid=filter-panel-box]").await
}

async fn done(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=filter-done]").await?;
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=filter-panel-box]')").await
}

/// The operators the condition list offers, with the list closed again.
async fn offered(a: &Admin) -> Result<Vec<String>, String> {
    a.click("[data-testid=filter-op]").await?;
    a.wait(".popover [role=option]").await?;
    let ops: Vec<String> = a
        .eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)")
        .await?;
    a.press("Escape").await?;
    a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    Ok(ops)
}

/// The conditions fit the field: numbers are compared, words are searched, days have the last days, a yes or no has few, choices have any of.
async fn conditions_fit(a: &Admin) -> Result<(), String> {
    for (field, has, hasnt) in [
        ("views", "_between", "_contains_any_case"),
        ("title", "_contains_any_case", "_gt"),
        ("published_on", "last_days", "_contains_any_case"),
        ("featured", "_is_null", "_starts_with"),
        ("status", "_in", "_gt"),
        ("author", "_in", "_between"),
    ] {
        a.choose("[data-testid=filter-field]", field).await?;
        let ops = offered(a).await?;
        if !ops.iter().any(|o| o == has) || ops.iter().any(|o| o == hasnt) {
            return Err(format!("{field} is offered {ops:?}"));
        }
    }
    Ok(())
}

/// Add stays off until the value is right for the field: no value, a word where a number is wanted, then a number.
async fn add_waits(a: &Admin) -> Result<(), String> {
    a.choose("[data-testid=filter-field]", "views").await?;
    a.choose("[data-testid=filter-op]", "_lt").await?;
    if !a.eval::<bool>(ADD_OFF).await? {
        return Err("Add is on with no value".into());
    }
    a.type_into("[data-testid=filter-value]", "abc").await?;
    if !a.eval::<bool>(ADD_OFF).await? {
        return Err("Add is on with a word for a number".into());
    }
    a.set_value("[data-testid=filter-value]", "").await?;
    Ok(())
}

/// A value that makes the filters longer than one request may carry (issue #1861) is refused in words, on a desktop and on a phone, also with
/// Enter; a shorter one is taken again.
async fn too_long(a: &Admin) -> Result<(), String> {
    for (width, height) in [(390, 844), (1440, 900)] {
        done(a).await?;
        a.resize(width, height).await?;
        a.settled().await?;
        open_panel(a).await?;
        a.choose("[data-testid=filter-field]", "title").await?;
        a.set_value("[data-testid=filter-value]", &"a".repeat(25_000)).await?;
        a.wait("[data-testid=filter-too-long]").await?;
        a.settled().await?;
        filter_look::refusal(a, width).await?;
    }
    if !a.eval::<bool>(ADD_OFF).await? {
        return Err("Add is on with filters that are too long".into());
    }
    a.click("[data-testid=filter-value]").await?;
    a.press("Enter").await?;
    a.settled().await?;
    if a.count("[data-testid=filter-chip]").await != 0 {
        return Err("Enter added a filter that is too long".into());
    }
    a.set_value("[data-testid=filter-value]", "a").await?;
    a.wait_until("Add to be on and the reason to go", &format!("!{ADD_OFF} && !document.querySelector('[data-testid=filter-too-long]')")).await?;
    a.set_value("[data-testid=filter-value]", "").await?;
    done(a).await?;
    a.resize(1280, 800).await?;
    a.settled().await?;
    open_panel(a).await
}

/// Status is Draft; or Archived (an alternative); and Views under 50 (Enter adds it).
async fn build(a: &Admin) -> Result<(), String> {
    a.choose("[data-testid=filter-field]", "status").await?;
    a.choose("[data-testid=filter-op]", "_eq").await?;
    a.choose("[data-testid=filter-value]", "draft").await?;
    a.click("[data-testid=filter-add]").await?;
    a.wait_until("the first chip", &format!("{CHIPS}.length === 1")).await?;
    a.choose("[data-testid=filter-value]", "archived").await?;
    a.click("[data-testid=filter-join-or]").await?;
    a.click("[data-testid=filter-add]").await?;
    // The alternative joins the first chip: still one chip, now "Status is Draft or Archived".
    a.wait_until("the two alternatives in one chip", &format!("{CHIPS}.length === 1 && {CHIPS}[0] === 'Status is Draft or Archived'")).await?;
    a.choose("[data-testid=filter-field]", "views").await?;
    a.choose("[data-testid=filter-op]", "_lt").await?;
    a.type_into("[data-testid=filter-value]", "50").await?;
    a.press("Enter").await?;
    a.wait_until("the second chip", &format!("{CHIPS}.length === 2")).await?;
    done(a).await
}

/// The chips read in words, the alternatives are one group, the rows are the expected ones, and the address carries the filter and brings it back.
async fn read_chips(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let chips: Vec<String> = a.eval(CHIPS).await?;
    if chips != ["Status is Draft or Archived", "Views under 50"] {
        return Err(format!("the chips say {chips:?}"));
    }
    // The button counts the chips an editor sees: two (the alternatives are one).
    if a.count("[data-testid=filter-count]").await != 1 || a.text("[data-testid=filter-count] span:last-child").await?.trim() != "2" {
        return Err("the Filter button does not say how many chips are on".into());
    }
    let want = api_titles(t, token, &either(&["draft", "archived"], 50)).await;
    if want.len() < 2 {
        return Err(format!("the API gives {want:?} for the filter: too few to tell a right list from a wrong one"));
    }
    rows_show(a, &want).await?;
    let query: String = a.eval("location.search").await?;
    if !query.contains("filter=1.status~_eq~draft") || !query.contains("filter=views~_lt~50") {
        return Err(format!("the address says {query:?}"));
    }
    a.goto(&format!("/admin/content/articles{query}")).await?;
    rows_show(a, &want).await?;
    let again: Vec<String> = a.eval(CHIPS).await?;
    if again != chips {
        return Err(format!("after a reload the chips say {again:?}"));
    }
    Ok(())
}

/// A click on a chip edits it (the limit becomes 100: Archived joins in), a cross removes one, and Clear all takes the rest away.
async fn change(a: &Admin, t: &Target, token: &str, start: usize) -> Result<(), String> {
    a.wait_until("the chips", &format!("{CHIPS}.length === 2")).await?;
    a.eval::<bool>("([...document.querySelectorAll('[data-testid=filter-chip-edit]')].at(-1).click(), true)").await?;
    a.wait("[data-testid=filter-panel-box]").await?;
    a.wait_until("the value of the chip in the panel", "document.querySelector('[data-testid=filter-value]')?.value === '50'").await?;
    a.set_value("[data-testid=filter-value]", "100").await?;
    a.wait_until("Save to be on", &format!("!{ADD_OFF}")).await?;
    a.click("[data-testid=filter-add]").await?;
    done(a).await?;
    rows_show(a, &api_titles(t, token, &either(&["draft", "archived"], 100)).await).await?;
    // The cross of the chip of the alternatives takes both away.
    a.eval::<bool>("(document.querySelectorAll('[data-testid=filter-chip-remove]')[0].click(), true)").await?;
    a.wait_until("a chip less", &format!("{CHIPS}.length === 1")).await?;
    let alone = json!({"_and": [{"views": {"_lt": "100"}}]});
    rows_show(a, &api_titles(t, token, &alone).await).await?;
    a.click("[data-testid=filter-clear]").await?;
    a.wait_until("no chips", &format!("{CHIPS}.length === 0")).await?;
    rows_are(a, start).await
}

/// A filter with no match says so, and offers to clear the filters.
async fn nothing_matches(a: &Admin, start: usize) -> Result<(), String> {
    let before = filter_look::views_left(a).await?;
    open_panel(a).await?;
    a.choose("[data-testid=filter-field]", "title").await?;
    a.type_into("[data-testid=filter-value]", "zzzz").await?;
    a.press("Enter").await?;
    done(a).await?;
    a.wait("[data-testid=empty-clear]").await?;
    filter_look::columns_stay(a, before).await?;
    let heights: Vec<i64> = a
        .eval("['[data-testid=empty-clear]', '[data-testid=filter-toggle]'].map(q => Math.round(document.querySelector(q).getBoundingClientRect().height))")
        .await?;
    if (heights[0] - heights[1]).abs() > 1 {
        return Err(format!("the button of the empty state is {}px high and the Filter button {}px", heights[0], heights[1]));
    }
    a.click("[data-testid=empty-clear]").await?;
    rows_are(a, start).await
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    a.wait_until("the rows", &format!("{ROWS} >= 6")).await?;
    let start: usize = a.eval(ROWS).await?;
    open_panel(a).await?;
    let first_field: String = a.eval("document.querySelector('[data-testid=filter-field]').dataset.value").await?;
    if first_field != "title" {
        return Err(format!("a new filter starts on {first_field:?}, not on the first field a person fills in"));
    }
    conditions_fit(a).await.map_err(|e| format!("the conditions: {e}"))?;
    add_waits(a).await.map_err(|e| format!("Add: {e}"))?;
    too_long(a).await.map_err(|e| format!("filters that are too long: {e}"))?;
    build(a).await.map_err(|e| format!("building: {e}"))?;
    read_chips(a, t, &token).await.map_err(|e| format!("the chips and the address: {e}"))?;
    filter_look::steady(a).await.map_err(|e| format!("the bar: {e}"))?;
    let looks = filter_look::bar(a).await.map_err(|e| format!("the bar: {e}"))?;
    let inside = filter_look::panel_inside(a).await.map_err(|e| format!("the panel: {e}"))?;
    change(a, t, &token, start).await.map_err(|e| format!("changing: {e}"))?;
    nothing_matches(a, start).await.map_err(|e| format!("no match: {e}"))?;
    Ok(format!("the Filter button opened a panel whose conditions fit each field (numbers, words, days, yes or no, choices, links), Add waited for a right value, filters longer than a request may carry were refused in words, Enter added, Status is Draft or Archived and Views under 50 gave the rows the API gives for the same filter with chips in words and one group for the alternatives, the address carried the filter through a reload, a chip was edited and removed, and Clear all and the empty state cleared everything; {looks}; {inside}"))
}

/// The step runs in a browser of its own (it changes the size of the window several times), signed in as the administrator.
pub(crate) async fn filter_builder(base: &str, t: &Target, r: &mut Report) {
    let a = match Admin::open(base).await {
        Ok(a) => a,
        Err(e) => return r.record("filter-builder", false, e),
    };
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        run(&a, t).await
    }
    .await;
    let at = a.path().await;
    a.close().await;
    match result {
        Ok(d) => r.record("filter-builder", true, d),
        Err(e) => r.record("filter-builder", false, format!("{e} (at {at})")),
    }
}
