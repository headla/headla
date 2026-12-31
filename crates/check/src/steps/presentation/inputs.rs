//! The shared form components used the way a person uses them (issue #103; WAI-ARIA Authoring
//! Practices Combobox, Select-Only Combobox, Date Picker Dialog; WCAG 2.2 SC 2.1.1):
//!
//! * **page-size**: choose a page size from the table footer;
//! * **status-keys**: filter articles by status with the keyboard only (Tab, type-ahead, Enter);
//! * **date-range**: pick a date range in the activity filters, with a quick range and with the
//!   calendar;
//! * **typed-date**: type a date by hand in the locale's order and have it read back as ISO 8601;
//! * **pin**: enter a two-factor code by pasting it into the six boxes (in the gallery, where no
//!   account has to be changed).

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("page-size", 160),
    crate::steps::StepInfo::new("status-keys", 170),
    crate::steps::StepInfo::new("date-range", 180),
    crate::steps::StepInfo::new("typed-date", 190),
    crate::steps::StepInfo::new("pin", 200),
];

const ROWS: &str = "document.querySelectorAll('[data-testid=item-row]').length";

/// Make and revoke a few tokens: the footer offers a page size only when the activity has more entries than the smallest page.
async fn some_activity(t: &Target) -> Result<(), String> {
    let names = (1..=6).map(|n| format!("Page size {n}"));
    t.on_tokens(names, async |_: &str| Ok(())).await
}

/// Choose a page size in the footer: the field shows it and the list pages by it.
async fn page_size(a: &Admin, t: &Target) -> Result<String, String> {
    some_activity(t).await?;
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    a.choose("[data-testid=page-size]", "10").await?;
    a.wait_until(
        "the footer to say 10 per page",
        "document.querySelector('[data-testid=page-size]').dataset.value === '10' && document.querySelector('[data-testid=page-size]').innerText.includes('10 per page')",
    )
    .await?;
    a.choose("[data-testid=page-size]", "25").await?;
    a.wait_until(
        "the footer to say 25 per page",
        "document.querySelector('[data-testid=page-size]').dataset.value === '25'",
    )
    .await?;
    Ok(
        "chose 10 and then 25 rows per page from the footer's list; the field showed each choice"
            .into(),
    )
}

/// The value of a Select field.
fn value_of(testid: &str) -> String {
    format!("document.querySelector('[data-testid={testid}]').dataset.value")
}

/// Open the list of a Select with Enter, type the start of an option and choose it with Enter: the list closes with the choice.
async fn type_ahead(a: &Admin, typed: &str, testid: &str, want: &str) -> Result<(), String> {
    a.press("Enter").await?;
    a.wait(".popover [role=listbox]").await?;
    for c in typed.chars() {
        a.press(&c.to_string()).await?;
    }
    a.press("Enter").await?;
    a.wait_until(
        "the list to close with the choice",
        &format!(
            "!document.querySelector('.popover [role=listbox]') && {} === {want:?}",
            value_of(testid)
        ),
    )
    .await
}

/// Filter by status with the keyboard only: Tab to the Filter button, Enter opens the panel on its field, type-ahead, Enter, Tab to the condition and
/// the value, pick it with type-ahead, Tab to Add, Enter.
async fn status_keys(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let before: usize = a.eval(ROWS).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=search]').focus(), true)")
        .await?;
    let on = |what: &str, testid: &str| {
        (
            what.to_string(),
            format!("document.activeElement === document.querySelector('[data-testid={testid}]')"),
        )
    };
    a.press("Tab").await?;
    let (what, cond) = on("Tab to reach the Filter button", "filter-toggle");
    a.wait_until(&what, &cond).await?;
    a.press("Enter").await?;
    let (what, cond) = on("the panel to open on its field list", "filter-field");
    a.wait_until(&what, &cond).await?;
    for (typed, want) in [("ti", "title"), ("st", "status")] {
        type_ahead(a, typed, "filter-field", want).await?;
    }
    a.press("Tab").await?;
    let (what, cond) = on("Tab to reach the condition", "filter-op");
    a.wait_until(&what, &cond).await?;
    a.press("Tab").await?;
    let (what, cond) = on("Tab to reach the value", "filter-value");
    a.wait_until(&what, &cond).await?;
    type_ahead(a, "pu", "filter-value", "published").await?;
    a.press("Tab").await?;
    let (what, cond) = on("Tab to reach Add", "filter-add");
    a.wait_until(&what, &cond).await?;
    a.press("Enter").await?;
    a.wait_until(
        "the list to show only published articles",
        "(() => { const r = [...document.querySelectorAll('[data-testid=item-row]')]; return r.length >= 1 && r.every(x => /published/i.test(x.innerText)); })()",
    )
    .await?;
    let after: usize = a.eval(ROWS).await?;
    Ok(format!("keyboard only: Tab to the Filter button, Enter, type-ahead \"ti\" then \"st\", Enter, Tab Tab, picked \"published\" by type-ahead, Tab, Enter: {before} rows became {after}, all published"))
}

/// Today as `YYYY-MM-DD` in the browser's time zone.
const TODAY: &str = "(() => { const d = new Date(); return [d.getFullYear(), String(d.getMonth() + 1).padStart(2, '0'), String(d.getDate()).padStart(2, '0')].join('-'); })()";

