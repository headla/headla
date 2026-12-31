//! Issue #977: a link to a collection of text keys works in the admin. A booking links to a hall whose key is the text `acme`; the
//! booking is made in the item form with the hall chosen in its list, and saved with that link (the API gives `"hall": "acme"`).
//! The filter builder then filters the bookings by the hall: Hall is Acme hall finds the new booking and not the other one. Pictures
//! of the saved booking and of the filtered list at 1440 and 390 px go to `shots/review-977/`. An address that filters by a key of
//! another kind (`3`) is refused, and the list says so in plain words (issue #1028). The chip of a hall that the value list of the link
//! does not offer still names the hall, and a hall that cannot be read keeps its key in the chip and in the value box (issue #1121).
//!
//! The closest step is `text-keys` (`model/text_keys.rs`), which makes a collection of text keys: it is at 276 of its 300 lines and
//! never links to one, so this is a file of its own.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

// The step this file defines: it runs in the browser after the text keys step.
crate::steps::auto_step!("text-key-links", 393, |c, r| {
    let Some(a) = c.admin else {
        return r.record("text-key-links", false, "needs the browser");
    };
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("text-key-links", true, d),
        Err(e) => r.record("text-key-links", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The collection of text keys (halls) and the collection that links to it (bookings).
const HALLS: &str = "halls_977";
const BOOKINGS: &str = "bookings_977";

/// Where the pictures go.
const SHOTS: &str = "shots/review-977";
const SHOTS_1121: &str = "shots/review-1121";

/// The titles of the rows of the list, in order.
const TITLES: &str = "[...document.querySelectorAll('[data-testid=item-row]')].map(r => r.getAttribute('aria-label'))";

/// Send `body` to `path` as `token`, or say what the API answered.
async fn post(t: &Target, token: &str, path: &str, body: Value) -> Result<(), String> {
    let made = t.send(Some(token), "POST", path, body).await;
    if made.status >= 300 {
        return Err(format!("POST {path} answered {}: {}", made.status, made.text));
    }
    Ok(())
}

/// The halls `acme` and `zenith`, the bookings with a link to a hall, and one booking of Zenith hall.
async fn build(t: &Target, token: &str) -> Result<(), String> {
    let halls = json!({"collection": HALLS, "meta": {"id_type": "text"}, "fields": [{"field": "name", "type": "string"}]});
    t.make_collection(token, halls).await?;
    for (id, name) in [("acme", "Acme hall"), ("zenith", "Zenith hall")] {
        post(t, token, &format!("/items/{HALLS}"), json!({"id": id, "name": name})).await?;
    }
    let bookings = json!({"collection": BOOKINGS, "meta": {"id_type": "number"}, "fields": [{"field": "title", "type": "string"}]});
    t.make_collection(token, bookings).await?;
    let link = json!({"kind": "m2o", "collection": BOOKINGS, "related": HALLS, "field": "hall"});
    post(t, token, "/relations", link).await?;
    post(t, token, &format!("/items/{BOOKINGS}"), json!({"title": "Zenith booking", "hall": "zenith"})).await
}

fn shot(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{SHOTS}/{name}"))
}

/// Make a booking in the item form with Acme hall chosen; the API then holds the text key of the hall.
async fn save(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.goto(&format!("/admin/content/{BOOKINGS}/new")).await?;
    a.wait("[data-testid=field-title]").await?;
    a.type_into("[data-testid=field-title]", "Acme booking").await?;
    a.choose("[data-testid=field-hall]", "acme").await?;
    let shown = "document.querySelector('[data-testid=field-hall]')?.innerText.includes('Acme hall')";
    if a.wait_until("Acme hall chosen", shown).await.is_err() {
        let reads: String = a.eval("document.querySelector('[data-testid=field-hall]')?.innerText ?? 'no hall box'").await?;
        return Err(format!("the hall box reads {reads:?} after Acme hall was chosen"));
    }
    a.click("[data-testid=save]").await?;
    let away = format!("location.pathname !== '/admin/content/{BOOKINGS}/new'");
    a.wait_until("the page after the save", &away).await?;
    let path = format!("/items/{BOOKINGS}?fields=id,hall&filter=%7B%22title%22%3A%7B%22_eq%22%3A%22Acme%20booking%22%7D%7D");
    let rows = t.data(token, "GET", &path, Value::Null).await;
    let saved = rows.as_array().and_then(|r| r.first()).cloned().unwrap_or(Value::Null);
    if saved["hall"] != "acme" {
        return Err(format!("the booking saved from the form is {rows}, not linked to acme"));
    }
    // The page of the saved booking shows the hall, at both widths.
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.goto(&format!("/admin/content/{BOOKINGS}/{}", saved["id"])).await?;
        a.wait_until("the hall of the saved booking", shown).await?;
        a.settled().await?;
        a.screenshot(&shot(&format!("booking-{w}.png"))).await?;
    }
    a.resize(1440, 900).await
}

/// Filter the bookings by Hall is Acme hall in the filter builder: the list shows the new booking only.
async fn filter(a: &Admin) -> Result<String, String> {
    a.goto(&format!("/admin/content/{BOOKINGS}")).await?;
    a.wait_until("both bookings", &format!("{TITLES}.length === 2")).await?;
    a.click("[data-testid=filter-toggle]").await?;
    a.wait("[data-testid=filter-panel-box]").await?;
    a.choose("[data-testid=filter-field]", "hall").await?;
    a.choose("[data-testid=filter-op]", "_eq").await?;
    a.choose("[data-testid=filter-value]", "acme").await?;
    if a.eval::<bool>("document.querySelector('[data-testid=filter-add]').disabled").await? {
        return Err("Add stays off with Acme hall chosen".into());
    }
    a.click("[data-testid=filter-add]").await?;
    a.click("[data-testid=filter-done]").await?;
    let only = format!("JSON.stringify({TITLES}) === '[\"Acme booking\"]'");
    a.wait_until("the Acme booking only", &only).await?;
    let chip = a.text("[data-testid=filter-chip-edit]").await?;
    if chip.trim() != "Hall is Acme hall" {
        return Err(format!("the chip of the filter reads {chip:?}"));
    }
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.settled().await?;
        a.screenshot(&shot(&format!("filtered-{w}.png"))).await?;
    }
    Ok(chip.trim().to_string())
}

/// The value list of the link offers one hall only (its first: Acme hall), and an address filters by the other: the chip still reads
/// "Hall is Zenith hall", looked up by its key, and so does the value when the chip is opened (issue #1121). Before, it read "Hall is zenith".
async fn beyond_the_list(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let path = format!("/fields/{BOOKINGS}/hall");
    let short = json!({"meta": {"control": "relation", "control_options": {"limit": 1}}});
    let set = t.send(Some(token), "PATCH", &path, short).await;
    if set.status != 200 {
        return Err(format!("PATCH {path} answered {}: {}", set.status, set.text));
    }
    std::fs::create_dir_all(SHOTS_1121).map_err(|e| e.to_string())?;
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.goto(&format!("/admin/content/{BOOKINGS}?filter=hall~_eq~zenith")).await?;
        a.wait_until("the Zenith booking only", &format!("JSON.stringify({TITLES}) === '[\"Zenith booking\"]'")).await?;
        let reads = "document.querySelector('[data-testid=filter-chip-edit]')?.innerText.trim()";
        if a.wait_until("the label of the hall in the chip", &format!("{reads} === 'Hall is Zenith hall'")).await.is_err() {
            let chip: String = a.eval(&format!("{reads} ?? 'no chip'")).await?;
            return Err(format!("the chip of a hall beyond the value list reads {chip:?}"));
        }
        a.settled().await?;
        a.screenshot(&std::path::PathBuf::from(format!("{SHOTS_1121}/chip-{w}.png"))).await?;
        a.click("[data-testid=filter-chip-edit]").await?;
        let value = "document.querySelector('[data-testid=filter-value]')";
        a.wait_until("the hall in the value box", &format!("({value}?.value || {value}?.innerText || '').includes('Zenith hall')")).await?;
        a.settled().await?;
        a.screenshot(&std::path::PathBuf::from(format!("{SHOTS_1121}/panel-{w}.png"))).await?;
        a.click("[data-testid=filter-done]").await?;
    }
    a.resize(1440, 900).await?;
    Ok("a hall beyond the value list of the link is named in its chip and its value box".into())
}

