//! Decimals in the admin (issue #253): a price typed as 19.99 is saved and shown as 19.99 (never 19.98999999999999843681), a price made
//! through the API as 13.37 shows as 13.37, 1,234.50 typed in the form is kept as 1234.50 and shown as 1,234.50 (right-aligned in the table),
//! and the stepper of the number field adds the step to the value: 19.99 goes to 20.99 and back to 19.99.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("decimals", 395)];

const COLLECTION: &str = "price_list";

/// The text of every row of the table.
const ROWS: &str = "[...document.querySelectorAll('[data-testid=item-row]')].map(r => r.innerText.replace(/\\s+/g, ' ').trim())";

/// The value in the box of the price.
const PRICE: &str = "(document.querySelector('[data-testid=field-price]')?.value ?? '')";

/// The collection, with a price made through the API (a value that shows float noise when it goes through a float).
async fn make(t: &Target, token: &str) -> Result<(), String> {
    let body = json!({"collection": COLLECTION, "fields": [
        {"field": "name", "type": "string"}, {"field": "price", "type": "decimal"}]});
    t.make_collection(token, body).await?;
    t.data(token,
        "POST",
        &format!("/items/{COLLECTION}"),
        json!({"name": "from the API", "price": 13.37}),
    )
    .await;
    Ok(())
}

/// The prices the API holds, by name.
async fn stored(t: &Target, token: &str) -> Vec<(String, String)> {
    let all = t.data(token,
        "GET",
        &format!("/items/{COLLECTION}?sort=id"),
        Value::Null,
    )
    .await;
    all.as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            (
                i["name"].as_str().unwrap_or("").to_string(),
                i["price"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

/// Type a name and a price into the form of a new item and save it.
async fn add(a: &Admin, name: &str, price: &str) -> Result<(), String> {
    a.goto(&format!("/admin/content/{COLLECTION}/new")).await?;
    a.wait("[data-testid=field-price]").await?;
    a.type_into("[data-testid=field-name]", name).await?;
    a.type_into("[data-testid=field-price]", price).await?;
    a.click("[data-testid=save]").await?;
    a.wait_until(
        "the table",
        &format!("location.pathname === '/admin/content/{COLLECTION}' && document.querySelectorAll('[data-testid=item-row]').length > 0"),
    )
    .await
}

/// A price typed with the keyboard is saved and shown as it was typed; a price made through the API shows exactly too.
async fn typed_and_shown(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    add(a, "typed", "19.99").await?;
    a.wait_until(
        "19.99 in the table",
        &format!("{ROWS}.some(r => r.includes('typed') && r.includes('19.99'))"),
    )
    .await?;
    let rows: Vec<String> = a.eval(ROWS).await?;
    if rows
        .iter()
        .any(|r| r.contains("98999") || r.contains("37000") || r.contains("3699"))
    {
        return Err(format!("float noise in the table: {rows:?}"));
    }
    if !rows
        .iter()
        .any(|r| r.contains("from the API") && r.contains("13.37"))
    {
        return Err(format!(
            "13.37 made through the API is not shown as 13.37: {rows:?}"
        ));
    }
    let right: bool = a
        .eval("document.querySelector('[data-testid=th-price]')?.classList.contains('numeric') === true && document.querySelectorAll('[data-testid=item-row] .dt-cell.numeric').length >= 2")
        .await?;
    if !right {
        return Err("the price column is not right-aligned".into());
    }
    let held = stored(t, token).await;
    if !held.contains(&("typed".into(), "19.99".into()))
        || !held.contains(&("from the API".into(), "13.37".into()))
    {
        return Err(format!("the API holds {held:?}"));
    }
    Ok("19.99 typed in the form is saved and shown as 19.99, 13.37 made through the API shows as 13.37, the price column is right-aligned, and the API answers both as text".into())
}

/// The form of the saved price shows 19.99, the stepper adds the step (1): 20.99, and back: 19.99.
async fn stepper(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let id = t.data(token,
        "GET",
        &format!("/items/{COLLECTION}?filter[name][_eq]=typed"),
        Value::Null,
    )
    .await[0]["id"]
        .clone();
    // A UUID key is a JSON string: its text, not its quoted JSON, is the path (issue #286).
    let id = id.as_str().map_or_else(|| id.to_string(), String::from);
    a.goto(&format!("/admin/content/{COLLECTION}/{id}")).await?;
    if let Err(e) = a
        .wait_until("19.99 in the form", &format!("{PRICE} === '19.99'"))
        .await
    {
        let seen: String = a.eval(PRICE).await.unwrap_or_default();
        let html: String = a
            .eval("document.querySelector('[data-testid=field-price]')?.outerHTML ?? 'no box'")
            .await
            .unwrap_or_default();
        return Err(format!("{e}; the box holds {seen:?}: {html}"));
    }
    a.click("[data-testid=field-price-up]").await?;
    a.wait_until("20.99", &format!("{PRICE} === '20.99'"))
        .await?;
    a.click("[data-testid=field-price-down]").await?;
    a.wait_until("19.99 again", &format!("{PRICE} === '19.99'"))
        .await?;
    Ok("the form shows 19.99; + gives 20.99 and - gives 19.99".into())
}

/// 1,234.50 typed with its comma is kept as 1234.50 and shown with the places it was typed.
async fn grouped(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    add(a, "grouped", "1,234.50").await?;
    a.wait_until(
        "1,234.50 in the table",
        &format!("{ROWS}.some(r => r.includes('grouped') && r.includes('1,234.50'))"),
    )
    .await?;
    let held = stored(t, token).await;
    if !held.contains(&("grouped".into(), "1234.50".into())) {
        return Err(format!("the API holds {held:?}"));
    }
    Ok("1,234.50 typed in the form is kept as 1234.50 (the API answers \"1234.50\") and shown as 1,234.50".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_collection(COLLECTION, make, async |token| {
        let one = typed_and_shown(a, t, token).await?;
        let two = stepper(a, t, token).await?;
        let three = grouped(a, t, token).await?;
        Ok(format!("{one}; {two}; {three}"))
    })
    .await
}

pub(crate) async fn decimals(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("decimals", true, d),
        Err(e) => r.record("decimals", false, format!("{e} (at {})", a.path().await)),
    }
}
