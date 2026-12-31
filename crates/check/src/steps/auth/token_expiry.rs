//! Issue #1384: a day picked in the token form is sent as the exact moment that day ends for the person, and the list shows the picked day.
//! With the person's zone set to Yangon (its day ends before the day in UTC does) and to New York (its day ends after), a typed day is stored as
//! the right moment, shown as that day in the list, and its tooltip has the moment with the offset. A preset fills the box with a day counted on the
//! calendar and empties it again; text that is no day is not sent. The presets are measured at 1280 and 390 px, with pictures at 1440 and 390 px.
//!
//! New file: the closest step, `tokens` (`tokens.rs`), makes one token without an end and uses it; two zones, each with its own page load and
//! token, would push that file over its size limit.

use crate::steps::prelude::*;

crate::steps::auto_step!("tokens-expiry", 390, |c, r| {
    let Some(a) = c.admin else {
        return r.record("tokens-expiry", false, "needs the browser");
    };
    match checked(a, c.target).await {
        Ok(d) => r.record("tokens-expiry", true, d),
        Err(e) => r.record("tokens-expiry", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The day is not 28 December 2090, by which `look-914` finds the tokens it made itself.
/// (the zone, the moment 30 December 2090 ends there in UTC, the same moment as the tooltip writes it).
const ENDS: [(&str, &str, &str); 2] = [
    ("Asia/Yangon", "2090-12-30T17:29:59Z", "2090-12-30T23:59:59+06:30 Asia/Yangon"),
    ("America/New_York", "2090-12-31T04:59:59Z", "2090-12-30T23:59:59-05:00 America/New_York"),
];

/// The day box of the dialog, and its value.
const BOX: &str = "[data-testid=token-expires]";
const VALUE: &str = "document.querySelector('[data-testid=token-expires]')?.dataset.value";

/// The name of the token made for a zone: a short one ("In New York"), as revoked tokens stay in the list and `look-914` measures its name column.
fn name_of(zone: &str) -> String {
    format!("In {}", zone.rsplit('/').next().unwrap_or(zone).replace('_', " "))
}

/// The row of the token made for a zone is marked, so the pointer can be moved onto its cell.
fn mark(name: &str) -> String {
    format!(
        "(() => {{ const r = [...document.querySelectorAll('[data-testid=token-row]')].find(r => r.innerText.includes({name:?})); \
         if (!r) return ''; r.setAttribute('data-expiry', 'on'); return r.querySelector(\"[id$='-c-expires']\").innerText; }})()"
    )
}

/// The presets: each as high as the day box, all on one line inside the dialog, none cut off; on a phone at least 44 px high.
const PRESETS: &str = "(() => { const p = [...document.querySelectorAll('.date-presets .btn')].map(b => [b, b.getBoundingClientRect()]), \
    field = document.querySelector('[data-testid=token-expires]').closest('.field-box').getBoundingClientRect(), least = innerWidth <= 600 ? 44 : 0; \
    return [p.length === 4, p.every(([, r]) => Math.abs(r.height - field.height) <= 1 && r.height >= least), new Set(p.map(([, r]) => Math.round(r.top))).size === 1, \
      p.every(([b, r]) => b.scrollWidth <= b.clientWidth + 1 && r.right <= field.right + 1), Math.abs(p[0][1].left - field.left) <= 1]; })()";

/// Read times in `zone` (None: no zone of the person's own), as the account page saves it.
async fn read_in(t: &Target, admin: &str, zone: Option<&str>) -> Result<(), String> {
    let r = t.send(Some(admin), "PATCH", "/users/me/preferences", json!({"time_zone": zone})).await;
    if r.status / 100 != 2 {
        return Err(format!("the zone {zone:?} was not saved: {} {}", r.status, r.text));
    }
    Ok(())
}

async fn open_dialog(a: &Admin, name: &str) -> Result<(), String> {
    a.goto("/admin/tokens").await?;
    a.wait("[data-testid=tokens-table]").await?;
    a.click("[data-testid=new-token]").await?;
    a.wait("[data-testid=token-modal]").await?;
    a.type_into("[data-testid=token-name]", name).await
}

/// Press the preset `n`, which has to make the value of the box `want` and be pressed itself exactly when the box holds a day.
async fn press_preset(a: &Admin, n: i64, want: &str) -> Result<(), String> {
    a.click(&format!("[data-testid=token-expires-in-{n}]")).await?;
    let pressed = !want.is_empty();
    let seen = format!("{VALUE} === {want:?} && document.querySelector('[data-testid=token-expires-in-{n}]').getAttribute('aria-pressed') === '{pressed}'");
    a.wait_until(&format!("the preset of {n} days to make the box {want:?}"), &seen).await
}

/// The presets of the open dialog, in the zone `zone`: 7 days from today there, and nothing again.
async fn presets(a: &Admin, zone: &str) -> Result<(), String> {
    let day: String = a
        .eval(&format!(
            "(() => {{ const d = new Date(new Intl.DateTimeFormat('en-CA', {{ timeZone: {zone:?} }}).format(new Date()) + 'T00:00:00Z'); \
             d.setUTCDate(d.getUTCDate() + 7); return d.toISOString().slice(0, 10); }})()"
        ))
        .await?;
    press_preset(a, 7, &day).await?;
    // The box writes the day with its month in words, never as "01/04/2027", which reads as two days.
    let shown: String = a.eval(&format!("document.querySelector({BOX:?}).value")).await?;
    if shown.contains('/') || !shown.chars().any(char::is_alphabetic) {
        return Err(format!("the day box shows {shown:?}, not a day with its month in words"));
    }
    looks(a, 1440).await?;
    a.at_phone(async || looks(a, 390).await).await?;
    press_preset(a, 7, "").await
}

async fn looks(a: &Admin, width: u32) -> Result<(), String> {
    let facts: Vec<bool> = a.eval(PRESETS).await?;
    if facts != [true; 5] {
        return Err(format!("the presets for {width} px (four, as high as the box, on one line, whole, from its left edge): {facts:?}"));
    }
    match crate::env::review_shot(&format!("tokens-expiry-{width}")) {
        Some(file) if width > 600 => {
            a.resize(width, 900).await?;
            a.screenshot(&file).await?;
            a.clear_size().await
        }
        Some(file) => a.screenshot(&file).await,
        None => Ok(()),
    }
}

/// Text that is no day is said and not sent: the dialog stays and shows no secret.
async fn no_day(a: &Admin) -> Result<(), String> {
    a.type_into(BOX, "31/31/2090").await?;
    // The box says it when the person leaves it; the message under it moves the button down, so it comes before the click.
    a.press("Tab").await?;
    a.wait("[data-testid=token-modal] .error-text").await?;
    a.click("[data-testid=token-create]").await?;
    a.wait("[data-testid=token-modal] .alert").await?;
    let said: String = a.eval("document.querySelector('[data-testid=token-modal] .alert').innerText").await?;
    let made: bool = a.eval("!!document.querySelector('[data-testid=new-token-secret]')").await?;
    if made || !said.contains("Expires") {
        return Err(format!("a text that is no day: made {made}, said {said:?}"));
    }
    Ok(())
}

/// The token made in `zone` with the day 30 December 2090: its stored moment, its cell and its tooltip.
async fn made_in(a: &Admin, t: &Target, admin: &str, end: (&str, &str, &str)) -> Result<String, String> {
    let (zone, moment, tooltip) = end;
    let name = name_of(zone);
    open_dialog(a, &name).await?;
    a.type_into(BOX, "2090-12-30").await?;
    a.click("[data-testid=token-create]").await?;
    a.wait("[data-testid=new-token-secret]").await?;
    a.click("[data-testid=token-done]").await?;
    a.wait_until("the row of the new token", &format!("{} !== ''", mark(&name))).await?;
    let list = t.send(Some(admin), "GET", "/tokens", Value::Null).await;
    let stored = list.data().as_array().into_iter().flatten().find(|r| r["name"] == name.as_str()).map(|r| r["expires"].clone());
    let cell: String = a.eval(&mark(&name)).await?;
    a.hover("[data-expiry=on] [id$='-c-expires']").await?;
    let tip = "document.querySelector('[data-testid=tooltip]')?.innerText ?? ''";
    a.wait_until("the tooltip of the end", &format!("({tip}).includes({zone:?})")).await?;
    let tip: String = a.eval(tip).await?;
    if stored != Some(json!(moment)) || !cell.trim().starts_with("Dec 30, 2090 at 23:59:59") || tip.trim() != tooltip {
        return Err(format!("in {zone}: stored {stored:?} (want {moment}), the cell {cell:?}, the tooltip {tip:?} (want {tooltip})"));
    }
    Ok(format!("{zone} {moment}"))
}

async fn run(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let mut seen = vec![];
    for end in ENDS {
        read_in(t, admin, Some(end.0)).await?;
        seen.push(made_in(a, t, admin, end).await?);
        open_dialog(a, "Not made").await?;
        presets(a, end.0).await?;
    }
    no_day(a).await?;
    Ok(format!("30 December 2090 is sent as the end of that day ({}), and the list shows that moment with its seconds and zone, as the tooltip does; a preset fills and empties the box; text that is no day is not sent", seen.join(", ")))
}

/// Revoke the tokens this step made.
async fn revoke(t: &Target, admin: &str) -> Result<(), String> {
    let list = t.send(Some(admin), "GET", "/tokens", Value::Null).await;
    let mine = |r: &&Value| r["status"] == "active" && ENDS.iter().any(|e| r["name"] == name_of(e.0));
    let paths = list.data().as_array().into_iter().flatten().filter(mine).filter_map(|r| r["id"].as_str());
    let paths: Vec<String> = paths.map(|id| format!("/tokens/{id}")).collect();
    crate::clean::remove(t, admin, paths).await
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    // A token a stopped run left would be a second row of the same name.
    revoke(t, &admin).await?;
    let seen = run(a, t, &admin).await;
    let _ = a.clear_size().await;
    let back = [read_in(t, &admin, None).await, revoke(t, &admin).await];
    let _ = a.goto("/admin/").await;
    crate::clean::all(seen, back)
}
