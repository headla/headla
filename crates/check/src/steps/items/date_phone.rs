//! Issue #250, the review faults at a phone width (390 px) of a date and time, a time and their picker: the Starts row lines up with
//! the rows above (its time box ends where Clear of the Day row ends), "at" stands between its boxes as on a wide window,
//! Now and Clear start at the left edge of the field (review of #431: never right-aligned on a row of their own), the note of the zone
//! sits under the boxes with the gap a hint has, Now is not in the row of the note, and the picker of a time starts at its box and
//! keeps its rows 44 px high. The closest step is `date_buttons` (the same collection); it is at 271 of its 300 lines and runs at 1440 px, so
//! the phone checks have a step of their own, and they make the collection through its helpers.

use super::date_collection::{make, COLLECTION, NEW};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

crate::steps::auto_step!("date-phone", 397, |c, r| {
    if let Some(admin) = c.admin {
        phone(admin, c.target, r).await;
    }
});

/// The rows of the form on a phone: what is off, by the numbers, or nothing.
const ROWS: &str = "(()=>{const R=e=>e.getBoundingClientRect(),off=[];\
    const f=n=>document.getElementById('field-'+n+'-label').closest('.field');\
    const st=f('starts').querySelectorAll('.field-box');\
    const sd=R(st[0]),stt=R(st[1]),now=R(document.querySelector('[data-testid=field-starts-now]'));\
    const zone=R(document.querySelector('[data-testid=field-starts-zone]')),hint=R(document.querySelector('[data-testid=field-shift-limits]'));\
    const shiftBox=R(f('shift').querySelector('.field-box'));\
    const dayClear=R(document.querySelector('[data-testid=field-day-clear]'));\
    const at=document.querySelector('[data-testid=field-starts] .datetime-at'),ar=at?R(at):null;\
    const chg=R(document.querySelector('[data-testid=field-starts-change-zone]'));\
    if(Math.abs(stt.right-dayClear.right)>1)off.push('the Starts time box ends at '+Math.round(stt.right)+', Clear of Day at '+Math.round(dayClear.right));\
    if(Math.abs(chg.top-now.top)>1||Math.abs(chg.height-now.height)>1)off.push('Change time zone is not a button of the row of Now');\
    if(!ar||ar.width<1||ar.left<sd.right||ar.right>stt.left||Math.abs((ar.top+ar.bottom)/2-(sd.top+sd.bottom)/2)>2)off.push('\"at\" does not stand between the Starts boxes');\
    if(Math.abs(now.left-sd.left)>1)off.push('Now starts '+Math.round(now.left-sd.left)+' px from the left edge of the Starts field');\
    if(Math.abs((zone.top-sd.bottom)-(hint.top-shiftBox.bottom))>2)off.push('the zone note is '+Math.round(zone.top-sd.bottom)+' px under the boxes, the hint '+Math.round(hint.top-shiftBox.bottom)+' px');\
    if(Math.abs(now.top-zone.top)<4)off.push('the zone note shares the row of Now');\
    if(now.height<44)off.push('Now is '+Math.round(now.height)+' px high');\
    return off.join('; ')})()";

/// The picker of the time at a phone width: it starts at its box and its rows are 44 px high.
const PICK: &str = "(()=>{const R=e=>e.getBoundingClientRect(),off=[];\
    const pop=R(document.querySelector('[data-testid=field-at-picker]')),box=R(document.querySelector('[data-testid=field-at]').closest('.field-box'));\
    const opt=R(document.querySelector('[data-testid=field-at-picker] [role=option]'));\
    if(Math.abs(pop.left-box.left)>1)off.push('the picker starts '+Math.round(pop.left-box.left)+' px from its box');\
    if(pop.right>innerWidth-16+1)off.push('the picker reaches past the page gutter');\
    if(opt.height<44)off.push('a row of the picker is '+Math.round(opt.height)+' px high');\
    return off.join('; ')})()";

