//! The admin browser is back in English after a step that changed its language, however that step ends (issue #446). The admin
//! takes the account's language only when it loads: the languages step cleared the account's language through the API when it
//! stopped in Arabic, but the open page stayed in Arabic, so the appearance step after it waited in vain for the English
//! "Settings saved" (the server's own messages, such as the password rule's, were still English and passed).

use super::language::{pick, saved_is};
use super::theme_refused::{ANSWERED, FORGET};
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::Value;

// The languages step stopping in Arabic, played again as a step of its own (review of issue #446: inside the appearance step a
// fault of the language menu failed appearance). It runs after the steps `plan.rs` names, the appearance step among them.
crate::steps::auto_step!("language-left", 398, |c, r| {
    let Some(a) = c.admin else { return };
    match left_in_arabic(a, c.target).await {
        Ok(d) => r.record("language-left", true, d),
        Err(e) => r.record("language-left", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Load the admin again, so it takes the account's language (none: the browser's, English), and wait until it is in English.
pub(crate) async fn back_in_english(a: &Admin) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.wait_loaded("[data-testid=app-header], [data-testid=login-email]")
        .await?;
    if let Err(e) = a
        .wait_until("the admin in English", "document.documentElement.lang === 'en'")
        .await
    {
        let lang: String = a.eval("document.documentElement.lang").await.unwrap_or_default();
        return Err(format!("{e}; the admin is in {lang:?}"));
    }
    Ok(())
}

/// Clear the account's language through the API, as the languages step does however it ends. First the page `a` waits for the answers to
/// its own saves: the account can hold a choice before the page has the answer, and the next page would save the kept choice again
/// (issue #1866: the admin stayed in Arabic, and the ten steps after it failed). A choice without an answer is forgotten
/// and reported.
async fn clear(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let answered = a.wait_until("the account to answer the choices", ANSWERED).await;
    let forgotten = a.eval::<bool>(FORGET).await;
    let clear = Request::new("PATCH", "/users/me/preferences")
        .token(Some(token))
        .body(serde_json::json!({ "language": null }));
    t.call(clear).await;
    answered.and(forgotten.map(|_| ()))
}

/// The account without a language and the page in English again. The page is loaded again also when a choice got no answer.
pub(crate) async fn english_again(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let answered = clear(a, t, token).await;
    let english = back_in_english(a).await;
    answered.and(english)
}

/// The step's result with the fault of coming back to English added to it (never hiding the step's own fault).
pub(crate) fn ended(seen: Result<String, String>, english: Result<(), String>) -> Result<String, String> {
    match (seen, english) {
        (Ok(d), Ok(())) => Ok(format!("{d}; the admin is back in English")),
        (Err(e), Ok(())) => Err(e),
        (Ok(_), Err(b)) => Err(format!("the admin is not back in English: {b}")),
        (Err(e), Err(b)) => Err(format!("{e}; the admin is not back in English either: {b}")),
    }
}

/// The languages step stopping in Arabic, played again: Arabic from the header menu and kept by the account, the account's
/// language cleared through the API while the page stays Arabic; then [`back_in_english`] brings the page back to English.
pub(crate) async fn left_in_arabic(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let shown = async {
        pick(a, "ar").await?;
        saved_is(t, &token, &Value::from("ar")).await?;
        Ok("a page left in Arabic while the account's language was cleared was loaded again".to_string())
    }
    .await;
    ended(shown, english_again(a, t, &token).await)
}

#[cfg(test)]
#[path = "language_left_tests.rs"]
mod tests;
