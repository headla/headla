//! The measured look of the no-access screen of issue #544, checked by the step `role-areas` (the closest step; it drives the same pages
//! and keeps its own file to the checks of what each role sees): the screen has its icon, names the page that was refused, has even gaps
//! between its parts and an arrow on its way back; on a phone the way back is a 44 px target and nothing is cut off or wrapped in it, and the
//! Sign out icon of the header sits in the middle of its square button.

use crate::driver::Admin;

/// What the no-access screen says, whether it has its icon, and the gaps between its parts (icon, heading, text, way back). `quotes` is the
/// heading and the text together (no straight apostrophe or quote beside the typographic ones); `last_line` is the width of the text's
/// last line against its widest (a word left alone on the last line is far below half); `disc` is whether the icon's round tile has a
/// border and a background unlike the page behind it; `ring` is the contrast of the tile's border against that page (non-text contrast,
/// at least 3:1, so its edge shows: review of #544).
const NO_ACCESS: &str = "(() => { const lum = c => { const [r, g, b] = (c.match(/[\\d.]+/g) ?? ['0', '0', '0']).slice(0, 3).map(v => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; }; const contrast = (x, y) => { const [a, b] = [lum(x), lum(y)].sort((p, q) => q - p); return (a + 0.05) / (b + 0.05); }; const n = document.querySelector('[data-testid=no-access]'); const parts = [...n.children].map(c => c.getBoundingClientRect()); const gaps = parts.slice(1).map((r, i) => Math.round(r.top - parts[i].bottom)); const p = n.querySelector('p'); const range = document.createRange(); range.selectNodeContents(p); const tops = new Map(); for (const r of range.getClientRects()) { const k = Math.round(r.top); tops.set(k, (tops.get(k) ?? 0) + r.width); } const widths = [...tops.entries()].sort((a, b) => a[0] - b[0]).map(e => e[1]); const tile = n.querySelector('.not-found-icon'); const ts = tile ? getComputedStyle(tile) : null; let back = n; while (back && ['rgba(0, 0, 0, 0)', 'transparent'].includes(getComputedStyle(back).backgroundColor)) back = back.parentElement; const page = back ? getComputedStyle(back).backgroundColor : ''; return { text: p?.textContent ?? '', quotes: (n.querySelector('h2')?.textContent ?? '') + ' ' + (p?.textContent ?? ''), icon: !!n.querySelector('.not-found-icon svg'), back_icon: !!n.querySelector('[data-testid=not-found-back] svg'), gaps, last_line: widths.length < 2 ? 1 : widths[widths.length - 1] / Math.max(...widths), disc: !!ts && parseFloat(ts.borderTopWidth) >= 1 && ts.backgroundColor !== page, ring: ts ? contrast(ts.borderTopColor, page) : 0 }; })()";

/// The way back of the no-access screen: its height, whether its label is on one line, and whether its text fits.
const BACK: &str = "(() => { const b = document.querySelector('[data-testid=no-access] [data-testid=not-found-back]'); const r = b.getBoundingClientRect(); const s = getComputedStyle(b); return { high: r.height, one_line: r.height < 2 * parseFloat(s.lineHeight || '20') + parseFloat(s.paddingTop) + parseFloat(s.paddingBottom) + 2, fits: b.scrollWidth <= b.clientWidth + 1 }; })()";

/// How far the middle of the Sign out icon is from the middle of its button, in px (on a phone the button is the icon alone).
const SIGN_OUT: &str = "(() => { const b = document.querySelector('[data-testid=sign-out]').getBoundingClientRect(); const i = document.querySelector('[data-testid=sign-out] svg').getBoundingClientRect(); return Math.abs((b.left + b.right) / 2 - (i.left + i.right) / 2); })()";

#[derive(serde::Deserialize)]
struct NoAccess {
    text: String,
    icon: bool,
    back_icon: bool,
    gaps: Vec<f64>,
    quotes: String,
    last_line: f64,
    disc: bool,
    ring: f64,
}

