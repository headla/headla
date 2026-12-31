//! How the user picker of issue #393 looks, measured while its list is open, at a wide window and at a phone width: the search box
//! alone shows the focus (one border, no second ring) and has the search icon, the search box and the rows start at one left edge,
//! no name or email is cut off, the list touches its field (a sheet along the bottom on a phone, over nothing it hides), every row
//! and the field are 44 px targets on a phone, and the card has as much room under its last field as above its first label.

use crate::driver::Admin;

/// What is wrong with the open list, or "".
const OPEN: &str = "(() => { const box = document.getElementById('field-user_id-input-box'), pop = document.getElementById('field-user_id-input-popover'); \
    if (!box || !pop) return 'the field or its list is missing'; \
    const b = box.getBoundingClientRect(), p = pop.getBoundingClientRect(), phone = innerWidth <= 600; \
    const search = pop.querySelector('.lb-search input'); \
    if (!search || document.activeElement !== search) return 'the search box does not hold the focus'; \
    if (getComputedStyle(box).borderTopColor === getComputedStyle(search).borderTopColor) return 'the field shows the focus while its search box has it'; \
    const s = getComputedStyle(search); if (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) return 'the search box has a second focus ring'; \
    if (!pop.querySelector('.lb-search svg')) return 'the search box has no search icon'; \
    const os = [...pop.querySelectorAll('[role=option]')]; if (!os.length) return 'no option is listed'; \
    const left = search.getBoundingClientRect().left; \
    for (const o of os) { const r = o.getBoundingClientRect(); \
      if (Math.abs(r.left - left) > 1) return 'the search box starts at ' + left + ' px and a row at ' + r.left + ' px'; \
      for (const t of o.querySelectorAll('.lb-label, .lb-description')) { if (t.scrollWidth > t.clientWidth + 1) return 'cut off: ' + t.innerText; } \
      if (phone && r.height < 44) return 'a row is ' + r.height + ' px high'; } \
    if (phone) { if (b.height < 44) return 'the field is ' + b.height + ' px high'; \
      if (Math.abs(p.bottom - document.documentElement.clientHeight) > 1 || p.left > 1 || Math.abs(p.right - document.documentElement.clientWidth) > 1) return 'the list is not a sheet along the bottom'; } \
    else if (!(Math.abs(p.top - b.bottom) <= 8 || Math.abs(b.top - p.bottom) <= 8)) return 'the list is ' + Math.round(p.top - b.bottom) + ' px from its field'; \
    return ''; })()";

/// What is wrong with the card of the form, or "": the room under the last field is the room above the first label.
const CARD: &str = "(() => { const grid = document.querySelector('.item-fields'), card = grid?.closest('.card'); if (!card) return 'no form'; \
    const c = card.getBoundingClientRect(), label = grid.querySelector('.label').getBoundingClientRect(); \
    const last = grid.lastElementChild.getBoundingClientRect(); \
    const top = label.top - c.top, bottom = c.bottom - last.bottom; \
    return Math.abs(top - bottom) > 4 ? 'the card has ' + Math.round(top) + ' px above its first label and ' + Math.round(bottom) + ' px under its last field' : ''; })()";

/// The search box of the open list of the field.
pub const SEARCH: &str = ".popover .lb-search input";

/// Open the list of the field and type `typed`: `one` is the only option left.
pub async fn search(a: &Admin, typed: &str, one: &str) -> Result<(), String> {
    a.wait("[data-testid=field-user_id]").await?;
    a.click("[data-testid=field-user_id]").await?;
    a.type_into(SEARCH, typed).await?;
    let left = format!(
        "(() => {{ const os = [...document.querySelectorAll('.popover [role=option]')]; return os.length === 1 && os[0].dataset.value === {one:?}; }})()"
    );
    a.wait_until("the search to find one person", &left).await
}

/// The open list at a wide window and at a phone width, measured and pictured; the window is restored after.
pub async fn pictures(a: &Admin, typed: &str, one: &str) -> Result<(), String> {
    std::fs::create_dir_all("shots/review-393").map_err(|e| e.to_string())?;
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.settled().await?;
        let card: String = a.eval(CARD).await?;
        search(a, typed, one).await?;
        a.settled().await?;
        let open: String = a.eval(OPEN).await?;
        if let Some(fault) = [card, open].into_iter().find(|f| !f.is_empty()) {
            return Err(format!("{fault} at {width} px"));
        }
        a.screenshot(std::path::Path::new(&format!("shots/review-393/user-picker-{width}.png"))).await?;
        a.press("Escape").await?;
        a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    }
    a.resize(1280, 800).await
}
