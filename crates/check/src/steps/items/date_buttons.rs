//! Issue #250: the Now, Today and Clear buttons of the date controls and the time picker. Now gives the current time within a
//! minute, pressed with the pointer and with the keyboard (Tab to it, Enter); Today gives today; Clear empties the field; the
//! picker of a time is opened, moved and closed with the keyboard and offers the minutes in the field's steps; the note of a date
//! and time names its zone and the moment in words ("Dec 20, 2026 at 09:00 UTC, your browser's time zone", issue #109) under the boxes; the buttons are as high as the boxes beside them and on their line.
//! Review of issue #250: every row fills its column and ends with its two buttons, Today and Now are as wide as each other, two
//! fields side by side start their boxes on one line, a time with limits says them under its box and in its picker (which offers
//! only the hours allowed, under the headings Hour and Minute, opening below the box), and the rows of the two lists line up.
//!
//! The closest step is `typed_entry` (the same kind of collection, a day, a time and a date and time): it is at 296 of its 300
//! lines, so these checks cannot be added to it and have a file of their own with a collection of their own.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

crate::steps::auto_step!("date-buttons", 396, |c, r| {
    if let Some(admin) = c.admin {
        date_buttons(admin, c.target, r).await;
    }
});

use super::date_collection::{make, make_in_rail, COLLECTION, NEW};

/// Note the moment before a button is pressed, so the value can be held between that minute and the moment after.
async fn mark(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(window.__before = Date.now(), true)").await.map(|_| ())
}

/// Is the date and time `js` (an expression giving `YYYY-MM-DDTHH:MM`, in UTC when `utc`) the time now: on or after the minute of
/// the mark and not after this moment? Gives the value when it is not.
async fn is_now(a: &Admin, js: &str, utc: bool) -> Result<(), String> {
    let zone = if utc { "Z" } else { "" };
    let check = format!(
        "(()=>{{const v={js};const t=Date.parse(v+':00{zone}');const from=Math.floor(window.__before/60000)*60000;\
         return (t>=from&&t<=Date.now())?'':(v||'empty')+' at '+new Date().toISOString()}})()"
    );
    match a.eval::<String>(&check).await?.as_str() {
        "" => Ok(()),
        seen => Err(format!("Now gave {seen}, not the time now")),
    }
}

/// The browser's day, `YYYY-MM-DD`.
const TODAY: &str = "(()=>{const d=new Date();return d.getFullYear()+'-'+String(d.getMonth()+1).padStart(2,'0')+'-'+String(d.getDate()).padStart(2,'0')})()";

const STARTS: &str = "document.querySelector('[data-testid=field-starts]').dataset.value";

/// Now and Clear of a date and time, with the pointer and with the keyboard.
async fn now_of_date_and_time(a: &Admin) -> Result<String, String> {
    mark(a).await?;
    a.click("[data-testid=field-starts-now]").await?;
    a.frames(2).await?;
    is_now(a, STARTS, true).await?;
    a.click("[data-testid=field-starts-clear]").await?;
    a.wait_until("the date and time to be empty", &format!("{STARTS} === ''")).await?;
    // The keyboard: from the time box, Tab passes the picker's button and reaches Now; Enter presses it.
    a.click("[data-testid=field-starts-time]").await?;
    for _ in 0..2 {
        a.press("Tab").await?;
    }
    let on: String = a.eval("document.activeElement?.dataset.testid ?? ''").await?;
    if on != "field-starts-now" {
        return Err(format!("two Tabs from the time box reach {on:?}, not the Now button"));
    }
    mark(a).await?;
    a.press("Enter").await?;
    a.frames(2).await?;
    is_now(a, STARTS, true).await?;
    // The note names the zone the boxes are typed in and where the person's comes from, with the moment in words (issue #109).
    let note = a.text("[data-testid=field-starts-zone]").await?.split_whitespace().collect::<Vec<_>>().join(" ");
    if !note.starts_with("Times are in UTC (from your browser). This is ") || !note.contains(" at ") {
        return Err(format!("the note of the zone says {note:?}"));
    }
    Ok(format!("Now puts the time now in a date and time, clicked and by Tab and Enter; Clear empties it; the note says {note:?}"))
}

/// The value of the time field `name`, as minutes of the day (-1 when empty).
fn minutes_of(name: &str) -> String {
    format!("(()=>{{const v=document.querySelector('[data-testid=field-{name}]').value;return v?(+v.slice(0,2))*60+(+v.slice(3,5)):-1}})()")
}

