//! The language of the admin (issue #21): a person picks it from the header menu or on the account page and every visible
//! string changes at once, without a reload; it is saved with the account and read again after a reload; Arabic turns the layout
//! from right to left; dates follow the language; and a browser that asks for Arabic gets the sign-in page in Arabic.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::Value;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("languages", 396)];

/// English words of the account page that must be gone once the admin is in another language.
const ENGLISH: [&str; 7] = [
    "Sign out",
    "Appearance",
    "Change password",
    "Your account",
    "Data model",
    "API tokens",
    "Two-factor sign-in",
];

/// The `lang` and `dir` of the root element.
async fn page_language(a: &Admin) -> Result<(String, String), String> {
    let lang: String = a.eval("document.documentElement.lang").await?;
    let dir: String = a.eval("document.documentElement.dir").await?;
    Ok((lang, dir))
}

async fn language_is(a: &Admin, tag: &str) -> Result<(), String> {
    a.wait_until(
        &format!("the admin in {tag}"),
        &format!("document.documentElement.lang === '{tag}'"),
    )
    .await
}

/// What the language button of the header is called in each language: the screen is drawn again when its text is.
fn menu_name(tag: &str) -> &'static str {
    match tag {
        "ar" => "اللغة",
        _ => "Language",
    }
}

/// Choose a language from the menu of the header and wait until the screen is drawn again in it.
pub(crate) async fn pick(a: &Admin, tag: &str) -> Result<(), String> {
    a.click("[data-testid=language-menu]").await?;
    a.wait("[data-testid=language-menu-list]").await?;
    a.click(&format!("[data-testid=language-{tag}]")).await?;
    language_is(a, tag).await?;
    a.wait_until(
        &format!("the screen drawn in {tag}"),
        &format!(
            "document.querySelector('[data-testid=language-menu]')?.getAttribute('aria-label') === '{}'",
            menu_name(tag)
        ),
    )
    .await
}

/// The words of the page, as a person reads them.
async fn words(a: &Admin) -> String {
    a.eval::<String>("document.body.innerText")
        .await
        .unwrap_or_default()
}

/// The first English word that is still on the page, with the line it is on.
async fn stray_english(a: &Admin) -> Option<String> {
    let _ = a.settled().await;
    let text = words(a).await;
    ENGLISH.iter().find_map(|w| {
        let line = text.lines().find(|l| l.contains(w))?;
        Some(format!("{w}: {line}"))
    })
}

/// The language the account has saved (`null` when it follows the browser).
async fn saved(t: &Target, token: &str) -> Value {
    let me = Request::new("GET", "/users/me/preferences").token(Some(token));
    t.call(me).await.data()["language"].clone()
}

pub(crate) async fn saved_is(t: &Target, token: &str, want: &Value) -> Result<(), String> {
    let mut got = saved(t, token).await;
    for _ in 0..20 {
        if &got == want {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        got = saved(t, token).await;
    }
    Err(format!("the account has {got}, not {want}"))
}

/// Arabic from the menu: every string changes at once without a reload, and the account keeps it.
async fn arabic_from_menu(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=language-card]").await?;
    a.eval::<bool>("(window.__kept = 1, true)").await?;
    pick(a, "ar").await?;
    let kept: bool = a.eval("window.__kept === 1").await?;
    let text = words(a).await;
    if !kept || !text.contains("تغيير كلمة المرور") || !text.contains("الإعدادات") {
        return Err(format!("Arabic: no reload {kept}, text {:?}", text.chars().take(80).collect::<String>()));
    }
    if let Some(word) = stray_english(a).await {
        return Err(format!("still English in Arabic: `{word}`"));
    }
    saved_is(t, token, &Value::from("ar")).await?;
    a.goto("/admin/account").await?;
    language_is(a, "ar").await?;
    a.wait_until(
        "the screen in Arabic",
        "document.body.innerText.includes('تغيير كلمة المرور')",
    )
    .await?;
    Ok("Arabic from the menu, no reload, saved, read again after a reload".into())
}

/// Arabic turns the layout of the account page: `dir=rtl`, the sidebar on the right, nothing wider than the window.
async fn arabic_layout(a: &Admin) -> Result<String, String> {
    let _ = a.settled().await;
    let (_, dir) = page_language(a).await?;
    let right: bool = a
        .eval("(() => { const n = document.querySelector('[data-testid=app-navbar]'); return !!n && n.getBoundingClientRect().left > innerWidth / 2; })()")
        .await?;
    let wide: bool = a
        .eval("document.documentElement.scrollWidth > innerWidth + 1")
        .await?;
    if dir != "rtl" || !right || wide {
        return Err(format!(
            "Arabic: dir {dir}, sidebar on the right {right}, too wide {wide}"
        ));
    }
    sessions_in_arabic(a).await?;
    Ok("right to left, the sidebar on the right, no sideways scroll, the times of the sessions in Arabic".into())
}

/// Does `text` hold a date written year-month-day with hyphens (`2026-11-25`)?
fn iso_date(text: &str) -> bool {
    text.as_bytes().windows(10).any(|w| {
        w.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
    })
}

