//! The time zone of the admin (issue #109): with no zone of their own a person sees times in the project's default zone; a zone
//! chosen on the account page wins and is saved with the account; the activity list, its tooltip and the right panel all show the
//! same time in that zone and the tooltip names it; with no zone anywhere the browser's own is used, by its one name (a browser set
//! to the old name `Asia/Rangoon` shows `Asia/Yangon`); the settings page saves the project's default. With `HEADLA_CHECK_SHOTS`
//! set it saves the account card and the settings field at 1440 and 390 px in `shots/review-109/`.
//!
//! New file: the closest step, `languages` (`language.rs`), chooses the language on the same account page, but that file is at its
//! size limit and its run already holds five parts; the time zone also needs the project setting and the browser's zone.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("time-zones", 399, |c, r| {
    let Some(a) = c.admin else {
        return r.record("time-zones", false, "needs the browser");
    };
    let token = match c.target.admin_token().await {
        Ok(t) => t,
        Err(e) => return r.record("time-zones", false, e),
    };
    // The project's settings this step changes are put back however it ends (issue #463).
    let result = crate::steps::settings::kept::kept(c.target, run(a, c.target, &token)).await;
    // However the step ends: no zone of the account, none of the project, the browser's own zone again.
    let _ = set(c.target, &token, "/users/me/preferences", json!({"time_zone": null})).await;
    let _ = set(c.target, &token, "/settings", json!({"default_time_zone": null})).await;
    let _ = browser_zone(a, "").await;
    let _ = a.clear_size().await;
    // Leave the settings page it ends on, loaded again at the normal size, so the next step starts from a fresh page.
    let _ = a.goto("/admin/").await;
    match result {
        Ok(d) => r.record("time-zones", true, d),
        Err(e) => r.record("time-zones", false, format!("{e} (at {})", a.path().await)),
    }
});

/// `PATCH` `path` with `body` as the administrator; the answer's data.
async fn set(t: &Target, token: &str, path: &str, body: Value) -> Result<Value, String> {
    let r = t.send(Some(token), "PATCH", path, body).await;
    if r.status / 100 != 2 {
        return Err(format!("PATCH {path}: {} {}", r.status, r.text));
    }
    Ok(r.data().clone())
}

