//! Calculated fields and form rules in the admin (issue #95): typing 1 into `a` and 4 into `b` shows 5 in the calculated field `c` at once
//! (a result with its formula under it, not a box), a `show` rule hides a field until its condition holds, saving stores `c = 5` and the API
//! reads it back. With `HEADLA_CHECK_SHOTS` set it takes the form at 1440 and 390 px.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("calculated-fields", 396, |c, r| {
    if let Some(admin) = c.admin {
        calculated_fields(admin, c.target, r).await;
    }
});

const COLLECTION: &str = "calc_sums";
const NEW: &str = "/admin/content/calc_sums/new";

/// The collection: `a` and `b` typed in, `c` worked out from them, and `bonus`, shown only while `a` is above 5.
async fn make(t: &Target, token: &str) -> Result<(), String> {
    let body = json!({"collection": COLLECTION, "meta": {"icon": "calculator", "color": "#7048E8"}, "fields": [
        {"field": "a", "type": "integer"},
        {"field": "b", "type": "integer"},
        {"field": "c", "type": "integer", "meta": {"formula": "a + b"}},
        {"field": "bonus", "type": "string", "meta": {"rules": [{"action": "show", "when": "a > 5"}]}}]});
    t.make_collection(token, body).await?;
    let link = json!({"kind": "m2o", "collection": COLLECTION, "related": COLLECTION, "field": "parent"});
    t.make_relation(token, link).await
}

/// The actions the Rules tab of the field `field` offers (issue #1425): a number can give a value, a link cannot.
async fn offered(a: &Admin, field: &str) -> Result<String, String> {
    a.goto(&format!("/admin/model/{COLLECTION}")).await?;
    a.click(&format!("[data-testid=field-edit-{field}]")).await?;
    a.click("[data-testid=field-tab-rules]").await?;
    a.click("[data-testid=rule-add]").await?;
    a.click("[data-testid=rule-0-action]").await?;
    a.wait(".popover [role=option]").await?;
    let list = "[...document.querySelectorAll('.popover [role=option]')].map((o) => o.innerText.trim()).join(', ')";
    let offered: String = a.eval(list).await?;
    a.press("Escape").await?;
    Ok(offered)
}

/// The text of the calculated field as the form shows it now.
const RESULT: &str = "(document.querySelector('[data-testid=field-c-value]')?.innerText ?? '').trim()";
const BONUS_SHOWN: &str = "!!document.querySelector('[data-testid=field-bonus]')";

async fn live(a: &Admin) -> Result<String, String> {
    // A box is typed into once per page: the typing adds to what is in it, so each case starts from a fresh form.
    a.goto(NEW).await?;
    a.wait("[data-testid=field-a]").await?;
    a.type_into("[data-testid=field-a]", "9").await?;
    a.type_into("[data-testid=field-b]", "4").await?;
    a.wait_until("the bonus field", BONUS_SHOWN).await?;
    a.wait_until("13 in the calculated field", &format!("{RESULT} === '13'")).await?;
    a.goto(NEW).await?;
    a.wait("[data-testid=field-a]").await?;
    a.type_into("[data-testid=field-a]", "1").await?;
    a.type_into("[data-testid=field-b]", "4").await?;
    a.wait_until("5 in the calculated field", &format!("{RESULT} === '5'")).await?;
    let help: String = a.eval("(document.querySelector('[data-testid=field-box-c]')?.innerText ?? '')").await?;
    if !help.contains("A + B") {
        return Err(format!("the calculated field does not show its formula: {help:?}"));
    }
    if a.eval::<bool>("!!document.querySelector('input[data-testid=field-c], textarea[data-testid=field-c]')").await? {
        return Err("the calculated field is an input box".into());
    }
    if a.eval::<bool>(BONUS_SHOWN).await? {
        return Err("`bonus` shows while a is 1".into());
    }
    Ok("a = 1 and b = 4 show 5 in c at once, with its formula as help text and no input box, and `bonus` hidden; a = 9 gives 13 and shows `bonus`".into())
}

/// What is measured on a phone: a number box is one normal control height (the steppers stand side by side), the calculated field is a
/// filled box with its "Calculated" cue, and a "Changed" mark is on the line of its label.
async fn phone_look(a: &Admin) -> Result<String, String> {
    let tall: f64 = a.eval("(document.querySelector('[data-testid=field-a]')?.closest('.number-box')?.getBoundingClientRect().height ?? 0)").await?;
    if !(30.0..=50.0).contains(&tall) {
        return Err(format!("a number box is {tall} px tall on a phone, one control height is 44"));
    }
    let boxed: bool = a.eval("(() => { const t = document.querySelector('[data-testid=field-c-value]'); return !!t && getComputedStyle(t).borderTopWidth !== '0px' && !!document.querySelector('[data-testid=field-c] .calc-chip'); })()").await?;
    if !boxed {
        return Err("the calculated field has no filled box or no Calculated cue".into());
    }
    let off: f64 = a.eval("(() => { const n = document.querySelector('.field-changed-note'); const l = n?.parentElement?.querySelector('.label, legend, label'); if (!n || !l) return 0; const [x, y] = [n.getBoundingClientRect(), l.getBoundingClientRect()]; return Math.abs((x.top + x.height / 2) - (y.top + y.height / 2)); })()").await?;
    if off > 6.0 {
        return Err(format!("a Changed mark is {off} px off the line of its label"));
    }
    Ok(format!("on a phone a number box is {tall} px tall, a Changed mark is {off} px off its label"))
}

/// Save the item and read it back through the API; take the pictures when the run asks for them.
async fn saved(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let mut seen = String::new();
    if let Some(file) = crate::env::review_shot("calculated-fields-1440") {
        a.settled().await?;
        a.screenshot(&file).await?;
    }
    if let Some(file) = crate::env::review_shot("calculated-fields-390") {
        a.resize(390, 844).await?;
        a.settled().await?;
        seen = phone_look(a).await?;
        a.screenshot(&file).await?;
        a.resize(1440, 900).await?;
    }
    a.click("[data-testid=save]").await?;
    a.wait_until("the table", &format!("location.pathname === '/admin/content/{COLLECTION}'")).await?;
    let all = t.data(token, "GET", &format!("/items/{COLLECTION}"), Value::Null).await;
    let c = all.as_array().and_then(|l| l.first()).map(|i| i["c"].clone());
    if c != Some(json!(5)) {
        return Err(format!("the API reads c = {c:?}, not 5"));
    }
    Ok(format!("saved through the admin, the API reads c = 5 ({seen})"))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    make(t, &token).await?;
    let (number, link) = (offered(a, "a").await?, offered(a, "parent").await?);
    if !number.contains("Set a value") || link.contains("Set a value") || !link.contains("Show") {
        return Err(format!("the Rules tab offers {number} on a number and {link} on a link"));
    }
    let one = live(a).await?;
    let two = saved(a, t, &token).await?;
    Ok(format!("{one}; {two}"))
}

pub(crate) async fn calculated_fields(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("calculated-fields", true, d),
        Err(e) => r.record("calculated-fields", false, format!("{e} (at {})", a.path().await)),
    }
}