/// Every chosen hall is drawn inside the value box, with room to its border above and below.
const CHIPS_INSIDE: &str = "(() => { const box = document.querySelector('[data-testid=filter-value]').getBoundingClientRect(); \
    return [...document.querySelectorAll('[data-testid=filter-value] .chip')].map(c => c.getBoundingClientRect()) \
        .every(c => c.top >= box.top + 3 && c.bottom <= box.bottom - 3 && c.left > box.left && c.right < box.right); })()";

/// A filter names a hall that no look-up gives (as for one the person may not read): the value box shows its key beside the label of the
/// other hall, as the chip does, and choosing one more hall keeps it in the filter (issue #1121).
async fn unreadable(a: &Admin) -> Result<String, String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.goto(&format!("/admin/content/{BOOKINGS}?filter=hall~_in~zenith%1Fgone")).await?;
        chip_ends(a, "Zenith hall, gone").await?;
        a.click("[data-testid=filter-chip-edit]").await?;
        let labels = "[...document.querySelectorAll('[data-testid=filter-value] .chip')].map(c => c.innerText.trim()).join()";
        if a.wait_until("both halls in the value box", &format!("{labels} === 'Zenith hall,gone'")).await.is_err() {
            let reads: String = a.eval(labels).await?;
            return Err(format!("the value box of the halls zenith and gone reads {reads:?}"));
        }
        inside(a, w).await?;
        a.settled().await?;
        a.screenshot(&std::path::PathBuf::from(format!("{SHOTS_1121}/unreadable-{w}.png"))).await?;
        a.click("[data-testid=filter-value-open]").await?;
        a.click(".popover [role=option][data-value=acme]").await?;
        // The list stays open for more choices; Escape closes it, and the panel stays.
        a.press("Escape").await?;
        a.click("[data-testid=filter-add]").await?;
        chip_ends(a, "Acme hall, Zenith hall, gone").await?;
        // Three halls need a second row in the box, which grows with them.
        a.click("[data-testid=filter-done]").await?;
        a.click("[data-testid=filter-chip-edit]").await?;
        a.wait_until("three halls in the value box", &format!("{labels} === 'Acme hall,Zenith hall,gone'")).await?;
        a.settled().await?;
        a.screenshot(&std::path::PathBuf::from(format!("{SHOTS_1121}/three-{w}.png"))).await?;
        inside(a, w).await?;
    }
    a.resize(1440, 900).await?;
    Ok("a hall that cannot be read keeps its key in the chip and the value box, also after another hall is chosen".into())
}