/// Set the zone the browser says it is in (empty: its own again), as the browser's settings do.
async fn browser_zone(a: &Admin, zone: &str) -> Result<(), String> {
    use chromiumoxide::cdp::browser_protocol::emulation::SetTimezoneOverrideParams;
    a.page
        .execute(SetTimezoneOverrideParams::new(zone))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The time the first row of the activity list shows.
const FIRST_ROW: &str = "(() => { const r = document.querySelector('[data-testid=activity-row]'); if (!r) return null; \
    return { time: r.querySelector('.when-line')?.textContent ?? '' }; })()";

/// The tooltip of the first row's time cell, as the pointer shows it (the table's own tooltip, not a `title`, as `tips` reads it).
///
/// The pointer may still stand on a button of the table's head, whose own tooltip (issue #511) shows until the pointer has moved: the
/// step waits for the tooltip that names `zone`. When none comes, the text that is there is read, and `list_in` refuses it.
async fn time_tip(a: &Admin, zone: &str) -> Result<String, String> {
    a.hover("[data-testid=activity-row] [id$='-c-timestamp']").await?;
    a.wait("[data-testid=tooltip]").await?;
    let named = format!("(document.querySelector('[data-testid=tooltip]')?.innerText ?? '').includes({zone:?})");
    let _ = a.wait_until("the tooltip of the time", &named).await;
    let tip: String = a.eval("document.querySelector('[data-testid=tooltip]')?.innerText ?? ''").await?;
    // Move the pointer off, so the tooltip does not cover the row the next part clicks.
    a.hover("[data-testid=app-aside], h1").await?;
    Ok(tip)
}

/// The activity list (loaded again, so the admin reads the zones afresh): the first row's time is the newest entry's in `zone`, and
/// its tooltip names `zone`.
async fn list_in(a: &Admin, t: &Target, token: &str, zone: &str) -> Result<Value, String> {
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    a.settled().await?;
    let newest = t.send(Some(token), "GET", "/activity?limit=1", Value::Null).await;
    let stamp = newest.data()[0]["timestamp"].as_str().unwrap_or_default().to_string();
    let js = format!(
        "new Date({stamp:?}).toLocaleTimeString('en-GB', {{ timeZone: {zone:?}, hour: '2-digit', minute: '2-digit', hour12: false }})"
    );
    let want: String = a.eval(&js).await?;
    let mut row: Value = a.eval(FIRST_ROW).await?;
    row["tips"] = time_tip(a, zone).await?.into();
    let time = row["time"].as_str().unwrap_or_default();
    let tips = row["tips"].as_str().unwrap_or_default();
    if !time.contains(&want) || !tips.contains(zone) || !tips.contains(&want) {
        return Err(format!("in {zone} the newest entry ({stamp}) should read {want}: the row says {row}"));
    }
    Ok(row)
}

/// The right panel of the first row says the same moment as the row, in the same zone: the panel writes it in full (with its seconds
/// and the zone's name), so it holds the row's day and clock and names `zone`.
async fn panel_agrees(a: &Admin, row: &Value, zone: &str) -> Result<(), String> {
    a.click("[data-testid=activity-row]").await?;
    let when_js = "(() => { const dt = [...document.querySelectorAll('[data-testid=app-aside] dt')].find(d => d.innerText === 'When'); return dt ? dt.nextElementSibling.innerText : ''; })()";
    a.wait_until("the panel's time", &format!("{when_js} !== ''")).await?;
    let when: String = a.eval(when_js).await?;
    let time = row["time"].as_str().unwrap_or_default();
    let (day, clock) = time.trim().split_once(" at ").unwrap_or((time, ""));
    let clock = clock.get(..5).unwrap_or_default();
    if day.is_empty() || clock.is_empty() || !when.contains(day) || !when.contains(clock) || !when.contains(zone) {
        return Err(format!("the panel says {when:?}, the row {time:?}"));
    }
    Ok(())
}

/// The project's default, then the person's own zone chosen on the account page.
async fn own_beats_project(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    set(t, token, "/users/me/preferences", json!({"time_zone": null})).await?;
    set(t, token, "/settings", json!({"default_time_zone": "America/New_York"})).await?;
    let row = list_in(a, t, token, "America/New_York").await?;
    panel_agrees(a, &row, "America/New_York").await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=account-time-zone]").await?;
    // A zone is named in words with its city and offset, never by its id with a slash (review 2 of issue #109).
    a.wait_until("the project's default named", "(t => t.includes('Project default: New York (UTC-05:00)') && !t.includes('America/'))(document.querySelector('[data-testid=time-zone-card]').innerText)").await?;
    a.choose("[data-testid=account-time-zone]", "Asia/Yangon").await?;
    let me = t.send(Some(token), "GET", "/users/me/preferences", Value::Null).await;
    let mut saved = me.data()["time_zone"].clone();
    for _ in 0..20 {
        if saved == "Asia/Yangon" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        saved = t.send(Some(token), "GET", "/users/me/preferences", Value::Null).await.data()["time_zone"].clone();
    }
    if saved != "Asia/Yangon" {
        return Err(format!("the account holds {saved}, not Asia/Yangon"));
    }
    // The chosen zone reads with its offset, so a person sees what the name means.
    a.wait_until("the zone with its offset", "(t => t.includes('Yangon (UTC+06:30)') && !t.includes('Asia/'))(document.querySelector('[data-testid=time-zone-card]').innerText)").await?;
    let row = list_in(a, t, token, "Asia/Yangon").await?;
    panel_agrees(a, &row, "Asia/Yangon").await?;
    // The person's profile shows the zone to whoever reads it (review of issue #109).
    let me = t.send(Some(token), "GET", "/users/me", Value::Null).await;
    let id = me.data()["id"].as_str().unwrap_or_default().to_string();
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-time-zone]").await?;
    a.wait_until("the profile's zone", "(v => v === 'Yangon (UTC+06:30)')(document.querySelector('[data-testid=user-time-zone]').value)").await
}

