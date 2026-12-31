//! Issue #262: the pages the hands-on audit found. A new API token has a Copy button for its secret and for its example, and the list behind
//! the dialog shows the token before the dialog closes. An address that is no page, an item that is not there and a collection that is not
//! there each show a not-found page with a way back, not a red line. The Activity names the person, the API token and the collection, never
//! a bare id. The closest test is `tokens` in `auth/tokens.rs` (it makes and revokes a token); this step runs the same flow with the copy and
//! the list, then looks at the Activity and the missing pages. It runs after `tokens`, so the one token it leaves behind does not change that
//! step's revoke, and it revokes its own token at the end. It also checks that the new token's dates say "Never" and that the breadcrumb
//! separator reaches 4.5:1 in both themes (issue #262, the review of the admin pages).

use crate::driver::Admin;
use crate::target::{Request, Target};

// The step this file defines: it carries its own `run` and runs in the browser after the steps that revoke tokens of their own.
crate::steps::auto_step!("pages-262", 400, |c, r| {
    let Some(a) = c.admin else {
        return r.record("pages-262", false, "needs the browser");
    };
    match checked(a, c.target).await {
        Ok(detail) => r.record("pages-262", true, detail),
        Err(e) => r.record("pages-262", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The name of the token this step makes; the Activity shows it.
const NAME: &str = "Copy check";

/// The role that the token gets (the same as the token step, which makes a read-only one).
const ROLE: &str = headla::libs::core::AUTHENTICATED_ROLE;

/// True when the shared announcer says "Copied" (the Copy button of any copy says it).
const COPIED: &str = "(document.querySelector('[data-testid=live-polite]')?.innerText || '').includes('Copied')";

/// True when the page has no words of a failure on it.
const NO_FAILURE: &str = "!/went wrong/i.test(document.body.innerText)";

/// Make the token on the tokens page; the list shows it while the dialog is still open, and its secret has a Copy button that says "Copied".
async fn make_and_copy(a: &Admin) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-tokens").await?;
    a.wait("[data-testid=tokens-table]").await?;
    a.click("[data-testid=new-token]").await?;
    a.wait("[data-testid=token-modal]").await?;
    // The expiry field says what it is ("Expires"), not a "Last day" that a reader has to decode.
    let expiry: bool = a
        .eval("(() => { const m = document.querySelector('[data-testid=token-modal]')?.innerText || ''; return m.includes('Expires') && !m.includes('Last day'); })()")
        .await?;
    if !expiry {
        return Err("the expiry field of the token dialog is not labelled Expires".into());
    }
    // The expiry is the admin's date control: a text box with a grey hint, an outline calendar button, and no browser date box.
    let date_control: bool = a
        .eval("(() => { const i = document.querySelector('[data-testid=token-expires]'); return !!i && i.type === 'text' && i.placeholder === 'No end date' && !!document.querySelector('[data-testid=token-expires-open] svg'); })()")
        .await?;
    if !date_control {
        return Err("the expiry field is not the admin's date control with the hint No end date and a calendar button".into());
    }
    a.type_into("[data-testid=token-name]", NAME).await?;
    a.choose("[data-testid=token-role]", ROLE).await?;
    a.click("[data-testid=token-create]").await?;
    a.wait("[data-testid=new-token-secret]").await?;
    a.wait_until(
        "the new token in the list behind the dialog",
        &format!("(document.querySelector('[data-testid=token-row]')?.innerText || '').includes('{NAME}')"),
    )
    .await?;
    // The new token has never been used and does not expire: both cells say "Never" in the language of the admin, not the raw word.
    let never: bool = a
        .eval("(document.querySelector('[data-testid=token-row]')?.innerText || '').includes('Never')")
        .await?;
    if !never {
        return Err("the new token's row does not say Never for the dates it has not got".into());
    }
    a.click("[data-testid=token-copy-secret]").await?;
    a.wait_until("the Copied message for the secret", COPIED).await?;
    // The Copy button put the secret the list shows on the clipboard (the driver keeps what was copied in `window.__copied`).
    let copied: String = a.eval("window.__copied || ''").await?;
    if !copied.starts_with("hla_") || copied.len() < 20 {
        return Err(format!("the Copy button put {copied:?} on the clipboard, not the secret of the token"));
    }
    // The example is a command in a box that wraps: no part of it is cut off, and it has a Copy button of its own.
    let example: bool = a
        .eval("(() => { const e = document.querySelector('[data-testid=token-example]'); return !!e && e.scrollWidth <= e.clientWidth + 1 && getComputedStyle(e).whiteSpace === 'pre-wrap' && !!document.querySelector('[data-testid=token-copy-example]'); })()")
        .await?;
    if !example {
        return Err("the example of the new token is cut off or has no Copy button".into());
    }
    a.click("[data-testid=token-copy-example]").await?;
    a.wait_until("the Copied message for the example", COPIED).await?;
    a.click("[data-testid=token-done]").await?;
    a.wait_until("the new token in the list", &format!("(document.querySelector('[data-testid=token-row]')?.innerText || '').includes('{NAME}')")).await
}

/// The Activity names the token and its collection, and no row shows a bare id (a long code with dashes).
async fn activity_names(a: &Admin) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let rows: String = a
        .eval("[...document.querySelectorAll('[data-testid=activity-row]')].slice(0, 10).map(r => r.innerText).join('\\n')")
        .await?;
    if !rows.contains(NAME) || !rows.contains("API tokens") {
        return Err(format!("the Activity does not name the token and its collection: {rows}"));
    }
    if has_id_shape(&rows) {
        return Err(format!("the Activity shows an id: {rows}"));
    }
    // The row's button that opens the quick look is a bordered icon button, as the other row buttons of the admin are.
    let bordered: bool = a
        .eval("(() => { const b = document.querySelector('[data-testid=activity-row] [data-testid=row-preview]'); return !!b && b.classList.contains('btn-default') && parseFloat(getComputedStyle(b).borderTopWidth) > 0; })()")
        .await?;
    if !bordered {
        return Err("the row button of the Activity has no border: it does not look like a button".into());
    }
    let spare: f64 = a.eval(ACTION_SPARE).await?;
    if spare > 40.0 {
        return Err(format!("the Action column is {spare:.0} px wider than its chips, not 40 px or less"));
    }
    Ok(())
}

/// The width of the Action column less the widest chip in it, in pixels: the column is as wide as its chips (issue #262).
const ACTION_SPARE: &str = r#"(() => {
  const heads = [...document.querySelectorAll('.dt-head-row [role=columnheader]')];
  const i = heads.findIndex((h) => h.querySelector('.dt-label')?.innerText.trim() === 'Action');
  if (i < 0) return 999;
  let chip = 0;
  document.querySelectorAll('[role=row]:not(.dt-head-row)').forEach((r) => {
    const c = r.querySelectorAll('[role=gridcell]')[i];
    if (c) chip = Math.max(chip, (c.firstElementChild || c).getBoundingClientRect().width);
  });
  return heads[i].getBoundingClientRect().width - chip;
})()"#;

