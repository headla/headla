//! Issue #239: the server's own words follow the language of the admin. With the admin in Arabic, the roles list names the built-in
//! roles in Arabic (the admin sends its language as `Accept-Language`, so the names come from the server already translated), no English
//! name of a built-in role is left, the names are on one line and not cut off at 1440 and 390 px, and a problem the server answers to an
//! Arabic request has an Arabic title and keeps its code. The closest step is `languages` (`users/language.rs`): it checks the admin's own
//! text and is at its size limit, so this step is a file of its own.

use super::language::pick;
use super::language_left::{ended, english_again};
use crate::driver::Admin;
use crate::target::Target;

crate::steps::auto_step!("server-words", 925, |c, r| {
    let done = async {
        let token = c.target.admin_token().await?;
        let a = Admin::open_sized(c.base, 1440, 900, false).await?;
        let seen = run(&a, c.target, &token).await;
        let english = english_again(&a, c.target, &token).await;
        a.close().await;
        ended(seen, english)
    };
    match done.await {
        Ok(d) => r.record("server-words", true, d),
        Err(e) => r.record("server-words", false, e),
    }
});

/// The Arabic names of the built-in roles, and the English ones that must be gone.
const ARABIC: [&str; 3] = ["مجهول", "مسجل الدخول", "المسؤول"];
const ENGLISH: [&str; 3] = ["Anonymous", "Signed in", "Administrator"];

/// The text of every role row, and each element that holds the whole name of a built-in role in Arabic but wraps it onto a
/// second line or cuts it off ("" when none).
const ROWS: &str = "(() => { const names = ['مجهول', 'مسجل الدخول', 'المسؤول']; \
  const rows = [...document.querySelectorAll('[data-testid^=role-row-]')]; \
  const cells = rows.flatMap((r) => [...r.querySelectorAll('*')]).filter((e) => e.children.length === 0 && names.includes(e.textContent.trim())); \
  const bad = cells.filter((e) => { const lh = parseFloat(getComputedStyle(e).lineHeight) || 20; \
    return e.scrollWidth > e.clientWidth + 1 || e.getClientRects().length > 1 || e.getBoundingClientRect().height > 1.6 * lh; }); \
  return JSON.stringify({ text: rows.map((r) => r.innerText).join('\\n'), seen: cells.length, bad: bad.map((e) => e.textContent.trim()) }); })()";

/// A problem the server answers to an Arabic request (no token, so the roles are refused): `title|code`.
const PROBLEM: &str = "fetch('/roles', { headers: { 'Accept-Language': 'ar' } }).then((r) => r.json()).then((p) => p.title + '|' + p.code)";

async fn run(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=language-card]").await?;
    pick(a, "ar").await?;
    super::language::saved_is(t, token, &serde_json::Value::from("ar")).await?;
    let mut said = vec![];
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.goto("/admin/roles").await?;
        a.wait_until("the built-in roles in Arabic", "document.body.innerText.includes('مجهول')").await?;
        let _ = a.settled().await;
        said.push(rows_hold(a, width).await?);
        if let Some(file) = crate::env::review_shot(&format!("server-words-roles-{width}")) {
            a.screenshot(&file).await?;
        }
    }
    let problem: String = a.eval(PROBLEM).await?;
    let (title, code) = problem.split_once('|').unwrap_or((&problem, ""));
    if !title.chars().any(|ch| ('\u{0600}'..='\u{06FF}').contains(&ch)) || code.is_empty() || code.contains(' ') {
        return Err(format!("a problem to an Arabic request reads {problem:?}"));
    }
    a.resize(1440, 900).await?;
    Ok(format!("{}; a refused request in Arabic answers \"{title}\" with the code {code}", said.join("; ")))
}

/// The roles list at `width`: every Arabic name, no English one, nothing wrapped or cut off.
async fn rows_hold(a: &Admin, width: u32) -> Result<String, String> {
    let seen: serde_json::Value = serde_json::from_str(&a.eval::<String>(ROWS).await?).map_err(|e| e.to_string())?;
    let text = seen["text"].as_str().unwrap_or_default();
    let missing: Vec<&str> = ARABIC.iter().copied().filter(|n| !text.contains(n)).collect();
    let stray: Vec<&str> = ENGLISH.iter().copied().filter(|n| text.contains(n)).collect();
    let bad = seen["bad"].as_array().map_or(0, Vec::len);
    let measured = seen["seen"].as_u64().unwrap_or(0);
    if !missing.is_empty() || !stray.is_empty() || bad > 0 || measured < 3 {
        return Err(format!(
            "roles at {width} px: Arabic names missing {missing:?}, English left {stray:?}, {measured} names measured, wrapped or cut off {}",
            seen["bad"]
        ));
    }
    Ok(format!("the built-in roles are named in Arabic at {width} px, on one line"))
}
