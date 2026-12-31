//! Issue #568: the title of a user page that is an email address (a user with no name) is whole on at most three lines at 390 px, with no
//! ellipsis (issue #762): it breaks only after an `@`, a `.`, a hyphen or a space, except a word wider than a line (it breaks inside, balanced).
//! The breadcrumb shows the same text whole with the same rule. Issues #707, #979: the buttons under it start at the left edge of the head (its tile, or the title when it has none).
//! The step measures every character of the title. The closest step is `review_342::phone` (the page head on a phone); this one needs a user made through
//! the API, which that function has no target for, so it is a file of its own. With `HEADLA_CHECK_SHOTS` set it saves the head at 390 px.

use crate::driver::Admin;
use crate::steps::auth::accounts::make_user;
use crate::steps::mail::mailflows::remove;
use crate::target::Target;
use std::time::Duration;

crate::steps::auto_step!("title-break", 402, |c, r| {
    let Some(a) = c.admin else {
        return r.record("title-break", false, "needs the browser");
    };
    let limit = Duration::from_secs(120);
    let done = crate::wait::then_clean(limit, run(a, c.target), clean(c.target)).await;
    match done {
        Ok(d) => r.record("title-break", true, d),
        Err(e) => r.record("title-break", false, format!("{e} (at {})", a.path().await)),
    }
});

/// An address as short as the one of the issue, one that cannot fit a line of a phone, and one whose local part is a single word wider
/// than a line (it has no break point: it wraps whole and breaks inside its local part only, balanced, with no ellipsis).
const EMAILS: [&str; 3] = [
    "twofa@example.com",
    "long.team.mailbox.person@example-organisation.com",
    "averylongmailboxnamewithnobreakpointatall@x.io",
];

/// For the title: the number of lines, the text that sits in a place a person could not break (a line change after a letter), the text
/// is wider than its box (cut off without a way to read it).
const TITLE: &str = "(() => { const h = document.querySelector('[data-testid=page-title]'); if (!h) return 'missing'; \
    const w = document.createTreeWalker(h, NodeFilter.SHOW_TEXT); const marks = []; \
    for (let n = w.nextNode(); n; n = w.nextNode()) for (let i = 0; i < n.length; i++) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 1); \
      const b = r.getBoundingClientRect(); marks.push({ c: n.data[i], top: Math.round(b.top) }); } \
    const at = marks.findIndex(m => m.c === '@'); const bad = [], local = []; \
    for (let i = 1; i < marks.length; i++) if (marks[i].top > marks[i - 1].top + 2 && !/[@.\\- ]/.test(marks[i - 1].c)) (at < 0 || i <= at ? local : bad).push(marks.slice(Math.max(0, i - 3), i + 3).map(m => m.c).join('')); \
    const per = {}; for (const m of marks) if (m.c !== ' ') per[m.top] = (per[m.top] || 0) + 1; const orphan = Object.keys(per).length > 1 && Object.values(per).some(n => n === 1); \
    const lines = new Set(marks.map(m => m.top)).size; \
    const cr = document.querySelector('[data-testid=breadcrumbs] .current'); \
    return JSON.stringify({ lines, bad, local, orphan, ellipsis: getComputedStyle(h).textOverflow === 'ellipsis', tip: h.title.startsWith(h.textContent), crumb: !!cr && cr.title === h.textContent && cr.textContent === h.textContent, crumbWhole: !!cr && cr.scrollWidth <= cr.clientWidth + 1 && cr.scrollHeight <= cr.clientHeight + 1 && cr.getBoundingClientRect().right <= innerWidth && document.documentElement.scrollWidth <= innerWidth + 1, wide: h.scrollWidth > h.clientWidth + 1, clipped: h.scrollHeight > h.clientHeight + 1, repeated: [...document.querySelectorAll('.page-head .subtitle')].some(p => p.textContent.trim() === h.textContent.trim()) }); })()";