/// Now and Today of a time and a day: the time and the day of the browser. A time with a step of 15 minutes gets the nearest
/// quarter hour; one between 08:00 and 18:00 gets a quarter hour inside them, so its Now can always be pressed (second review).
async fn now_of_time_and_today(a: &Admin) -> Result<(), String> {
    mark(a).await?;
    a.click("[data-testid=field-clock-now]").await?;
    a.frames(2).await?;
    // The time box holds the browser's clock time: read it on the browser's day.
    is_now(a, &format!("{TODAY}+'T'+document.querySelector('[data-testid=field-clock]').value"), false).await?;
    for f in ["at", "shift"] {
        a.click(&format!("[data-testid=field-{f}-now]")).await?;
    }
    a.frames(2).await?;
    let now: i64 = a.eval("(()=>{const d=new Date();return d.getHours()*60+d.getMinutes()})()").await?;
    let (at, shift): (i64, i64) = (a.eval(&minutes_of("at")).await?, a.eval(&minutes_of("shift")).await?);
    let near = (at - now).abs().min(1440 - (at - now).abs()) <= 8 || at == 1425;
    if at % 15 != 0 || !near || shift % 15 != 0 || !(480..=1080).contains(&shift) {
        return Err(format!("Now gave minute {at} of the day in a time of quarter hours and {shift} in one of 08:00 to 18:00, at {now}"));
    }
    a.click("[data-testid=field-day-now]").await?;
    a.frames(2).await?;
    let (got, want): (String, String) = (
        a.eval("document.querySelector('[data-testid=field-day]').dataset.value").await?,
        a.eval(TODAY).await?,
    );
    if got != want {
        return Err(format!("Today gave {got:?}, not {want:?}"));
    }
    Ok(())
}

/// The picker of the time, by keyboard: it opens on the hours, Arrow Down chooses the next, Tab goes to the minutes (quarter
/// hours), Arrow Down and Enter choose 01:15 and close it.
async fn picker(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=field-at-clear]").await?;
    a.wait_until("the time to be empty", "document.querySelector('[data-testid=field-at]').value === ''").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=field-at-open]').focus(), true)").await?;
    a.press("Enter").await?;
    a.wait_until("the hours to have the keyboard", "document.activeElement?.closest('[role=listbox]')?.id.endsWith('-hours')").await?;
    let quarters = a.count("[data-testid=field-at-picker] [id$=-minutes] [role=option]").await;
    a.press("ArrowDown").await?;
    a.frames(2).await?;
    a.press("Tab").await?;
    a.press("ArrowDown").await?;
    a.frames(2).await?;
    a.press("Enter").await?;
    a.frames(2).await?;
    let (value, back): (String, String) = (
        a.eval("document.querySelector('[data-testid=field-at]').value").await?,
        a.eval("document.activeElement?.dataset.testid ?? ''").await?,
    );
    if quarters != 4 || value != "01:15" || back != "field-at-open" {
        return Err(format!("the picker offers {quarters} minutes, gives {value:?} and leaves the keyboard on {back:?}"));
    }
    Ok(())
}

/// A JavaScript expression that gives the box of the element `sel` (a CSS selector) on the page.
fn rect(sel: &str) -> String {
    format!("document.querySelector('{sel}').getBoundingClientRect()")
}