/// The sessions list of the account page names the month in Arabic and shows no ISO date (issue #238), and each time ends with the
/// zone it is read in, after "في" and the clock, as plain text with no direction mark (issues #1361, #109: every time names its zone; "UTC" is that zone's name in every language).
async fn sessions_in_arabic(a: &Admin) -> Result<(), String> {
    a.wait("[data-testid=session-row]").await?;
    let row: String = a
        .eval("document.querySelector('[data-testid=session-row]').innerText")
        .await?;
    let named: bool = a
        .eval("/(يناير|فبراير|مارس|أبريل|مايو|يونيو|يوليو|أغسطس|سبتمبر|أكتوبر|نوفمبر|ديسمبر)/.test(document.querySelector('[data-testid=session-row]').innerText)")
        .await?;
    let zoned: bool = a
        .eval("(document.querySelector('[data-testid=session-row]').innerText.match(/في \\d{2}:\\d{2} UTC/g) || []).length === 2")
        .await?;
    if !named || !zoned || iso_date(&row) {
        return Err(format!("Arabic: the times of the sessions are not in Arabic ({row:?})"));
    }
    Ok(())
}

/// Dates and numbers in the language: the search reads a day in it, and the activity list writes its dates in it.
async fn dates_in_language(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    super::language_search::search_in_chosen(a, t, token).await?;
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=app-header]").await?;
    language_is(a, "ar").await?;
    a.wait_until(
        "a row of the log",
        "document.querySelectorAll('tbody tr, [role=row]').length > 2",
    )
    .await?;
    let arabic_digits: bool = a
        .eval("/(يناير|فبراير|مارس|أبريل|مايو|يونيو|يوليو|أغسطس|سبتمبر|أكتوبر|نوفمبر|ديسمبر)/.test(document.querySelector('main').innerText)")
        .await?;
    if !arabic_digits {
        let row: String = a.eval("document.querySelector('main tbody tr, main [role=row]')?.innerText.slice(0, 120) ?? ''").await?;
        return Err(format!("Arabic: the times of the activity list do not name the month in Arabic (first row: {row:?})"));
    }
    pick(a, "en").await?;
    let latin: bool = a
        .eval("!/(يناير|فبراير|مارس|أبريل|مايو|يونيو|يوليو|أغسطس|سبتمبر|أكتوبر|نوفمبر|ديسمبر)/.test(document.querySelector('main').innerText)")
        .await?;
    if !latin {
        return Err(
            "English: the times of the activity list still name the month in Arabic".into(),
        );
    }
    Ok("the dates name the month in the language".into())
}

/// The account page: "the language of my browser" clears the choice.
async fn follow_browser(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=account-language]").await?;
    a.choose("[data-testid=account-language]", "ar").await?;
    language_is(a, "ar").await?;
    a.wait_until(
        "the screen in Arabic",
        "document.body.innerText.includes('لغة الواجهة')",
    )
    .await?;
    saved_is(t, token, &Value::from("ar")).await?;
    a.choose("[data-testid=account-language]", "browser")
        .await?;
    language_is(a, "en").await?;
    a.wait_until(
        "the screen in English",
        "document.body.innerText.includes('Admin language')",
    )
    .await?;
    saved_is(t, token, &Value::Null).await?;
    Ok("the account page sets and clears the language".into())
}

/// A browser that asks for Arabic gets the sign-in page in Arabic.
async fn browser_default(base: &str) -> Result<String, String> {
    let b = Admin::open_sized(base, 1440, 900, false).await?;
    let result = async {
        // The browser opens the admin at once, and that first page keeps its language (English) for the next visit, which then wins
        // over the browser's. The check is about a first visit, so it waits for that page and forgets what it kept (issue #344: the
        // step passed only when its navigation came before the page had kept its language).
        b.wait("[data-testid=login-submit]").await?;
        b.eval::<bool>("(localStorage.clear(), true)").await?;
        b.page
            .evaluate_on_new_document("Object.defineProperty(navigator, 'languages', { get: () => ['ar-EG', 'ar'] }); Object.defineProperty(navigator, 'language', { get: () => 'ar-EG' });")
            .await
            .map_err(|e| e.to_string())?;
        b.goto("/admin/").await?;
        b.wait("[data-testid=login-submit]").await?;
        language_is(&b, "ar").await?;
        let text = words(&b).await;
        if !text.contains("مرحبًا بعودتك") {
            return Err("the sign-in page is not in Arabic for an Arabic browser".to_string());
        }
        Ok("an Arabic browser gets the sign-in page in Arabic".to_string())
    }
    .await;
    b.close().await;
    result
}

async fn run(a: &Admin, base: &str, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        let menu = arabic_from_menu(a, t, &token).await?;
        let layout = arabic_layout(a).await?;
        let dates = dates_in_language(a, t, &token).await?;
        let own = follow_browser(a, t, &token).await?;
        let browser = browser_default(base).await?;
        Ok(format!("{menu}; {layout}; {dates}; {own}; {browser}"))
    }
    .await;
    // However the step ends, the account follows the browser again and the page is loaded again in English (issue #446: a stop in
    // Arabic left the open page in Arabic for the appearance step).
    super::language_left::ended(result, super::language_left::english_again(a, t, &token).await)
}

pub(crate) async fn languages(a: &Admin, base: &str, t: &Target, r: &mut Report) {
    match run(a, base, t).await {
        Ok(d) => r.record("languages", true, d),
        Err(e) => r.record("languages", false, format!("{e} (at {})", a.path().await)),
    }
}