/// No zone anywhere: a browser that says `Asia/Rangoon` shows `Asia/Yangon`, on the account page and in the tooltips.
async fn browser_by_one_name(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    set(t, token, "/users/me/preferences", json!({"time_zone": null})).await?;
    set(t, token, "/settings", json!({"default_time_zone": null})).await?;
    browser_zone(a, "Asia/Rangoon").await?;
    let row = list_in(a, t, token, "Asia/Yangon").await?;
    if row["tips"].as_str().unwrap_or_default().contains("Rangoon") {
        return Err(format!("the old name is shown: {row}"));
    }
    a.goto("/admin/account").await?;
    a.wait("[data-testid=time-zone-card]").await?;
    a.wait_until("the browser's zone by its one name", "(t => t.includes(\"This browser's zone: Yangon (UTC+06:30)\") && !t.includes('Rangoon'))(document.querySelector('[data-testid=time-zone-card]').innerText)").await?;
    browser_zone(a, "").await
}

/// The settings page saves the project's default.
async fn settings_saves_default(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=time-zone-input]").await?;
    a.choose("[data-testid=time-zone-input]", "Europe/Berlin").await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_until("the save bar to go", "!document.querySelector('[data-testid=save-bar]')").await?;
    let saved = t.send(Some(token), "GET", "/settings", Value::Null).await;
    if saved.data()["default_time_zone"] != "Europe/Berlin" {
        return Err(format!("the project holds {}", saved.data()["default_time_zone"]));
    }
    Ok(())
}

/// The select of `field` at 1440 and 390 px: its text is whole, it stays inside the window, is at least 44 px high on a phone and, on
/// the account page, is as wide as the language select above it (review 3 of issue #109); a picture of `card` is saved when asked.
async fn looks_right(a: &Admin, (page, field, card): (&str, &str, &str)) -> Result<(), String> {
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.goto(page).await?;
        a.wait(field).await?;
        a.settled().await?;
        let js = format!("(() => {{ const f = document.querySelector('{field}'); const b = f.getBoundingClientRect(); \
            const t = f.querySelector('.select-value, span') ?? f; \
            const s = document.querySelector('[data-testid=sessions-table]'); \
            const fits = !s || s.getBoundingClientRect().right <= s.parentElement.getBoundingClientRect().right + 1; \
            const l = document.querySelector('[data-testid=account-language]'); \
            const same = !l || Math.abs(l.getBoundingClientRect().width - b.width) < 1; \
            return [t.scrollWidth <= t.clientWidth + 1, b.right <= innerWidth, b.height >= ({w} <= 600 ? 44 : 0), document.documentElement.scrollWidth <= innerWidth + 1, fits, same]; }})()");
        let facts: Vec<bool> = a.eval(&js).await?;
        if facts.iter().any(|ok| !ok) {
            return Err(format!("{field} at {w} px (whole, inside, tall enough, no sideways scroll, sessions inside their card, as wide as the language select): {facts:?}"));
        }
        if crate::env::get("HEADLA_CHECK_SHOTS").is_ok() {
            // A picture of the card alone: a picture of the window scrolled to it shows the page's sticky tab bar over the text above.
            let dir = crate::shots::review_dir(109).await?;
            let name = card.trim_matches(|c| c == '[' || c == ']').replace("data-testid=", "");
            let element = format!("document.querySelector('{card}').closest('.card, .setting') ?? document.querySelector('{card}')");
            a.screenshot_scaled(&element, &dir.join(format!("{name}-{w}x{h}.png")), 0.5).await?;
        }
    }
    a.clear_size().await
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    own_beats_project(a, t, token).await?;
    looks_right(a, ("/admin/account", "[data-testid=account-time-zone]", "[data-testid=time-zone-card]")).await?;
    browser_by_one_name(a, t, token).await?;
    settings_saves_default(a, t, token).await?;
    looks_right(a, ("/admin/settings", "[data-testid=time-zone-input]", "[data-testid=time-zone-input]")).await?;
    Ok("the project's default (America/New_York), then the person's own zone (Asia/Yangon) in the activity list, its tooltip and \
        the right panel; a browser set to Asia/Rangoon shows Asia/Yangon; the settings page saves the default; the fields are whole \
        at 1440 and 390 px"
        .into())
}
