//! Issue #889: when renewing the session fails after two-factor sign-in is turned on, the answer carries the recovery codes beside
//! `session: "ended"`, and the admin signs out. The sign-in page then shows those codes (shown only once), so a person who loses
//! their device is not locked out; one of them signs in, and "I have saved them" takes them away.
//!
//! The closest step is `twofactor` (`twofactor.rs`), whose `own_change_flow` turns two-factor sign-in on from the account page and
//! which calls this flow; it is here because that file is at the length limit. The page cannot make the server's renewal fail,
//! so the step rewrites only the `session` member of the real answer to `"ended"` in the page's `fetch`: the codes are the
//! server's own. Pictures at 1440 px and 390 px (light) go to `shots/review-889/`.

use crate::driver::Admin;
use crate::steps::ui::faults::measured;
use headla::libs::services::auth::twofactor::current_code;
use std::path::Path;

/// The page's `fetch`, from now on, answers turning two-factor sign-in on with the real answer whose session ended.
const ENDED_ON_ENABLE: &str = r#"(() => {
  const real = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const answer = await real(input, init);
    const url = typeof input === 'string' ? input : input.url;
    if (!url.endsWith('/auth/2fa/enable') || !answer.ok) return answer;
    window.fetch = real;
    const body = await answer.json();
    if (body.data) body.data.session = 'ended';
    return new Response(JSON.stringify(body), { status: answer.status, headers: answer.headers });
  };
  return true;
})()"#;

/// What the sign-in page measures of the codes: the faults a person would see.
const LOOK: &str = r#"(() => {
  const out = [];
  const box = document.querySelector('[data-testid=kept-codes]');
  if (!box) return ['no recovery codes on the sign-in page'];
  const saved = box.querySelector('[data-testid=kept-codes-saved]');
  const h = saved.getBoundingClientRect().height;
  if (innerWidth <= 480 && h < 44) out.push(`"I have saved them" is ${h} px high, under 44`);
  for (const el of box.querySelectorAll('[data-testid=recovery-code], .alert-title, button')) {
    if (el.scrollWidth > el.clientWidth + 1) out.push(`${el.innerText} is cut off`);
  }
  if (box.getBoundingClientRect().right > innerWidth) out.push('the codes go past the right edge');
  // The codes start at the left edge of the notice's words and their two columns share the whole box.
  const title = box.querySelector('.alert-title').getBoundingClientRect();
  const cells = [...box.querySelectorAll('[data-testid=recovery-code]')].slice(0, 2).map(c => c.getBoundingClientRect());
  if (Math.abs(cells[0].left - title.left) > 1) out.push(`the codes start at ${Math.round(cells[0].left)} px, not ${Math.round(title.left)} px as the notice's words`);
  const codes = box.querySelector('[data-testid=recovery-codes]');
  const inner = codes.getBoundingClientRect().right - codes.clientLeft - parseFloat(getComputedStyle(codes).paddingRight);
  if (Math.abs(cells[0].width - cells[1].width) > 1 || Math.abs(cells[1].right - inner) > 1) out.push('the two columns of codes do not share the box');
  // Copy and Download sit beside "I have saved them", all three buttons one height.
  const row = [...box.querySelectorAll('[data-testid=kept-codes-copy], [data-testid=kept-codes-download], [data-testid=kept-codes-saved]')];
  if (row.length !== 3) out.push(`${row.length} of the 3 buttons for the codes are there`);
  if (new Set(row.map(b => Math.round(b.getBoundingClientRect().height))).size > 1) out.push('the buttons for the codes differ in height');
  // Nothing covers the sign-in form, and on a desktop window the whole column fits.
  const form = document.querySelector('.auth-form').getBoundingClientRect();
  for (const t of document.querySelectorAll('[data-testid^=toast]')) {
    const r = t.getBoundingClientRect();
    if (r.left < form.right && r.right > form.left && r.top < form.bottom && r.bottom > form.top) out.push(`a notification covers the sign-in form: ${t.innerText}`);
  }
  if (innerWidth > 900 && form.bottom > innerHeight) out.push(`the form ends at ${Math.round(form.bottom)} px, under the window (${innerHeight} px)`);
  // The alert, the codes and the button are boxes: their edges line up with the sign-in card under them.
  const card = document.querySelector('[data-testid=login-card]').getBoundingClientRect();
  for (const el of box.children) {
    const r = el.getBoundingClientRect();
    if (Math.abs(r.left - card.left) > 1 || Math.abs(r.right - card.right) > 1)
      out.push(`${el.className} spans ${Math.round(r.left)}-${Math.round(r.right)} px, not ${Math.round(card.left)}-${Math.round(card.right)} px as the card`);
  }
  return out;
})()"#;

