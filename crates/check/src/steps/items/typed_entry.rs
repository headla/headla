//! Typed entry of times, dates and colours in the admin (issue #254): retyping a time gives exactly the time typed (the old text is
//! selected on focus, not typed after), retyping a date likewise; `930` and `9pm` are read as times, a colour name as a colour;
//! text that is not a value stays in the box with `aria-invalid` and a message under it, and the form does not save it; picking
//! a day keeps the time that is there.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("typed-entry", 396)];

const COLLECTION: &str = "appointments";
const NEW: &str = "/admin/content/appointments/new";

/// The collection: a day, a time, a day and time, and a colour, each with the control of its kind.
async fn make(t: &Target, token: &str) -> Result<(), String> {
    let field = |name: &str, kind: &str, control: &str| json!({"field": name, "type": kind, "meta": {"control": control}});
    let body = json!({"collection": COLLECTION, "fields": [
        {"field": "name", "type": "string"},
        field("day", "dateTime", "date"), field("at", "dateTime", "time"),
        field("starts", "dateTime", "datetime"), field("tint", "string", "color")]});
    t.make_collection(token, body).await?;
    Ok(())
}

/// What the box holds.
async fn value(a: &Admin, testid: &str) -> Result<String, String> {
    a.eval(&format!(
        "document.querySelector('[data-testid={testid}]')?.value ?? 'no box'"
    ))
    .await
}

/// Is the box marked invalid, and what does the message under it say ("" when there is none)?
async fn said(a: &Admin, testid: &str) -> Result<(bool, String), String> {
    let wrong: bool = a
        .eval(&format!(
            "document.querySelector('[data-testid={testid}]')?.getAttribute('aria-invalid') === 'true'"
        ))
        .await?;
    let text: String = a
        .eval(&format!(
            "document.querySelector('[data-testid={testid}-error]')?.innerText ?? ''"
        ))
        .await?;
    Ok((wrong, text))
}

/// Type `text` over what the box holds (a click selects it), then leave the box.
async fn retype(a: &Admin, testid: &str, text: &str) -> Result<(), String> {
    a.type_into(&format!("[data-testid={testid}]"), text).await
}

/// Leave the box that has the keyboard (click the name field).
async fn leave(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=field-name]").await
}

/// Type `text` into a box and leave it: whether it is marked wrong, its message, and the text it holds.
async fn typed(a: &Admin, testid: &str, text: &str) -> Result<(bool, String, String), String> {
    retype(a, testid, text).await?;
    leave(a).await?;
    let (wrong, message) = said(a, testid).await?;
    Ok((wrong, message, value(a, testid).await?))
}

/// A box is wrong: marked, with a message that names the form, and its text is still what was typed.
async fn refuses(a: &Admin, testid: &str, text: &str, mentions: &str) -> Result<(), String> {
    let (wrong, message, held) = typed(a, testid, text).await?;
    if !wrong || !message.contains(mentions) || held != text {
        return Err(format!(
            "{text:?} in {testid}: invalid {wrong}, message {message:?}, the box holds {held:?}"
        ));
    }
    Ok(())
}

/// A box takes `text` and shows `want` after it is left, with no message.
async fn reads(a: &Admin, testid: &str, text: &str, want: &str) -> Result<(), String> {
    let (wrong, message, held) = typed(a, testid, text).await?;
    if wrong || !message.is_empty() || held != want {
        return Err(format!(
            "{text:?} in {testid} gives {held:?} (invalid {wrong}, message {message:?}), not {want:?}"
        ));
    }
    Ok(())
}

/// Retyping a time and a date gives exactly what was typed (and not the old text with the new after it).
async fn retyping(a: &Admin, style: &str) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait("[data-testid=field-at]").await?;
    retype(a, "field-at", "00:00").await?;
    leave(a).await?;
    retype(a, "field-at", "14:45").await?;
    let live = value(a, "field-at").await?;
    if live != "14:45" {
        return Err(format!(
            "00:00 retyped as 14:45 holds {live:?} while typing"
        ));
    }
    leave(a).await?;
    let held = value(a, "field-at").await?;
    if held != "14:45" {
        return Err(format!("00:00 retyped as 14:45 holds {held:?}"));
    }
    let (first, second) = if style == "mm/dd/yyyy" {
        ("11/28/2026", "12/01/2026")
    } else {
        ("2026-11-28", "2026-12-01")
    };
    retype(a, "field-day", first).await?;
    leave(a).await?;
    retype(a, "field-day", second).await?;
    let live = value(a, "field-day").await?;
    leave(a).await?;
    let held = value(a, "field-day").await?;
    if live != second || held != second {
        return Err(format!(
            "{first} retyped as {second} holds {live:?} and then {held:?}"
        ));
    }
    Ok(format!("00:00 retyped as 14:45 holds exactly 14:45, and {first} retyped as {second} holds exactly {second}"))
}