/// True when the text has a code of the shape of an id: eight hex digits, a dash, four hex digits, a dash, four hex digits.
fn has_id_shape(text: &str) -> bool {
    let b = text.as_bytes();
    b.windows(13).any(|w| {
        w[..8].iter().all(u8::is_ascii_hexdigit) && w[8] == b'-' && w[9..13].iter().all(u8::is_ascii_hexdigit)
    })
}

/// A missing page, a missing item and a missing collection each show their own page with a way back.
async fn missing_pages(a: &Admin) -> Result<(), String> {
    let cases = [
        ("/admin/nowhere", "Page not found"),
        ("/admin/content/articles/999999", "This item is not there"),
        ("/admin/content/no_such_collection", "This collection is not there"),
    ];
    for (path, title) in cases {
        a.goto(path).await?;
        a.wait("[data-testid=not-found]").await?;
        let shown = a.text("[data-testid=not-found]").await?;
        if !shown.contains(title) {
            return Err(format!("{path} shows \"{shown}\", not \"{title}\""));
        }
        if !a.eval::<bool>(NO_FAILURE).await? {
            return Err(format!("{path} shows a red failure line"));
        }
        // The heading is the colour of the page text, as a page title is, not the muted grey of an empty state.
        let heading: bool = a
            .eval("(() => { const h = document.querySelector('[data-testid=not-found] h2'); return !!h && getComputedStyle(h).color === getComputedStyle(document.body).color; })()")
            .await?;
        if !heading {
            return Err(format!("the heading of {path} is not the colour of a page title"));
        }
    }
    a.goto("/admin/nowhere").await?;
    a.wait("[data-testid=not-found-back]").await?;
    a.click("[data-testid=not-found-back]").await?;
    a.wait_until("the start page", "!document.querySelector('[data-testid=not-found]')").await
}