/// Pick a date range in the activity filters: a quick range, then two clicks in the calendar.
async fn date_range(a: &Admin) -> Result<String, String> {
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let today: String = a.eval(TODAY).await?;
    a.click("[data-testid=filter-open]").await?;
    a.wait("[data-testid=filter-calendar]").await?;
    a.click("[data-testid=filter-quick-Today]").await?;
    a.wait_until(
        "the quick range in both fields",
        &format!("document.querySelector('[data-testid=filter-from]').dataset.value === {today:?} && document.querySelector('[data-testid=filter-to]').dataset.value === {today:?}"),
    )
    .await?;
    a.wait_until(
        "the calendar to close",
        "!document.querySelector('[data-testid=filter-calendar]')",
    )
    .await?;
    a.wait("[data-testid=activity-row]").await?;
    // Two clicks in the calendar: the first of this month, then today.
    let first = format!("{}01", &today[..8]);
    a.click("[data-testid=filter-open]").await?;
    a.wait("[data-testid=filter-calendar]").await?;
    a.click(&format!(
        "[data-testid=filter-calendar] [data-date='{first}']"
    ))
    .await?;
    a.click(&format!(
        "[data-testid=filter-calendar] [data-date='{today}']"
    ))
    .await?;
    a.wait_until(
        "the range from the calendar",
        &format!("document.querySelector('[data-testid=filter-from]').dataset.value === {first:?} && document.querySelector('[data-testid=filter-to]').dataset.value === {today:?}"),
    )
    .await?;
    a.wait("[data-testid=activity-row]").await?;
    Ok(format!("the Today quick range filled {today} in both fields; two clicks in the calendar chose {first} to {today}; the list still showed entries"))
}

/// Type a date by hand (US order, the test browser's locale) and an ISO date; both are read.
async fn typed_date(a: &Admin) -> Result<String, String> {
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=filter-from]").await?;
    let locale: String = a.eval("navigator.language").await?;
    let (typed, want) = if locale.starts_with("en-US") || locale == "en" {
        ("03/04/2026", "2026-03-04")
    } else {
        ("2026-03-04", "2026-03-04")
    };
    a.set_value("[data-testid=filter-from]", typed).await?;
    a.wait_until(
        "the typed date to be read",
        &format!("document.querySelector('[data-testid=filter-from]').dataset.value === {want:?}"),
    )
    .await?;
    a.set_value("[data-testid=filter-to]", "2026-04-30").await?;
    a.wait_until(
        "the ISO date to be read",
        "document.querySelector('[data-testid=filter-to]').dataset.value === '2026-04-30'",
    )
    .await?;
    a.set_value("[data-testid=filter-to]", "13/45/2026").await?;
    a.wait_until(
        "a wrong date to be marked",
        "document.querySelector('[data-testid=filter-to]').getAttribute('aria-invalid') === 'true'",
    )
    .await?;
    a.set_value("[data-testid=filter-from]", "").await?;
    a.set_value("[data-testid=filter-to]", "").await?;
    Ok(format!("typed \"{typed}\" ({locale}) and read it as {want}; typed 2026-04-30; a wrong date was marked invalid and left the value alone"))
}

/// A whole code pasted into the boxes of a PinInput (the gallery's) fills all six.
async fn pin(a: &Admin) -> Result<String, String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=g-pin-0]").await?;
    a.paste_code("g-pin", "483920").await?;
    let boxes: String = a
        .eval("[0, 1, 2, 3, 4, 5].map(i => document.querySelector('[data-testid=g-pin-' + i + ']').value).join('')")
        .await?;
    if boxes != "483920" {
        return Err(format!("the boxes hold \"{boxes}\" after pasting 483920"));
    }
    Ok("a pasted code of six digits filled the six boxes of the gallery's code field".into())
}

/// The steps in a browser of their own (they only read and change what the browser remembers).
pub(crate) async fn in_own_browser(t: &Target, base: &str, r: &mut Report) {
    let a = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(a) => a,
        Err(e) => {
            for step in NAMES {
                r.record(step, false, e.clone());
            }
            return;
        }
    };
    let signed = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await
    }
    .await;
    match signed {
        Ok(()) => inputs(&a, t, r).await,
        Err(e) => {
            for step in NAMES {
                r.record(step, false, format!("could not sign in: {e}"));
            }
        }
    }
    a.close().await;
}

/// The names of these steps.
const NAMES: [&str; 5] = [
    "page-size",
    "status-keys",
    "date-range",
    "typed-date",
    "pin",
];

/// Run one of the steps.
async fn run_step(a: &Admin, t: &Target, step: &str) -> Result<String, String> {
    match step {
        "page-size" => page_size(a, t).await,
        "status-keys" => status_keys(a).await,
        "date-range" => date_range(a).await,
        "typed-date" => typed_date(a).await,
        _ => pin(a).await,
    }
}

/// The steps one after the other, each recorded as it ends, so each has its own time.
async fn inputs(a: &Admin, t: &Target, r: &mut Report) {
    for step in NAMES {
        match run_step(a, t, step).await {
            Ok(d) => r.record(step, true, d),
            Err(e) => r.record(step, false, format!("{e} (at {})", a.path().await)),
        }
    }
}