#[derive(serde::Deserialize)]
struct Back {
    high: f64,
    one_line: bool,
    fits: bool,
}

/// The no-access screen of the data model (open): its icon, the name of the page and even gaps.
pub(super) async fn no_access(a: &Admin, who: &str) -> Result<(), String> {
    let n: NoAccess = a.eval(NO_ACCESS).await?;
    let even = n.gaps.len() == 3 && n.gaps.iter().all(|g| (g - n.gaps[0]).abs() <= 2.0);
    if !n.text.contains("Data model") || !n.icon || !n.back_icon || !even {
        return Err(format!(
            "{who}: the no-access screen of the data model says {:?}, icon {}, icon on the way back {}, gaps {:?}",
            n.text, n.icon, n.back_icon, n.gaps
        ));
    }
    // Review of #544: one style of apostrophe and quote, no word alone on the last line, and an icon tile that stands out.
    if n.quotes.contains(['\'', '"']) || n.last_line < 0.4 || !n.disc || n.ring < 3.0 {
        return Err(format!(
            "{who}: the no-access screen reads {:?}; its last line is {:.0}% of the widest; its icon tile stands out: {}, its ring {:.2}:1",
            n.quotes,
            n.last_line * 100.0,
            n.disc,
            n.ring
        ));
    }
    Ok(())
}

/// The way back of the no-access screen (open) at the window's width `w`: one line, not cut off, and 44 px high on a phone.
pub(super) async fn way_back(a: &Admin, w: u32) -> Result<(), String> {
    let b: Back = a.eval(BACK).await?;
    if !b.one_line || !b.fits || (w <= 600 && b.high < 43.5) {
        return Err(format!(
            "at {w}px the way back of the no-access screen is {:.0}px high, one line {}, fits {}",
            b.high, b.one_line, b.fits
        ));
    }
    header_row(a, &format!("at {w}px")).await?;
    let off: f64 = a.eval(SIGN_OUT).await?;
    if w <= 600 && off > 1.5 {
        return Err(format!("at {w}px the Sign out icon is {off:.1}px off the middle of its button"));
    }
    Ok(())
}

/// The edge of the open menu on a phone: its border, against the colour of the menu itself.
const DRAWER_EDGE: &str = "(() => { const s = getComputedStyle(document.querySelector('.navbar')); const probe = document.createElement('i'); probe.style.color = 'var(--gray-3)'; document.body.append(probe); const faint = getComputedStyle(probe).color; probe.remove(); return parseFloat(s.borderInlineEndWidth) >= 1 && s.borderInlineEndColor !== s.backgroundColor && s.borderInlineEndColor !== faint; })()";

/// The open menu on a phone shows where it ends: a border in the stronger line colour, not the faint one of the wide sidebar (review of
/// #544: in the dark theme the menu and the dimmed page were hard to tell apart).
pub(super) async fn drawer_edge(a: &Admin, who: &str) -> Result<(), String> {
    if a.eval::<bool>(DRAWER_EDGE).await? {
        Ok(())
    } else {
        Err(format!("{who}: the open menu has no visible edge"))
    }
}

/// The heights of the header's controls that are shown: the search button (issue #29), the menus' buttons, the avatar of the account and
/// Sign out. Below 440 px the theme button gives its place to the search button and is not shown, so it is not one of the row.
const HEADER_ROW: &str = "[...document.querySelectorAll('.header-user .icon-btn, .header-user .search-launcher, .header-account .avatar, [data-testid=sign-out]')].map(e => e.getBoundingClientRect()).filter(r => r.width > 0).map(r => r.height)";

/// The controls in the header's row are all as high as each other (review of #544: the avatar was lower than the buttons beside it).
pub(super) async fn header_row(a: &Admin, who: &str) -> Result<(), String> {
    let high: Vec<f64> = a.eval(HEADER_ROW).await?;
    let even = high.len() >= 4 && high.iter().all(|h| (h - high[0]).abs() <= 1.0);
    if even {
        Ok(())
    } else {
        Err(format!("{who}: the header's controls are {high:?} px high"))
    }
}