/// Revoke every token named `NAME`, through the API, so the list is as it was (a run that failed earlier leaves one behind, and a step
/// that finds only the first would leave the rest; issue #438). It is an error when there is none: the step made one.
async fn revoke_own(t: &Target) -> Result<(), String> {
    let admin = t.admin_token().await?;
    let list = t.call(Request::new("GET", "/tokens").token(Some(&admin))).await;
    let ids: Vec<String> = list
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["name"].as_str() == Some(NAME))
        .filter_map(|x| x["id"].as_str().map(String::from))
        .collect();
    if ids.is_empty() {
        return Err("the token of the check is not in the list".into());
    }
    for id in ids {
        let gone = t
            .call(Request::new("DELETE", &format!("/tokens/{id}")).token(Some(&admin)))
            .await;
        if gone.status >= 300 {
            return Err(format!("the token of the check was not revoked: {}", gone.status));
        }
    }
    Ok(())
}

/// The contrast ratio of the first breadcrumb separator against the page (0 when there is none). The colours are read from the computed
/// style, as `rgb(r, g, b)` text; the luminance follows WCAG 2.x.
const SEPARATOR_RATIO: &str = r#"(() => {
  const sep = document.querySelector('[data-testid=breadcrumbs] .sep');
  if (!sep) return 0;
  const lum = (css) => {
    const v = (css.match(/[\d.]+/g) || []).slice(0, 3).map((x) => {
      const c = Number(x) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
  };
  const a = lum(getComputedStyle(sep).color);
  const b = lum(getComputedStyle(document.body).backgroundColor);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
})()"#;

/// The contrast ratio of the separator of a breadcrumb against the page, measured in the theme `theme` ("light" or "dark").
/// The separator is text, so it needs 4.5:1 (WCAG 1.4.3). The theme is set on the root for the measure; the caller puts it back.
async fn separator_contrast(a: &Admin, theme: &str) -> Result<f64, String> {
    a.eval::<bool>(&format!("(document.documentElement.dataset.theme = '{theme}', true)")).await?;
    a.eval::<f64>(SEPARATOR_RATIO).await
}

/// The separators of the breadcrumbs of a page with two steps reach 4.5:1 against the page in the light and the dark theme.
async fn breadcrumb_contrast(a: &Admin) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=breadcrumbs] .sep").await?;
    // The theme the page had is put back after the two measures, so the steps after this one see the same theme.
    let before: String = a.eval("document.documentElement.getAttribute('data-theme') || ''").await?;
    let light = separator_contrast(a, "light").await?;
    let dark = separator_contrast(a, "dark").await?;
    let restore = format!("((before) => {{ if (before) {{ document.documentElement.setAttribute('data-theme', before); }} else {{ document.documentElement.removeAttribute('data-theme'); }} return true; }})({before:?})");
    a.eval::<bool>(&restore).await?;
    if light < 4.5 || dark < 4.5 {
        return Err(format!("the breadcrumb separator is {light:.2}:1 in light and {dark:.2}:1 in dark, not 4.5:1 or more"));
    }
    Ok(())
}

/// The steps of the check, in order; the first that fails stops the run.
async fn run_steps(a: &Admin) -> Result<(), String> {
    make_and_copy(a).await?;
    activity_names(a).await?;
    missing_pages(a).await?;
    breadcrumb_contrast(a).await
}

/// Run the steps, then always revoke the token they made, then answer with the first error (issue #438).
async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let run = run_steps(a).await;
    let revoked = revoke_own(t).await;
    run?;
    revoked?;
    Ok("the new token's secret and example each have a Copy button that says Copied, and the list shows the token before the dialog closes; the Activity names the token and the API tokens collection and shows no id; an unknown address, a missing item and a missing collection each show a not-found page with a way back, and none shows a red failure line; the new token's dates say Never; the breadcrumb separator is 4.5:1 or more in the light and the dark theme".into())
}