/// While the look-up of a hall beyond the value list is on its way, the value box offers the hall by its key: choosing one more hall in that
/// time keeps it in the filter, and its label comes with the answer (issue #1165). Before, the key was dropped without a word.
async fn before_the_answer(a: &Admin) -> Result<String, String> {
    let mut held = a.hold(&format!("/items/{HALLS}?limit=1&sort=id&filter=*")).await?;
    let chosen = async {
        a.goto(&format!("/admin/content/{BOOKINGS}?filter=hall~_in~zenith")).await?;
        if !a.one_held(&mut held).await {
            return Err("the hall beyond the value list was not looked up".into());
        }
        a.click("[data-testid=filter-chip-edit]").await?;
        a.click("[data-testid=filter-value-open]").await?;
        a.click(".popover [role=option][data-value=acme]").await?;
        a.press("Escape").await?;
        a.click("[data-testid=filter-add]").await?;
        chip_ends(a, "Acme hall, zenith").await
    }
    .await;
    a.let_go(held).await;
    chosen?;
    chip_ends(a, "Acme hall, Zenith hall").await?;
    a.click("[data-testid=filter-done]").await?;
    Ok("a hall chosen before the look-up answered did not push the other one out of the filter".into())
}

/// Refuse a value box whose chosen halls reach out of its border at `w` px.
async fn inside(a: &Admin, w: u32) -> Result<(), String> {
    match a.eval::<bool>(CHIPS_INSIDE).await? {
        true => Ok(()),
        false => Err(format!("at {w} px a chosen hall touches the border of the value box or reaches over it")),
    }
}

/// Wait until the chip of the filter ends with `halls`, or say what it reads.
async fn chip_ends(a: &Admin, halls: &str) -> Result<(), String> {
    let reads = "(document.querySelector('[data-testid=filter-chip-edit]')?.innerText ?? 'no chip').trim()";
    if a.wait_until("the halls in the chip", &format!("{reads}.endsWith({halls:?})")).await.is_err() {
        let chip: String = a.eval(reads).await?;
        return Err(format!("the chip that should name {halls} reads {chip:?}"));
    }
    Ok(())
}

/// Words a refusal shown to an editor must not hold: the filter's own syntax and technical words (issue #1028).
const TECHNICAL: [&str; 6] = ["_eq", "SQL", "JSON", "{", "filter[", "RLS"];

/// An address that filters the bookings by a hall key of another kind (`3`, a number, where halls have text keys): the admin checks
/// keys with the kind the server gives, and the server refuses this one; the list then says so in plain words (issue #1028).
async fn refused(a: &Admin) -> Result<String, String> {
    a.goto(&format!("/admin/content/{BOOKINGS}?filter=hall~_eq~3")).await?;
    a.wait("[data-testid=error-alert]").await?;
    let said = a.text("[data-testid=error-alert]").await?;
    let said = said.trim().to_string();
    if !said.contains('3') || TECHNICAL.iter().any(|w| said.contains(w)) {
        return Err(format!("a hall key of another kind is refused with {said:?}"));
    }
    Ok(said)
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    std::fs::create_dir_all(SHOTS).map_err(|e| e.to_string())?;
    t.then_drop(&[BOOKINGS, HALLS], async |token| {
        build(t, token).await?;
        a.resize(1440, 900).await?;
        save(a, t, token).await?;
        let chip = filter(a).await?;
        let said = refused(a).await?;
        let beyond = beyond_the_list(a, t, token).await?;
        let kept = unreadable(a).await?;
        let early = before_the_answer(a).await?;
        Ok(format!("a booking linked to the hall acme was saved from the item form with that link; the filter {chip:?} finds it and not the other booking; a filter by the key 3 is refused with {said:?}; {beyond}; {kept}; {early}"))
    })
    .await
}
