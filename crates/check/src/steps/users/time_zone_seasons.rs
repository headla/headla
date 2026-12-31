//! The browser reads a real zone's clock on both sides of a change of summer time (review 2 of issue #109): two changes of one
//! person made for the step, on 15 January and 15 July 2026 at 12:00 UTC, read in America/New_York (the project's default) as 07:00 at -05:00 and
//! 08:00 at -04:00, in the list cell and in the tooltip's clock and offset. The unit tests of `Zone` take the wall clock as given; this
//! step proves that the admin's own reading of the clock (`platform::time::wall_clock` through the browser's zone database) finds
//! the offset each instant had, not today's.
//!
//! It also presses the filter's Today with a project zone far from the browser's, which must give that zone's day.
//!
//! New file: the closest step, `time-zones` (`time_zone.rs`), reads only today's newest entry in New York and Yangon; it would pass
//! with one offset for the whole year, and adding stored entries with old dates there would push that file over its size limit.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

/// The item the two stored changes name.
const ITEM: &str = "time-zone-seasons-109";

/// (the instant in UTC, the day as the cell writes it, the time in New York with its offset, whose clock the cell and tooltip show).
const SEASONS: [(&str, &str, &str); 2] = [
    ("2026-01-15T12:00:00Z", "Jan 15, 2026", "2026-01-15T07:00:00-05:00 America/New_York"),
    ("2026-07-15T12:00:00Z", "Jul 15, 2026", "2026-07-15T08:00:00-04:00 America/New_York"),
];