/// How far the first text button of the head stands from the left edge of the head, the tile's or the title's (issues #707, #979); -1000 when there is no button.
const BUTTONS_AT_TITLE: &str = "(() => { const t = document.querySelector('[data-testid=page-title]'); \
    const b = [...document.querySelectorAll('[data-testid=action-bar] .page-actions .btn:not(.icon-btn)')].filter(e => e.getClientRects().length); \
    const tile = document.querySelector('.page-head.sticky > .coll-tile'); const edge = Math.min(t?.getBoundingClientRect().left ?? 1e6, tile?.getBoundingClientRect().left ?? 1e6); \
    return t && b.length ? Math.round(Math.min(...b.map(e => e.getBoundingClientRect().left)) - edge) : -1000; })()";

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let (w, h): (u32, u32) = {
        let s: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
        (s.first().copied().unwrap_or(1440), s.get(1).copied().unwrap_or(900))
    };
    a.resize(390, 844).await?;
    let seen = measured(a, t, &admin).await;
    a.resize(w, h).await?;
    seen
}

async fn measured(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let mut lines = vec![];
    for (n, email) in EMAILS.iter().enumerate() {
        let id = make_user(t, admin, email, &["editor"]).await?;
        a.goto(&format!("/admin/users/{id}")).await?;
        a.wait("[data-testid=user-email]").await?;
        a.settled().await?;
        let seen: String = a.eval(TITLE).await?;
        let v: serde_json::Value = serde_json::from_str(&seen).map_err(|_| format!("the title of {email}: {seen}"))?;
        // A break after `@` or `.` is always required: nothing breaks inside the domain. Only the local part of the last address (the word
        // with no break point) may break inside its word, balanced over the lines, and no line holds one letter alone.
        let inside_ok = n == 2;
        let broken = v["lines"].as_u64().is_none_or(|n| n > 3)
            || v["bad"].as_array().is_none_or(|b| !b.is_empty())
            || v["local"].as_array().is_none_or(|b| !inside_ok && !b.is_empty())
            || v["orphan"] != false;
        // The title is whole (issue #762): never wider than its box, so no ellipsis is needed.
        let cut_badly = v["wide"] != false || v["ellipsis"] == true;
        if broken || cut_badly || v["tip"] != true || v["crumb"] != true || v["clipped"] != false || v["crumbWhole"] != true || v["repeated"] != false {
            return Err(format!("the title {email} at 390 px breaks at a place that is not a break point (or leaves one letter alone on a line), is cut or ends in an ellipsis, has no tooltip, differs from its breadcrumb, is cut in the breadcrumb (issue #762: the address is whole there) or is repeated as the description: {seen}"));
        }
        let off: i64 = a.eval(BUTTONS_AT_TITLE).await?;
        if off != -1000 && off.abs() > 2 {
            return Err(format!("the buttons of the head of {email} start {off} px from the left edge of the head"));
        }
        lines.push(v["lines"].to_string());
        if let Some(path) = crate::env::review_shot(&format!("title-break-{n}-390")) {
            // The picture is the top of the screen at the phone's width: the header, the breadcrumb, the title, the buttons and the tabs.
            let head = "({ scrollIntoView: () => window.scrollTo(0, 0), getBoundingClientRect: () => ({ left: 12, top: 12, width: innerWidth - 24, height: 360 }) })";
            a.screenshot_scaled(head, &path, 0.5).await?;
        }
    }
    Ok(format!("at 390 px the title of a user page that is an email address wraps whole at its break points with no ellipsis (lines: {}), a word with no break point breaks inside its local part only, no line holds one letter, and the breadcrumb shows it whole", lines.join(", ")))
}

async fn clean(t: &Target) -> Result<(), String> {
    if let Some(admin) = t.login("admin@example.com", crate::password::demo()).await {
        for email in EMAILS {
            remove(t, &admin, email).await;
        }
    }
    Ok(())
}
