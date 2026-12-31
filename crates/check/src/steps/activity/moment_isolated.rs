//! Issue #1834: in Arabic a date of the activity list, with its day, clock and zone, is isolated from the text around it, and reads in the
//! right order: the day stands right of its month, the clock left of the month, and the zone at the left end. The closest step is
//! `tokens-names` (`auth/tokens_names.rs`): it checks the same order in the tokens table; this one reads another place that draws a date
//! (the activity list), and that step has no room left for it (300 lines).

use crate::steps::prelude::*;

crate::steps::auto_step!("moment-isolated", 927, |c, r| {
    match checked(c.base).await {
        Ok(d) => r.record("moment-isolated", true, d),
        Err(e) => r.record("moment-isolated", false, e),
    }
});

/// Every date drawn in a row of the list: whether it and its parts are isolated, and where its day, month, clock and zone are drawn.
const PARTS: &str = "[...document.querySelectorAll('.dt-body-row .moment')].filter(m => m.getClientRects().length).map(m => { \
    const nodes = []; const walk = document.createTreeWalker(m, NodeFilter.SHOW_TEXT); while (walk.nextNode()) nodes.push(walk.currentNode); \
    const text = nodes.map(n => n.data).join(''), left = (re) => { const hit = re.exec(text); if (!hit) return null; let at = hit.index, n = 0; \
      while (at >= nodes[n].data.length && n < nodes.length - 1) { at -= nodes[n].data.length; n++; } \
      const r = document.createRange(); r.setStart(nodes[n], at); r.setEnd(nodes[n], at + 1); return r.getBoundingClientRect().left; }; \
    return { text, isolated: [m, ...m.querySelectorAll('.moment-half')].every(e => getComputedStyle(e).unicodeBidi === 'isolate'), day: left(/[\\d\\u0660-\\u0669]+/), month: left(/[\\u0600-\\u06ff]+/), clock: left(/[\\d\\u0660-\\u0669]+[:\\u066b][\\d\\u0660-\\u0669]+/), zone: left(/[A-Z]{3,}[+\\d:]*\\s*$/) }; })";

/// The "Checked …" sentence of the server status page: text stands beside the date, which is isolated by marks (U+2068, U+2069) round it.
/// `label` is where the first letter of the sentence is drawn; in a right-to-left line it stands right of the date.
const CHECKED: &str = "[...document.querySelectorAll('[data-testid=status-checked]')].filter(m => m.getClientRects().length).map(m => { \
    const nodes = []; const walk = document.createTreeWalker(m, NodeFilter.SHOW_TEXT); while (walk.nextNode()) nodes.push(walk.currentNode); \
    const text = nodes.map(n => n.data).join(''), from = text.indexOf('\\u2068') + 1, to = text.indexOf('\\u2069'), inner = text.slice(from, to), \
      at = (i) => { let n = 0; while (i >= nodes[n].data.length && n < nodes.length - 1) { i -= nodes[n].data.length; n++; } \
        const r = document.createRange(); r.setStart(nodes[n], i); r.setEnd(nodes[n], i + 1); return r.getBoundingClientRect().left; }, \
      left = (re) => { const hit = re.exec(inner); return hit ? at(from + hit.index) : null; }; \
    return { text, isolated: from > 0 && to > from && from > 1, label: at(0), day: left(/[\\d\\u0660-\\u0669]+/), month: left(/[\\u0600-\\u06ff]+/), \
      clock: left(/[\\d\\u0660-\\u0669]+[:\\u066b][\\d\\u0660-\\u0669]+/), zone: left(/[A-Z]{3,}[+\\d:]*\\s*$/) }; })";

/// Judge the dates read in `place` (this step, and `tokens-names`); a place with no date is a fault too.
/// A place that reports a `label` (text beside the date) must draw that text right of the date, as the sentence reads.
pub fn judge(all: &[Value], place: &str) -> Result<(), String> {
    if all.is_empty() {
        return Err(format!("no date with a clock is shown in {place} in ar"));
    }
    for p in all {
        if p["isolated"] != json!(true) {
            return Err(format!("a date in ar is not isolated from the text around it: {p}"));
        }
        let at = |k: &str| p[k].as_f64();
        match (at("day"), at("month"), at("clock"), at("zone")) {
            (Some(day), Some(month), Some(clock), Some(zone)) if day > month && zone < clock && clock < month => {}
            _ => return Err(format!("a date in ar reads in the wrong order, or a part of it is missing: {p}")),
        }
        if let (Some(label), Some(day)) = (at("label"), at("day")) {
            if label <= day {
                return Err(format!("the text beside a date in ar is not at the right of it: {p}"));
            }
        }
    }
    Ok(())
}

async fn checked(base: &str) -> Result<String, String> {
    let a = Admin::open_in_language(base, 1440, 900, "ar").await?;
    let seen = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        a.goto("/admin/activity").await?;
        a.wait_loaded(".dt-body-row .moment").await?;
        let all: Vec<Value> = a.eval(PARTS).await?;
        judge(&all, "the activity list")?;
        crate::steps::ui::hub::go(&a, "nav-server").await?;
        a.wait_loaded("[data-testid=status-checked]").await?;
        let beside: Vec<Value> = a.eval(CHECKED).await?;
        judge(&beside, "the sentence the server status page says when it checked")
    }
    .await;
    a.close().await;
    seen?;
    Ok("in Arabic every date of the activity list, and the date in the sentence of the server status page, is isolated from the text beside it, and its day, clock and zone read in order".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `a_token_that_cannot_be_made_leaves_none_of_the_others_live` (`auth/tokens_names.rs`); it cannot be extended,
    // because it tests the making of tokens, and this one judges what the browser read.
    #[test]
    fn a_date_that_is_not_isolated_or_reads_in_the_wrong_order_is_refused() {
        let good = json!({"isolated": true, "day": 9.0, "month": 5.0, "clock": 3.0, "zone": 1.0});
        assert!(judge(std::slice::from_ref(&good), "x").is_ok());
        assert!(judge(&[], "x").is_err());
        let mut loose = good.clone();
        loose["isolated"] = json!(false);
        assert!(judge(&[loose], "x").unwrap_err().contains("not isolated"));
        let mut turned = good.clone();
        turned["zone"] = json!(4.0);
        assert!(judge(&[turned], "x").unwrap_err().contains("wrong order"));
        let mut beside = good.clone();
        beside["label"] = json!(10.0);
        assert!(judge(std::slice::from_ref(&beside), "x").is_ok());
        beside["label"] = json!(9.0);
        assert!(judge(&[beside], "x").unwrap_err().contains("beside"));
        let mut missing = good;
        missing["clock"] = Value::Null;
        assert!(judge(&[missing], "x").is_err());
    }
}
