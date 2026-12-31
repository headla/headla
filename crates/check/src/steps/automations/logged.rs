//! The activity entry of a new webhook (issue #1241), part of the step `webhook-page`: the Collection cell names the webhooks in the language
//! of the admin, never by the key, and the button of the panel opens the page of that webhook. Closest step: `details`, which opens
//! the entry of an item; it makes no webhook, and `page.rs`, which does, has its own subject. With `HEADLA_CHECK_SHOTS` set it takes the
//! list and the panel, light, at 1440 and 390 px.

use crate::driver::Admin;

/// The first row of the log about a webhook that was made: its id and what its Collection cell says, whatever the language.
const MADE: &str = "(() => { const r = [...document.querySelectorAll('[data-testid=activity-row]')].find(r => r.querySelector('[data-code=create]')); \
    return r ? [r.dataset.id, r.querySelector('[id$=\"-c-collection\"]').innerText.trim()] : ['', 'no entry']; })()";

/// What the Webhooks are called in Arabic (`common-webhooks` in `admin/locales/ar.ftl`). English says "Webhooks", which a key made into a
/// title says too, so only another language shows that the name is translated.
const ARABIC: &str = "ويب هوك";

/// What the panel says of the new webhook (issue #1740): the names of its address, its events and its switch, then the two last values.
const SAID: &str = "['url .change-field', 'events .change-field', 'enabled .change-field', 'events .change-value', 'enabled .change-value'] \
    .map(s => document.querySelector(`[data-testid=aside-changes] [data-testid=change-${s.replace(' ', '] ')}`)?.innerText.trim() || '')";

/// Those words in English and in Arabic: no key made into a title, no list as it is stored, no `true`.
const ENGLISH_WORDS: [&str; 5] = ["URL", "Events", "Enabled", "Created, Updated, Deleted", "Yes"];
const ARABIC_WORDS: [&str; 5] = ["عنوان URL", "الأحداث", "مفعّل", "أُنشئ, تم التحديث, محذوف", "نعم"];

/// How far the title and the close button of the panel stand from the edges of what is under them, in px (issue #1740).
const HEAD_OFF: &str = "(() => { const q = s => document.querySelector('[data-testid=app-aside] ' + s), r = e => e.getBoundingClientRect(), body = q('.aside-body'), css = getComputedStyle(body); \
    const left = r(body).left + parseFloat(css.paddingLeft), right = r(body).left + body.clientWidth - parseFloat(css.paddingRight); \
    const [title, close] = [r(q('.aside-title')), r(q('[data-testid=aside-close]'))], rtl = document.documentElement.dir === 'rtl'; \
    return rtl ? Math.max(Math.abs(title.right - right), Math.abs(close.left - left)) : Math.max(Math.abs(title.left - left), Math.abs(close.right - right)); })()";

/// The head of the panel keeps the gutter of its body, beside the list and as a sheet on a phone.
async fn head_keeps_the_gutter(a: &Admin) -> Result<(), String> {
    for (w, h) in [(390, 844), (1280, 800)] {
        a.resize(w, h).await?;
        a.settled().await?;
        let off: f64 = a.eval(HEAD_OFF).await?;
        if off > 1.0 {
            return Err(format!("the title or the close button of the panel is {off:.0} px off the edge of what is under it at {w} px"));
        }
    }
    Ok(())
}

/// Open the log and the panel of the new webhook's entry, whose Collection cell has to say `name` and whose changes have to say `words`.
async fn open_entry(a: &Admin, name: &str, words: [&str; 5]) -> Result<(), String> {
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let (id, said): (String, String) = a.eval(MADE).await?;
    if said != name {
        return Err(format!("the activity entry of the new webhook calls its collection \"{said}\", not \"{name}\""));
    }
    let keys: u32 = a.eval("[...document.querySelectorAll('[data-testid=activity-row] [id$=\"-c-item\"]')].filter(c => c.innerText.trim() === 'project').length").await?;
    if keys > 0 {
        return Err(format!("{keys} entries of the settings call their item by its key, \"project\""));
    }
    shoot(a, "activity-webhook-list").await?;
    a.click(&format!("[data-testid=activity-row][data-id=\"{id}\"] [data-testid=row-preview]")).await?;
    a.wait("[data-testid=aside-selection]").await?;
    a.settled().await?;
    let said: Vec<String> = a.eval(SAID).await?;
    if said != words {
        return Err(format!("the panel says {said:?} of the new webhook, not {words:?}"));
    }
    head_keeps_the_gutter(a).await?;
    shoot(a, "activity-webhook-panel").await
}

/// The page at both widths, when the run asks for pictures; the name of each says the language.
async fn shoot(a: &Admin, name: &str) -> Result<(), String> {
    let language: String = a.eval("document.documentElement.lang").await?;
    for (w, h) in [(1440, 900), (390, 844)] {
        if let Some(file) = crate::env::review_shot(&format!("{name}-{language}-{w}")) {
            a.resize(w, h).await?;
            a.mouse_away().await?;
            a.settled().await?;
            a.screenshot(&file).await?;
        }
    }
    a.resize(1280, 800).await
}

/// In Arabic, in a browser of its own so that the main one stays in English.
async fn in_arabic(base: &str) -> Result<(), String> {
    let a = Admin::open_in_language(base, 1280, 800, "ar").await?;
    let done = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        open_entry(&a, ARABIC, ARABIC_WORDS).await
    }
    .await;
    a.close().await;
    done
}

/// The entry of the webhook `id`, which was made just now, names its collection and leads to its page.
pub(super) async fn names_and_opens(a: &Admin, base: &str, id: &str) -> Result<(), String> {
    open_entry(a, "Webhooks", ENGLISH_WORDS).await?;
    let button = a.text("[data-testid=aside-open]").await?;
    if button.trim() != "Open webhook" {
        return Err(format!("the button of the entry says \"{button}\", not \"Open webhook\""));
    }
    a.click("[data-testid=aside-open]").await?;
    a.wait_until("the page of the webhook", &format!("location.pathname === '/admin/webhooks/{id}'")).await?;
    a.wait("[data-testid=webhook-test]").await?;
    in_arabic(base).await
}