/// Issue #1746, at every width: the clock button of a time box is inset from the border as the calendar button of its date box is (within
/// 1 px), and the zone tag, when the box shows one, keeps 6 px (0.375rem) to the button. The closest check is `ROWS` above (the same row).
const GAPS: &str = "(()=>{const R=e=>e.getBoundingClientRect(),off=[],strict=STRICT;let seen=0,tags=0;\
    for(const w of document.querySelectorAll('.datetime-input.with-zone')){const b=w.querySelectorAll('.field-box');if(b.length<2)continue;seen++;\
    const cal=b[0].querySelector('.field-btn'),clk=b[1].querySelector('.field-btn'),tag=b[1].querySelector('.field-unit');\
    if(!cal||!clk){off.push('a date or time box has no button');continue}\
    const g=(x,y)=>R(x).right-R(y).right;\
    if(Math.abs(g(b[0],cal)-g(b[1],clk))>1)off.push('the clock button is '+g(b[1],clk).toFixed(1)+' px from the border, the calendar button '+g(b[0],cal).toFixed(1));\
    if(tag&&getComputedStyle(tag).display!=='none'){tags++;if(R(clk).left-R(tag).right<6)off.push('the zone tag is '+(R(clk).left-R(tag).right).toFixed(1)+' px from the clock button')}}\
    if(strict&&!seen)off.push('no date and time input with a zone tag was found');\
    else if(strict&&!tags)off.push('the zone tag is missing or hidden, so its gap was not measured');\
    return off.join('; ')})()";

/// The `GAPS` script; `strict` makes a missing zone tag a fault (the tag is hidden at 390 px, so the wide run must measure it).
fn gaps(strict: bool) -> String {
    GAPS.replace("STRICT", if strict { "true" } else { "false" })
}

/// Run `check` in a 1440 x 900 window and put the earlier size back on every exit path.
async fn at_desktop<T>(a: &Admin, check: impl AsyncFnOnce() -> Result<T, String>) -> Result<T, String> {
    let was: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
    a.resize(1440, 900).await?;
    let seen = check().await;
    let back = a
        .resize(was.first().copied().unwrap_or(1280), was.get(1).copied().unwrap_or(800))
        .await;
    match (seen, back) {
        (Ok(v), Ok(())) => Ok(v),
        (Err(e), _) | (Ok(_), Err(e)) => Err(e),
    }
}

async fn phone(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("date-phone", true, d),
        Err(e) => r.record("date-phone", false, format!("{e} (at {})", a.path().await)),
    }
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_collection(COLLECTION, make, async |_| {
        let phone = a.at_phone(async || on_a_phone(a).await).await?;
        a.goto(NEW).await?;
        a.wait("[data-testid=field-starts-now]").await?;
        a.frames(4).await?;
        let wide = at_desktop(a, async || {
            a.goto(NEW).await?;
            a.wait("[data-testid=field-starts-now]").await?;
            a.frames(4).await?;
            a.eval::<String>(&gaps(true)).await
        })
        .await?;
        if wide.is_empty() {
            Ok(phone)
        } else {
            Err(format!("on a wide window {wide}"))
        }
    })
    .await
}

/// The new item at 390 px: the Starts row and the picker of a time.
async fn on_a_phone(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    a.wait("[data-testid=field-starts-now]").await?;
    a.frames(4).await?;
    let rows: String = a.eval(ROWS).await?;
    let gaps: String = a.eval(&gaps(false)).await?;
    if !rows.is_empty() || !gaps.is_empty() {
        return Err(format!("on a phone {rows} {gaps}"));
    }
    a.click("[data-testid=field-at-open]").await?;
    a.wait("[data-testid=field-at-picker] [role=option]").await?;
    a.frames(4).await?;
    let pick: String = a.eval(PICK).await?;
    a.press("Escape").await?;
    if !pick.is_empty() {
        return Err(format!("on a phone {pick}"));
    }
    Ok("on a phone the Starts row lines up with the rows above, \"at\" stands between its boxes, Now starts at the left edge, its zone note sits under its boxes, Now is 44 px high, and the picker starts at its box with 44 px rows".to_string())
}
