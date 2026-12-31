//! What the first screenshot review of issue #283 measured on the two-factor code page, so it cannot come back. The closest test is
//! `two_factor` in `auth/twofactor.rs`, which signs in with a code; this file measures the page the code is typed on, at 1440 and
//! 390 px: the recovery link starts where the boxes and the button start, and the boxes reach the button's right edge. Where the
//! button comes straight after the link (the provider page), the link has the same space above it as below it.

use crate::driver::Admin;

/// The code page: the switch's left edge is the first box's and the button's; the last box's right edge is the button's; where the
/// button follows the switch directly, the space above the switch's text (from the boxes) equals the space below it, within 2 px; at a
/// phone width the switch is a 44 px touch target; on a wide window the link's words stand at least 10 px under the help text above them
/// (issue #1324: a 2 px rule once put them about 6 px under it; the margin of 0.875rem is 14 px). The result is the four parts joined by `|`, then `#` and the numbers for a message.
const CODE_PAGE: &str = "(() => { const q = s => document.querySelector(s); const sw = q('[data-testid=login-otp-switch]'), first = q('[data-testid=login-otp-0]'), \
    last = q('[data-testid=login-otp-5]'), btn = q('[data-testid=login-submit]') || q('[data-testid=provider-pending-submit]'); \
    if (!sw || !first || !last || !btn) return 'missing'; const after = sw.closest('.field').nextElementSibling; const direct = after === btn; \
    const pin = first.closest('.pin') || first.parentElement; const pr = pin.getBoundingClientRect(), sr = sw.getBoundingClientRect(), \
    br = btn.getBoundingClientRect(), fr = first.getBoundingClientRect(), lr = last.getBoundingClientRect(); \
    const range = document.createRange(); range.selectNodeContents(sw); const tr = range.getBoundingClientRect(); \
    const above = tr.top - pr.bottom, below = br.top - tr.bottom; \
    const help = sw.closest('.field').querySelector('.description'), helpGap = help ? tr.top - help.getBoundingClientRect().bottom : 0; \
    return [Math.abs(sr.left - fr.left) <= 1 && Math.abs(sr.left - br.left) <= 1, Math.abs(lr.right - br.right) <= 1, !direct || Math.abs(above - below) <= 2, \
      innerWidth > 900 || sr.height >= 44, innerWidth <= 900 || (!!help && helpGap >= 10)].join('|') + '#' + [sr.left, fr.left, br.left, lr.right, br.right, above, below, sr.height, direct ? 1 : 0, helpGap].map(n => Number(n).toFixed(1)).join(' '); })()";

/// The code page at 1440 and at 390 px; the window is as it was afterwards. Call it while the code boxes show.
pub(crate) async fn code_page(a: &Admin) -> Result<(), String> {
    let s: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
    let (w, h) = (s.first().copied().unwrap_or(1440), s.get(1).copied().unwrap_or(900));
    let mut result = Ok(());
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        let seen: String = a.eval(CODE_PAGE).await?;
        let (parts, numbers) = seen.split_once('#').unwrap_or((seen.as_str(), ""));
        if parts.split('|').any(|p| p != "true") {
            result = Err(format!("the code page at {width} px: {parts} (left edges, right edges, the space above and below the link, touch target, the gap under the help text), numbers {numbers}"));
            break;
        }
    }
    a.resize(w, h).await?;
    result
}