crate::steps::auto_step!("time-zone-seasons", 399, |c, r| {
    let Some(a) = c.admin else {
        return r.record("time-zone-seasons", false, "needs the browser");
    };
    let Some(local) = c.target.local() else {
        return r.record("time-zone-seasons", true, "skipped: the server is not in this process, so no old change can be stored");
    };
    let token = match c.target.admin_token().await {
        Ok(t) => t,
        Err(e) => return r.record("time-zone-seasons", false, e),
    };
    let result = crate::steps::settings::kept::kept(c.target, run(a, c.target, &local.db.pool, &token)).await;
    // However the step ends the person goes (`kept` puts the project's zone back). The log is append-only, so the two old
    // entries stay; a person made afresh on the next run has none of them.
    let _ = sqlx::query("DELETE FROM headla_users WHERE email = $1").bind(PERSON).execute(&local.db.pool).await;
    let _ = a.goto("/admin/").await;
    match result {
        Ok(d) => r.record("time-zone-seasons", true, d),
        Err(e) => r.record("time-zone-seasons", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The person the two changes belong to: made for this step, so their Activity tab holds only these two.
const PERSON: &str = "seasons-109@example.com";

/// Make the person and store their changes on the winter and the summer day; the person's id.
async fn store(t: &Target, pool: &sqlx::PgPool, token: &str) -> Result<String, String> {
    // A person a stopped run left behind goes first, so the address is free.
    let _ = sqlx::query("DELETE FROM headla_users WHERE email = $1").bind(PERSON).execute(pool).await;
    let body = json!({"email": PERSON, "password": "seasons pass for tests 109"});
    let made = t.send(Some(token), "POST", "/users", body).await;
    let id = made.data()["id"].as_str().unwrap_or_default().to_string();
    if id.is_empty() {
        return Err(format!("could not make the person: {} {}", made.status, made.text));
    }
    for (at, _, _) in SEASONS {
        sqlx::query("INSERT INTO headla_activity (action, user_id, timestamp, collection, item) VALUES ('update', $1, CAST($2 AS timestamptz), 'articles', $3)")
            .bind(&id)
            .bind(at)
            .bind(ITEM)
            .execute(pool)
            .await
            .map_err(|e| format!("could not store the change of {at}: {e}"))?;
    }
    Ok(id)
}

/// The row whose time cell starts with `day` is marked `data-season`, so the pointer can be moved onto its cell.
fn mark(day: &str, n: usize) -> String {
    format!(
        "(() => {{ const r = [...document.querySelectorAll('[data-testid=user-activity-row]')].find(r => \
         (r.querySelector(\"[id$='-c-timestamp']\")?.innerText ?? '').startsWith({day:?})); \
         if (!r) return ''; r.setAttribute('data-season', '{n}'); return r.querySelector(\"[id$='-c-timestamp']\").innerText; }})()"
    )
}

/// The cell and the tooltip of the change on `day`.
async fn read_season(a: &Admin, day: &str, n: usize) -> Result<(String, String), String> {
    a.wait_until(&format!("the change of {day}"), &format!("{} !== ''", mark(day, n))).await?;
    let cell: String = a.eval(&mark(day, n)).await?;
    a.hover(&format!("[data-season='{n}'] [id$='-c-timestamp']")).await?;
    a.wait("[data-testid=tooltip]").await?;
    let tip: String = a.eval("document.querySelector('[data-testid=tooltip]')?.innerText ?? ''").await?;
    a.hover("h1").await?;
    a.wait_until("the tooltip to go", "!document.querySelector('[data-testid=tooltip]')").await?;
    Ok((cell, tip))
}

/// Today of a filter is today in the project's zone, not in the browser's (review 2 of issue #109): with Pacific/Kiritimati (UTC+14) as
/// the default and a browser in UTC, the quick range Today fills Kiritimati's day, the label names the zone, and the list, asked for that
/// day in that zone, still shows the entries made just now. The closest test, `date_range` in `presentation/inputs.rs`, presses Today
/// with no zone chosen; it has neither the API nor a project zone, so the zone's part is here, where both are set.
async fn today_in_zone(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let r = t.send(Some(token), "PATCH", "/settings", json!({"default_time_zone": "Pacific/Kiritimati"})).await;
    if r.status != 200 {
        return Err(format!("the project's zone was not saved: {} {}", r.status, r.text));
    }
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let want: String = a.eval("new Intl.DateTimeFormat('en-CA', { timeZone: 'Pacific/Kiritimati' }).format(new Date())").await?;
    a.wait_until("the label to name the zone", "document.querySelector('[data-testid=filter-when-label]')?.innerText === 'When (UTC+14:00)'").await?;
    a.click("[data-testid=filter-open]").await?;
    a.wait("[data-testid=filter-calendar]").await?;
    a.click("[data-testid=filter-quick-Today]").await?;
    let filled = format!("document.querySelector('[data-testid=filter-from]').dataset.value === {want:?}");
    a.wait_until(&format!("Today to be {want}, Kiritimati's day"), &filled).await?;
    a.wait("[data-testid=activity-row]").await?;
    Ok(format!("Today in Pacific/Kiritimati is {want}, and the list shows its entries"))
}

async fn run(a: &Admin, t: &Target, pool: &sqlx::PgPool, token: &str) -> Result<String, String> {
    let id = store(t, pool, token).await?;
    let r = t.send(Some(token), "PATCH", "/settings", json!({"default_time_zone": "America/New_York"})).await;
    if r.status != 200 {
        return Err(format!("the project's zone was not saved: {} {}", r.status, r.text));
    }
    a.goto(&format!("/admin/users/{id}")).await?;
    a.click("[data-testid=tab-activity]").await?;
    let mut seen = vec![];
    for (n, (_, day, want)) in SEASONS.iter().enumerate() {
        let (cell, tip) = read_season(a, day, n).await?;
        // The cell has the clock to the minute; the tooltip has it to the second with the offset of its own instant ("-05:00" in
        // winter, "-04:00" in summer; review of #109: a tooltip with no offset, or winter's offset in summer, fails here).
        let (minute, second, offset) = (&want[11..16], &want[11..19], &want[19..25]);
        if !tip.contains(second) || !tip.contains(offset) || !cell.contains(minute) {
            return Err(format!("the change of {day} should read {want}: the cell says {cell:?}, the tooltip {tip:?}"));
        }
        seen.push(Value::from(format!("{cell} / {tip}")));
    }
    let today = today_in_zone(a, t, token).await?;
    Ok(format!("one zone, two offsets: {}; {today}", Value::from(seen)))
}