/// One layout for the three rows: Today and Now are as wide as each other (the rows have no longer one right edge: the item form puts the
/// buttons of a date and time under its boxes, issue #495), and the boxes of two fields side by side start on one line (1 px allowed).
async fn one_layout(a: &Admin) -> Result<(), String> {
    let js = format!(
        "(()=>{{try{{const f=n=>document.getElementById('field-'+n+'-label').closest('.field');\
         const off=[];\
         for(const n of ['day','at','starts','shift','clock']){{if(!document.querySelector('[data-testid=field-'+n+'-clear]'))continue;const c={clear},e=f(n).getBoundingClientRect();\
         const g=document.querySelector('[data-testid=field-'+n+'-clear]').closest('.date-quick')?.getBoundingClientRect()??c;\
         const inside=c.left>=e.left-1&&c.right<=e.right+1,edge=Math.abs(g.left-e.left)<=1||Math.abs(c.right-e.right)<=1;\
         if(!inside||!edge)off.push(n+' has its buttons '+Math.round(g.left-e.left)+'px from the left edge and its Clear '+Math.round(e.right-c.right)+'px from the right edge of its field')}}\
         const w=n=>document.querySelector('[data-testid=field-'+n+'-now]').getBoundingClientRect().width;\
         if(Math.abs(w('day')-w('starts'))>1)off.push('Today is '+w('day')+'px wide, Now '+w('starts'));\
         const la={at_label},ls={starts_label},ba={at_box},bs={starts_box};\
         if(Math.abs(la.top-ls.top)<1&&Math.abs(ba.top-bs.top)>1)off.push('the boxes of At and Starts are '+Math.round(ba.top-bs.top)+'px apart');\
         return off.join('; ')}}catch(e){{return 'script error: '+e.message}}}})()",
        clear = "document.querySelector('[data-testid=field-'+n+'-clear]').getBoundingClientRect()",
        at_label = "f('at').querySelector('.label').getBoundingClientRect()",
        starts_label = "f('starts').querySelector('.label').getBoundingClientRect()",
        at_box = rect("[data-testid=field-at]').closest('.field-box"),
        starts_box = rect("[data-testid=field-starts-date]').closest('.field-box"),
    );
    match a.eval::<String>(&js).await?.as_str() {
        "" => Ok(()),
        off => Err(format!("the date rows differ: {off}")),
    }
}

/// A time with limits says them and its step under its box and in its picker; the picker opens below the box, offers only the hours
/// allowed (none struck out), has the headings Hour and Minute, shows whole rows with the colon in the middle, and its two lists keep
/// their rows on the same lines.
async fn limits(a: &Admin) -> Result<(), String> {
    let under = a.text("[data-testid=field-shift-limits]").await?;
    let pick = "[data-testid=field-shift-picker]";
    // A time is chosen first (09:30), so both lists show a chosen option: pick hour 9, then minute 30 (which closes the picker).
    // The field is brought to the top of the window, so the picker has the room to open below its box (the details are a long column now).
    a.eval::<bool>("(document.querySelector('[data-testid=field-shift-open]').scrollIntoView({ block: 'start' }), true)").await?;
    a.click("[data-testid=field-shift-open]").await?;
    a.wait(&format!("{pick} [role=option]")).await?;
    a.click(&format!("{pick} [id$=-hours-9]")).await?;
    a.click(&format!("{pick} [id$=-minutes-30]")).await?;
    a.frames(2).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=field-shift-open]').scrollIntoView({ block: 'start' }), true)").await?;
    a.click("[data-testid=field-shift-open]").await?;
    a.wait(&format!("{pick} [role=option]")).await?;
    a.frames(4).await?;
    let js = format!(
        "(()=>{{const p=document.querySelector('{pick}'),o=[...p.querySelectorAll('[id$=-hours] [role=option]')].map(e=>e.textContent);\
         const struck=[...p.querySelectorAll('[role=option]')].some(e=>getComputedStyle(e).textDecorationLine.includes('line-through'));\
         const heads=[...p.querySelectorAll('.time-head')].map(e=>e.textContent).join('/');\
         const at=s=>p.querySelector(s).getBoundingClientRect(),hr=at('[id$=-hours] .chosen'),mr=at('[id$=-minutes] .chosen'),c=at('.time-colon');\
         const same=Math.abs(hr.top-mr.top)<=1,level=Math.abs((c.top+c.bottom)/2-(hr.top+hr.bottom)/2)<=1;\
         const below={box}.bottom<=p.getBoundingClientRect().top,col=at('[id$=-hours]');\
         const peek=[...p.querySelectorAll('[id$=-hours] [role=option]')].some(e=>{{const r=e.getBoundingClientRect();return r.top<col.bottom-1&&r.bottom>col.bottom+1}});\
         const hl=p.querySelector('[id$=-hours]');\
         const scrolls=hl.scrollHeight>hl.clientHeight&&getComputedStyle(hl).overflowY==='auto';\
         const unfaded=getComputedStyle(hl).maskImage==='none'&&[...p.querySelectorAll('[role=option]')].every(e=>getComputedStyle(e).opacity==='1');\
         return [o[0]+'-'+o[o.length-1]+' '+o.length,struck,heads,same,level,peek,scrolls,unfaded,below,p.querySelector('.time-limits')?.textContent].join('|')}})()",
        box = rect("[data-testid=field-shift]').closest('.field-box"),
    );
    let seen: String = a.eval(&js).await?;
    a.press("Escape").await?;
    // The chosen hour and minute share a row, the colon is level with it, the hours scroll, a half row past the edge says more follow, and no option is faded.
    let want = "08-18 11|false|Hour/Minute|true|true|true|true|true|true|Between 08:00 and 18:00, in 15-minute steps";
    if under != "Between 08:00 and 18:00, in 15-minute steps" || seen != want {
        return Err(format!("the time with limits says {under:?} under its box; its picker gives {seen:?}, not {want:?}"));
    }
    Ok(())
}

