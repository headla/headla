//! The owner picker of the Access side panel (issue #245): "Only their own" on a collection whose owner is a link to another
//! collection offers the fields that can hold a person, the link's user among them; the question says so under the choice, a
//! missing owner is marked as missing and holds Done, and the chosen owner is said in the sentence. Pictures are taken at 1440 px and
//! 390 px (`shots/review-245/` at the root of the repository).

use super::roles_keys::stored;
use crate::driver::Admin;
use crate::target::Target;

/// Issue #245: `articles` links its author to `authors`, whose `user_id` links to the signed-in person. "Only their own" offers the
/// fields that can hold a person as a picker "Who owns an item?"; with none chosen the choice is marked as missing and Done waits,
/// and the step then picks "Author's User" and reads the sentence that names it.
pub(super) async fn owner_question(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=panel-items-own]").await?;
    a.wait("[data-testid=panel-items-owner]").await?;
    let missing: serde_json::Value = a.eval(OWNER_FACTS).await?;
    if !missing["label"].as_str().unwrap_or_default().contains("Who owns an item?")
        || missing["req"] != true
        || !missing["help"].as_str().unwrap_or_default().contains("Only fields that hold a person can say who owns an item")
    {
        return Err(format!("the question {missing}"));
    }
    if missing["note"] != "Choose the field that holds the owner." || missing["missing"] != true || missing["done"] != "true" {
        return Err(format!("the missing owner is not marked {missing}"));
    }
    if missing["under"] != true || missing["edge"] != true {
        return Err(format!("the picker is not under \"Only their own\" at its edge {missing}"));
    }
    // The root `shots/review-245`, made without blocking the runtime, whatever the folder of the run (issue #432).
    let dir = crate::shots::review_dir(245).await?;
    shoot(a, &dir, "owner-rule-missing").await?;
    // Open the list, read what it offers, and pick the link's user.
    a.click("[data-testid=panel-items-owner]").await?;
    a.wait(".popover [role=option][data-value=\"author.user_id\"]").await?;
    let offered: Vec<String> = a.eval(OPTION_LABELS).await?;
    // Issue #432: plain text (title, slug, body, the author's name) never holds the signed-in person, so it is not offered.
    let never = ["Status", "Views", "Title", "Slug", "Body", "Author's Name", "ID", "Author's ID"];
    if !offered.iter().any(|o| o == "Author's User") || offered.iter().any(|o| never.contains(&o.as_str())) {
        return Err(format!("the picker offers {offered:?}"));
    }
    a.click(".popover [role=option][data-value=\"author.user_id\"]").await?;
    a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    a.wait_until("the sentence to name the owner", "document.querySelector('[data-testid=panel-summary]').innerText.includes(\"where author's user is the signed-in person\")").await?;
    let chosen: serde_json::Value = a.eval(OWNER_FACTS).await?;
    if chosen["missing"] != false || chosen["done"] != "false" {
        return Err(format!("the chosen owner still marks missing {chosen}"));
    }
    shoot(a, &dir, "owner-rule").await?;
    a.resize(1280, 800).await?;
    a.click("[data-testid=panel-items-all]").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=panel-items-all]').focus(), true)").await?;
    Ok("\"Only their own\" on articles (its author links to authors) offers a picker \"Who owns an item?\" with the fields that can hold a person (\"Author's User\" among them, no status, number, text or id); a missing owner is marked, Done waits, and the chosen owner is named in the sentence; pictures at 1440 px and 390 px".into())
}