/// The forms that are read, and the text that is refused and kept as typed.
async fn forms(a: &Admin, style: &str) -> Result<String, String> {
    for (typed, want) in [
        ("930", "09:30"),
        ("0930", "09:30"),
        ("9", "09:00"),
        ("9pm", "21:00"),
        ("9:30 pm", "21:30"),
    ] {
        reads(a, "field-at", typed, want).await?;
    }
    // Only the characters of a time get into the box (issue #278): "abc" is not typed, so the refused texts are made of the right ones.
    for bad in ["25:00", "9:60", "ampm"] {
        refuses(a, "field-at", bad, "14:45").await?;
    }
    reads(a, "field-tint-text", "tomato", "#ff6347").await?;
    reads(a, "field-tint-text", "#0fa", "#00ffaa").await?;
    for bad in ["#12", "tomatoo"] {
        refuses(a, "field-tint-text", bad, "tomato").await?;
    }
    let other = if style == "mm/dd/yyyy" {
        "28/11/2026"
    } else {
        "11/28/2026"
    };
    for bad in [other, "2026-13-45", "99.99.2026"] {
        refuses(a, "field-day", bad, "for example").await?;
    }
    reads(
        a,
        "field-day",
        "2026-11-28",
        if style == "mm/dd/yyyy" {
            "11/28/2026"
        } else {
            "2026-11-28"
        },
    )
    .await?;
    Ok("930, 0930, 9, 9pm and 9:30 pm are read as times and tomato and #0fa as colours; 25:00, 9:60, ampm, #12, tomatoo, a date in the other order, 2026-13-45 and 99.99.2026 stay as typed, marked invalid, with a message".into())
}

/// A form with wrong text is not saved; with the text put right it is, and the API holds the values typed.
async fn saving(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    retype(a, "field-name", "check").await?;
    refuses(a, "field-at", "25:00", "14:45").await?;
    a.click("[data-testid=save]").await?;
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    let path = a.path().await;
    let rows = t
        .call(Request::new("GET", &format!("/items/{COLLECTION}")).token(Some(token)))
        .await;
    if !path.ends_with("/new") || !rows.data().as_array().is_none_or(Vec::is_empty) {
        return Err(format!(
            "the form with 25:00 was saved (at {path}): {}",
            rows.text
        ));
    }
    reads(a, "field-at", "930", "09:30").await?;
    reads(a, "field-tint-text", "tomato", "#ff6347").await?;
    crate::steps::presentation::formats::round_swatch(a).await?;
    a.click("[data-testid=save]").await?;
    a.wait_until(
        "the table",
        &format!("location.pathname === '/admin/content/{COLLECTION}'"),
    )
    .await?;
    let rows = t
        .call(Request::new("GET", &format!("/items/{COLLECTION}")).token(Some(token)))
        .await;
    let item: &Value = &rows.data()[0];
    let (at, tint, day) = (
        item["at"].as_str().unwrap_or(""),
        item["tint"].as_str().unwrap_or(""),
        item["day"].as_str().unwrap_or(""),
    );
    if !at.contains("09:30") || tint != "#ff6347" || !day.starts_with("2026-11-28") {
        return Err(format!(
            "the API holds at {at:?}, tint {tint:?}, day {day:?}"
        ));
    }
    swatch_in_table(a).await?;
    Ok("25:00 is not saved (the form stays, nothing in the API); 930 and tomato are saved as 09:30 and #ff6347, which the table shows as a swatch of that colour".into())
}

/// The table shows the colour as a swatch of it, the code only as the tooltip and for a screen reader, never as words (issue #249).
async fn swatch_in_table(a: &Admin) -> Result<(), String> {
    a.wait("[data-testid=item-row] .color-chip").await?;
    let seen: Vec<String> = a
        .eval("(()=>{const c=document.querySelector('[data-testid=item-row] .color-chip-cell'),s=c.querySelector('.color-chip'),r=s.getBoundingClientRect();return [c.title,getComputedStyle(s).backgroundColor,String(r.width>=16&&r.height>=16),c.querySelector('.sr-only')?.textContent??'']})()")
        .await?;
    if seen != ["#ff6347", "rgb(255, 99, 71)", "true", "#ff6347"] {
        return Err(format!("the tint cell shows {seen:?}, not a swatch of #ff6347"));
    }
    Ok(())
}

/// Picking a day keeps the time that is there; a new date and time starts at a time (the time now), not at midnight.
async fn keeping_the_time(a: &Admin, style: &str) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait("[data-testid=field-starts-date]").await?;
    let day = |n: u32| {
        if style == "mm/dd/yyyy" {
            format!("12/{n:02}/2026")
        } else {
            format!("2026-12-{n:02}")
        }
    };
    retype(a, "field-starts-date", &day(2)).await?;
    leave(a).await?;
    let first = value(a, "field-starts-time").await?;
    if first.is_empty() {
        return Err("a new date and time got no time".into());
    }
    reads(a, "field-starts-time", "8:15", "08:15").await?;
    retype(a, "field-starts-date", &day(3)).await?;
    leave(a).await?;
    let kept = value(a, "field-starts-time").await?;
    if kept != "08:15" {
        return Err(format!("picking another day changed the time to {kept:?}"));
    }
    Ok(format!(
        "a new date and time starts at {first}; with 08:15 typed, another day keeps 08:15"
    ))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_collection(COLLECTION, make, async |token| {
        a.goto(NEW).await?;
        a.wait("[data-testid=field-day]").await?;
        let style: String = a
            .eval("(() => { const d = new Date(2026, 10, 29).toLocaleDateString(navigator.language); return d.startsWith('11') ? 'mm/dd/yyyy' : 'dd/mm/yyyy'; })()")
            .await?;
        let one = retyping(a, &style).await?;
        let two = forms(a, &style).await?;
        let three = saving(a, t, token).await?;
        let four = keeping_the_time(a, &style).await?;
        Ok(format!("{one}; {two}; {three}; {four}"))
    })
    .await
}

pub(crate) async fn typed_entry(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("typed-entry", true, d),
        Err(e) => r.record("typed-entry", false, format!("{e} (at {})", a.path().await)),
    }
}
