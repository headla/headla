//! The right panel of a role's page (issues #351 and #423), checked by `roles-layout` (a helper of that step: it has no step of its
//! own): the facts in the order of the list, in words, with real dates; the right edge of the Access table beside the open panel
//! fades only while the table scrolls sideways.

use crate::driver::Admin;
use serde::Deserialize;

/// The labels of the facts of the panel, in order.
const FACT_LABELS: &str =
    "[...document.querySelectorAll('[data-testid=aside-facts] dt')].map(d => d.innerText.trim())";
/// The heights of the values of the facts of the panel, in pixels: a value is one line.
const FACT_HEIGHTS: &str = "[...document.querySelectorAll('[data-testid=aside-facts] dd')].map(d => d.getBoundingClientRect().height)";
/// The words of the facts of the panel, in order.
const FACT_VALUES: &str =
    "[...document.querySelectorAll('[data-testid=aside-facts] dd')].map(d => d.innerText.trim())";

/// Beside the open panel: whether the card of the role scrolls sideways, how far it is scrolled, and its fade (the mask image).
const TABLE: &str = "(() => { const b = document.querySelector('.role-body'); const s = getComputedStyle(b); \
    return { scrolls: b.scrollWidth > b.clientWidth + 1, faded: (s.maskImage || s.webkitMaskImage || 'none') !== 'none' }; })()";

#[derive(Deserialize)]
struct Table {
    scrolls: bool,
    faded: bool,
}

/// The panel of the demo role Editor, then of the role of all visitors.
pub(super) async fn check(a: &Admin) -> Result<String, String> {
    a.goto("/admin/roles/018f0000-0000-7000-8000-00000000000e").await?;
    a.wait("[data-testid=role-page]").await?;
    if a.count("[data-testid=toggle-aside]").await == 0 {
        return Err("the role page has no button for its right panel".into());
    }
    open(a).await?;
    let labels: Vec<String> = a.eval(FACT_LABELS).await?;
    let values: Vec<String> = a.eval(FACT_VALUES).await?;
    let heights: Vec<f64> = a.eval(FACT_HEIGHTS).await?;
    let fade = fade(a).await;
    a.click("[data-testid=toggle-aside]").await?;
    let fade = fade?;
    facts(&labels, &values, &heights)?;
    let anon = anon_members(a).await?;
    Ok(format!("the role panel names {} facts in words with real dates; the role of all visitors says {anon:?}; {fade}", values.len()))
}

/// Issue #423: the right edge of the Access table beside the open panel fades only while the table scrolls sideways. At a window as
/// wide as a big screen the table fits: no fade over its Delete buttons. At a narrow one it scrolls: the edge fades, and the fade goes
/// at the end of the scroll. The window is put back to its usual size after.
async fn fade(a: &Admin) -> Result<String, String> {
    let mut seen = vec![];
    for width in [1920, 1024] {
        a.resize(width, 900).await?;
        a.wait_until("the new width", &format!("window.innerWidth === {width}")).await?;
        // The layout and the scroll's timeline follow the new width a frame later.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let t: Table = a.eval(TABLE).await?;
        if t.faded != t.scrolls {
            a.resize(1280, 800).await?;
            return Err(format!("at {width} px the Access table beside the panel {} sideways and its edge {} faded", if t.scrolls { "scrolls" } else { "does not scroll" }, if t.faded { "is" } else { "is not" }));
        }
        if t.scrolls {
            a.eval::<f64>("(() => { const b = document.querySelector('.role-body'); b.scrollLeft = b.scrollWidth; return b.scrollLeft; })()").await?;
            let end = a.wait_until("the fade to go at the end of the scroll", &format!("!({TABLE}).faded")).await;
            a.eval::<f64>("(() => { const b = document.querySelector('.role-body'); b.scrollLeft = 0; return 0; })()").await?;
            if end.is_err() {
                a.resize(1280, 800).await?;
                return Err(format!("at {width} px the edge of the Access table is still faded at the end of its scroll, over the Delete buttons"));
            }
        }
        seen.push(format!("{width} px: {}", if t.scrolls { "scrolls and fades" } else { "fits, no fade" }));
    }
    a.resize(1280, 800).await?;
    Ok(format!("the Access table beside the panel at {}", seen.join(", ")))
}

/// Open the right panel of the page when it is closed, and wait for its facts.
async fn open(a: &Admin) -> Result<(), String> {
    if a.count("[data-testid=toggle-aside].active").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=aside-facts]").await?;
    // The panel slides open: what is measured is the panel at its whole width.
    a.wait_until(
        "the panel to have opened to its whole width",
        "(() => { const open = () => { const p = document.createElement('div'); p.style.cssText = 'position:absolute;visibility:hidden;width:var(--aside-w-open)'; document.body.append(p); const w = p.getBoundingClientRect().width; p.remove(); return w; }; const s = document.querySelector('[data-testid=app-aside]'); return !!s && Math.abs(s.getBoundingClientRect().width - open()) < 1; })()",
    )
    .await
}

/// The facts of the role, in this order: the member count, built in, the two-factor rule, when it was created and last changed, by whom;
/// each in words on one line, the member count as the list says it and the two times as dates (issue #423: "Unknown" and "Never").
fn facts(labels: &[String], values: &[String], heights: &[f64]) -> Result<(), String> {
    let want = ["Members", "Built-in", "Require two-factor", "Created", "Last changed", "Changed by"];
    if labels.iter().map(String::as_str).ne(want) {
        return Err(format!("the facts of the role are {labels:?}, not {want:?} (no id, no description, no kind)"));
    }
    if values.len() != labels.len() {
        return Err(format!("the role panel names {} facts but shows {} values ({values:?})", labels.len(), values.len()));
    }
    if values.iter().any(|v| v.is_empty() || v.contains("undefined") || v.contains("null") || v.contains("[object") || key_like(v)) {
        return Err(format!("the role panel shows {values:?} (a fact with no words, a placeholder or a key)"));
    }
    let members = values.first().map(String::as_str).unwrap_or_default();
    let counted = members.split_once(' ').is_some_and(|(n, w)| n.parse::<usize>().is_ok() && matches!(w, "member" | "members"));
    if !counted {
        return Err(format!("the member count reads {members:?}, not \"N members\""));
    }
    let dated = |v: &String| v.chars().any(|c| c.is_ascii_digit()) && v != "Never" && v != "Unknown";
    if !values.iter().skip(3).take(2).all(dated) {
        return Err(format!("the role's times read {:?}, not dates", values.get(3..5)));
    }
    if heights.iter().any(|h| *h > 24.0) {
        return Err(format!("a fact of the role panel wraps onto a second line (row heights {heights:?})"));
    }
    Ok(())
}

/// The panel of the built-in role every visitor has says so, as the list of roles does (issue #423: it said "0").
async fn anon_members(a: &Admin) -> Result<String, String> {
    a.goto("/admin/roles/018f0000-0000-7000-8000-000000000001").await?;
    a.wait("[data-testid=role-page]").await?;
    open(a).await?;
    let values: Vec<String> = a.eval(FACT_VALUES).await?;
    a.click("[data-testid=toggle-aside]").await?;
    match values.first() {
        Some(v) if v == "All visitors" => Ok(v.clone()),
        other => Err(format!("the panel of the role of all visitors names its members {other:?}, not \"All visitors\"")),
    }
}

/// A word that looks like a key of the message catalogue (`shell-panel-not-recorded`) rather than text.
fn key_like(v: &str) -> bool {
    v.split_whitespace().any(|w| w.len() > 8 && w.matches('-').count() >= 2 && w.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
}