/// Turn two-factor sign-in on from the account page (open, signed in as `email`) while the renewal of the session fails; the
/// sign-in page shows the recovery codes, one signs in, and "I have saved them" takes them away.
pub(super) async fn kept_flow(a: &Admin, email: &str) -> Result<String, String> {
    a.click("[data-testid=twofactor-setup]").await?;
    a.wait("[data-testid=twofactor-qr] svg").await?;
    let secret = a
        .text("[data-testid=twofactor-secret]")
        .await
        .map_err(|e| format!("no two-factor secret on the account page: {e}"))?;
    let code = current_code(secret.trim()).await.ok_or("no code for the secret")?;
    a.paste_code("twofactor-code", &code).await?;
    a.eval::<bool>(ENDED_ON_ENABLE).await?;
    a.click("[data-testid=twofactor-enable]").await?;
    a.wait("[data-testid=kept-codes]")
        .await
        .map_err(|e| format!("the sign-in page did not show the recovery codes: {e}"))?;
    // The notice above the codes says it on the page; the message is announced, politely, and not drawn over the form.
    let told = "Two-factor sign-in is on, and you are signed out. Save your recovery codes on this page, then sign in again with a code.";
    a.wait_until(
        "the polite announcement of the sign-out",
        &format!("document.querySelector('[data-testid=live-polite]').innerText.includes({told:?})"),
    )
    .await?;
    let n = a.count("[data-testid=kept-codes] [data-testid=recovery-code]").await;
    if n != 10 {
        return Err(format!("the sign-in page shows {n} recovery codes, not 10"));
    }
    let first = a
        .text("[data-testid=kept-codes] [data-testid=recovery-code]")
        .await
        .map_err(|e| format!("no recovery code on the sign-in page: {e}"))?;
    shoot(a, &crate::shots::review_dir(889).await?).await?;
    a.click("[data-testid=kept-codes-copy]").await?;
    a.wait_until("\"Copied\" said", "document.querySelector('[data-testid=live-polite]').innerText.includes('Copied')")
        .await?;
    a.click("[data-testid=kept-codes-saved]").await?;
    if a.count("[data-testid=kept-codes]").await != 0 {
        return Err("\"I have saved them\" left the recovery codes on the sign-in page".into());
    }
    super::twofactor::sign_in_with(a, email, first.trim())
        .await
        .map_err(|e| format!("a recovery code from the sign-in page did not sign in: {e}"))?;
    Ok("when renewing the session failed after turning two-factor sign-in on, the sign-in page showed the 10 recovery codes of the answer; one of them signed in, and \"I have saved them\" took them away".into())
}

/// Measure the codes and take their picture, light, at 1440 px and 390 px.
async fn shoot(a: &Admin, dir: &Path) -> Result<(), String> {
    let was: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
    measured::light_shots(a, dir, "sign-in-kept-codes", LOOK).await?;
    let back = |i: usize, or: u32| was.get(i).copied().unwrap_or(or);
    a.resize(back(0, 1280), back(1, 800)).await
}