/// Review of #400: Enter on a minute that cannot be chosen (18:45 in a time until 18:00, focused as a click focuses it) does nothing.
async fn disabled_minute(a: &Admin) -> Result<(), String> {
    let pick = "[data-testid=field-shift-picker]";
    a.click("[data-testid=field-shift-open]").await?;
    a.wait(&format!("{pick} [role=option]")).await?;
    a.click(&format!("{pick} [id$=-hours-18]")).await?;
    a.frames(2).await?;
    a.eval::<bool>(&format!("(document.querySelector('{pick} [id$=-minutes-45]').focus(), true)")).await?;
    a.press("Enter").await?;
    a.frames(2).await?;
    let value: String = a.eval("document.querySelector('[data-testid=field-shift]').value").await?;
    let open = a.count(&format!("{pick} [role=option]")).await > 0;
    a.press("Escape").await?;
    if value != "18:00" || !open {
        return Err(format!("Enter on the disabled minute 45 of hour 18 gives {value:?} and leaves the picker open: {open}"));
    }
    Ok(())
}

/// The buttons are as high as the boxes (the common button height in the item form too, issue #1040). In the item form a date, its zone note and its buttons are in rows, as on a phone (a half column and
/// the details rail are narrower than the 460 px one line needs, issue #495), so the buttons are under the boxes and start at the left edge of
/// the field; where they share the row of the boxes they are also centred on it (1 px allowed).
async fn in_line(a: &Admin) -> Result<(), String> {
    let gap: f64 = a
        .eval("(()=>{const b=document.querySelector('[data-testid=field-starts-date]').closest('.field-box').getBoundingClientRect(),\
               e=document.querySelector('[data-testid=field-starts-now]'),n=e.getBoundingClientRect();\
               const inline=n.top<b.bottom,want=b.height;\
               return Math.max(Math.abs(want-n.height),inline?Math.abs((b.top+b.bottom)/2-(n.top+n.bottom)/2):0)})()")
        .await?;
    if gap > 1.0 {
        return Err(format!("the Now button is {gap:.0}px off the date box in height or line"));
    }
    Ok(())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let said = t
        .on_collection(COLLECTION, make, async |_| {
        a.goto(NEW).await?;
        a.wait("[data-testid=field-starts-now]").await?;
        in_line(a).await?;
        one_layout(a).await?;
        limits(a).await?;
        disabled_minute(a).await?;
        let said = now_of_date_and_time(a).await?;
        now_of_time_and_today(a).await?;
        picker(a).await?;
        Ok(said)
    })
    .await?;
    // The same dates where they stand by default, in the details rail: the layout of their rows and buttons is checked there too.
    t.on_collection(COLLECTION, make_in_rail, async |_| {
        a.goto(NEW).await?;
        a.wait("[data-testid=field-starts-now]").await?;
        in_line(a).await?;
        one_layout(a).await?;
        now_of_date_and_time(a).await?;
        Ok(())
    })
    .await?;
    Ok(format!("{said}; in the writing column and in the details rail every Clear is at an edge of its field, Today and Now as wide, boxes side by side on one line; a time between 08:00 and 18:00 says so under its box and in its picker below the box (hours 08 to 18 only, Hour and Minute, rows in line) and Enter on a minute past 18:00 does nothing; Now in a time and Today in a day give the browser's time and day, a quarter hour inside the limits in a time that has them; the picker of a time opens on the hours, offers quarter hours and gives 01:15 by keyboard"))
}

pub async fn date_buttons(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("date-buttons", true, d),
        Err(e) => r.record("date-buttons", false, format!("{e} (at {})", a.path().await)),
    }
}