/// Issues #1288 and #1343: the value box offers "the signed-in person" on the title (text) and not on the author (a link to number
/// keys). A row that keeps the person while its field changes to the author says in words beside it that the author cannot hold a
/// person and names "Author's User"; Done is refused with the same words (no server message), and the role gets no access at all:
/// neither the rule nor a grant without it. The pictures show the note at 1440 px and 390 px.
pub(super) async fn person_on_number_keys(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    let offers = "[...document.querySelectorAll('[role=option]')].filter(o => o.innerText.includes('signed-in person')).length";
    // A click on the title of the question closes the list of the value box that is still open from the step before.
    a.click("[data-testid=access-panel] .panel-q-title").await?;
    let mut counts = vec![];
    // A new row for each field, so that no text typed for the one is left in the box of the other.
    for field in ["author", "title"] {
        // Script clicks: a real one would only close the open list of a value box.
        a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule-add]').click(), true)").await?;
        a.wait("[data-testid=panel-items-rule-value-2]").await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule-field-2]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        a.choose("[data-testid=panel-items-rule-field-2]", field).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule-value-2]').focus(), true)").await?;
        a.insert_text("the").await?;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        counts.push(a.eval::<u32>(offers).await?);
        a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule-remove-2]').click(), true)").await?;
        a.wait_until("the scratch row gone", "!document.querySelector('[data-testid=panel-items-rule-value-2]')").await?;
    }
    if counts != [0, 1] {
        return Err(format!("the value box offers the signed-in person {counts:?} times on the author and on the title, not [0, 1]"));
    }
    a.choose("[data-testid=panel-items-rule-field-1]", "author").await?;
    a.wait("[data-testid=panel-items-rule-misfit-1]").await?;
    let note: String = a.text("[data-testid=panel-items-rule-misfit-1]").await?;
    let words = "Author cannot hold a person. Use Author's User.";
    if note != words {
        return Err(format!("the note beside the row says {note:?}"));
    }
    let cut: bool = a.eval("(() => { const i = document.querySelector('[data-testid=panel-items-rule-value-1]'); const e = i.matches('input') ? i : i.querySelector('input'); return e.scrollWidth > e.clientWidth; })()").await?;
    if cut {
        return Err("the value box cuts off \"the signed-in person\"".into());
    }
    // With the keyboard: the list of the value box may still be open, and a click would only close it.
    a.tab_to("panel-save", 80).await?;
    a.press("Enter").await?;
    a.wait_until("the refusal in the panel", "document.querySelector('[data-testid=access-panel] [data-testid=error-alert]')?.innerText.includes('cannot hold a person')").await?;
    let said: String = a.text("[data-testid=access-panel] [data-testid=error-alert]").await?;
    if said.contains("auth.uid") || !said.contains(words) {
        return Err(format!("the refusal says {said:?}"));
    }
    let (grant, policy) = stored(t, token, role).await;
    if !grant.is_null() || !policy.is_null() {
        return Err(format!("the refused rule left the grant {grant} and the row policy {policy}"));
    }
    let dir = crate::shots::review_dir(1343).await?;
    shoot(a, &dir, "rule-misfit").await?;
    a.resize(1280, 800).await?;
    a.choose("[data-testid=panel-items-rule-field-1]", "title").await?;
    a.wait_until("the live sentence", "document.querySelector('[data-testid=panel-summary]').innerText.includes('Title is the signed-in person')").await?;
    Ok(format!("the value box offers the signed-in person on the title and not on the author; a row that keeps the person on the author says {words:?}; Done was refused with those words and left no grant and no rule; on the title it is taken"))
}

/// Takes the picture of the panel at 1440 px and at 390 px, with the layout settled.
pub(super) async fn shoot(a: &Admin, dir: &std::path::Path, name: &str) -> Result<(), String> {
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        // A refusal stands at the end of the panel: the picture shows it.
        a.eval::<bool>("(document.querySelector('[data-testid=error-alert]')?.scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        a.screenshot(&dir.join(format!("{name}-{w}x{h}.png"))).await?;
    }
    Ok(())
}

/// The facts of the owner picker the step checks: its question, its help and note, whether it is marked missing, whether it sits under
/// the chosen answer at its edge, and whether Done waits.
const OWNER_FACTS: &str = "(() => { const sel = document.querySelector('[data-testid=panel-items-owner]'); const field = sel.closest('.field');
  const own = document.querySelector('[data-testid=panel-items-own]'); const block = field.closest('.radio-under');
  const note = field.querySelector('.field-note'); const help = field.querySelector(':scope > .description');
  return { label: field.querySelector('.label').innerText, req: !!field.querySelector('.label .req'), help: help ? help.innerText : '',
    note: note ? note.innerText : '', missing: note ? note.classList.contains('is-missing') : false,
    done: document.querySelector('[data-testid=panel-save]').getAttribute('aria-disabled'),
    under: block?.previousElementSibling === own,
    edge: Math.abs(field.getBoundingClientRect().left - own.querySelector('.rd-label').getBoundingClientRect().left) <= 1 }; })()";

/// The words of the options the list offers, in order.
const OPTION_LABELS: &str = "Array.from(document.querySelectorAll('.popover [role=option]')).map(o => o.innerText.trim())";
