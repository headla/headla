//! What the pages of people do when the roles cannot be read although the person may read them (issue #1802), for the step `role-choices`
//! (`role_choices.rs`), which has the administrator and the people for it but no room for these checks.
//!
//! The list of people, the page of a person and the new-person form say so under their heading, with a button that reads the roles again: the
//! list leaves the roles and the selection out, also one made before, and no form opens. A form that is open already stays, with what was
//! typed in it. On a phone the description under the heading uses the whole width. Pictures go to `shots/review-1802/`.

use super::manager_kit as kit;
use crate::driver::Admin;

/// The error of a page whose roles could not be read.
const ALERT: &str = "main [data-testid=error-alert]";

/// A page of people as it is while the roles cannot be read: what is clicked to open it, its heading, what must not be there, and what must be there
/// once the roles are read again.
struct Unread {
    picture: &'static str,
    entry: &'static str,
    heading: &'static str,
    never: &'static str,
    back: &'static str,
}

const UNREAD: [Unread; 3] = [
    Unread {
        picture: "users",
        entry: "[data-testid=nav-users]",
        heading: "Users",
        never: "main .role-chip, main [data-testid=user-row] [role=checkbox], main [data-testid=user-row] input",
        back: "[data-testid=user-row]:has(.dt-check) .role-chip",
    },
    Unread { picture: "person", entry: "[data-testid=user-row]", heading: "", never: NO_FORM, back: "[data-testid=tab-roles]" },
    Unread { picture: "new-person", entry: "[data-testid=new-user]", heading: "New user", never: NO_FORM, back: "[data-testid=user-roles] [role=checkbox]" },
];

/// The parts of the form of a person.
const NO_FORM: &str = "[data-testid=user-save], [data-testid=user-email], [data-testid=tab-roles]";

/// Open `page` while every read of the roles fails: under its heading it says what could not be read and why, and nothing of `never` is there.
/// Once the roles are answered again, "Try again" draws the page as ever.
async fn told(a: &Admin, page: &Unread) -> Result<(), String> {
    a.fail_reads("/roles?").await?;
    a.click_ready(page.entry).await?;
    a.wait(ALERT).await?;
    a.settled().await?;
    let (head, said, left) = (a.text("main h1").await?, a.text(ALERT).await?, a.count(page.never).await);
    let named = !head.is_empty() && head.contains(page.heading);
    if left > 0 || !named || !said.contains("The roles could not be read") || !said.contains("The server is busy.") {
        return Err(format!("{}: under the heading {head:?} the page says {said:?} beside {left} of {}", page.picture, page.never));
    }
    if page.picture == "users" && a.count("[data-testid=user-row]").await == 0 {
        return Err("the list of people is gone with the roles".into());
    }
    full_width(a, page.picture).await?;
    kit::pictured(a, (1802, page.picture)).await?;
    read_again(a, page.back).await.map_err(|e| format!("{}: {e}", page.picture))
}

/// The roles are answered again: "Try again" brings `back`, and the error is gone.
async fn read_again(a: &Admin, back: &str) -> Result<(), String> {
    a.answer_long_lists().await?;
    a.click_ready("[data-testid=roles-unread-retry]").await?;
    a.wait(back).await?;
    a.wait_until("the error gone once the roles are read again", &format!("!document.querySelector({ALERT:?})")).await
}

/// On a phone the description under the heading reaches the right edge of the head: its box ends there, and no line ends while the next word
/// still fits on it. Returns what is wrong.
const EARLY: &str = "(() => { const head = document.querySelector('main .page-head'), s = head.querySelector('.subtitle'), end = head.getBoundingClientRect().right; \
    if (Math.abs(s.getBoundingClientRect().right - end) > 1) return 'its box ends ' + Math.round(end - s.getBoundingClientRect().right) + ' px before the edge'; \
    const words = [], walk = document.createTreeWalker(s, NodeFilter.SHOW_TEXT); \
    while (walk.nextNode()) for (const m of walk.currentNode.data.matchAll(/\\S+/g)) { const r = document.createRange(); r.setStart(walk.currentNode, m.index); r.setEnd(walk.currentNode, m.index + m[0].length); words.push([m[0], r.getBoundingClientRect()]); } \
    const early = words.findIndex(([, r], i) => i && r.top > words[i - 1][1].bottom - 2 && end - words[i - 1][1].right > r.width + 6); \
    return early < 0 ? '' : 'a line ends ' + Math.round(end - words[early - 1][1].right) + ' px before the edge although \"' + words[early][0] + '\" fits on it'; })()";

async fn full_width(a: &Admin, page: &str) -> Result<(), String> {
    kit::sized(a, 390, 844).await?;
    let early: String = a.eval(EARLY).await?;
    kit::sized(a, 1440, 900).await?;
    match early.is_empty() {
        true => Ok(()),
        false => Err(format!("{page} at 390 px: the description of the page: {early}")),
    }
}

/// People ticked before the roles could not be read are not selected any more: no number of selected people and no Delete, also once the
/// roles are read again.
async fn nobody_stays_selected(a: &Admin) -> Result<(), String> {
    a.goto("/admin/users").await?;
    a.click_ready("[data-testid=user-row] [data-testid=select-row]").await?;
    a.wait("[data-testid=bulk-bar] [data-testid=bulk-delete]").await?;
    a.fail_reads("/roles?").await?;
    a.click_ready("[data-testid=sort-email]").await?;
    a.wait(ALERT).await?;
    a.settled().await?;
    let gone = |left: usize, at: &str| if left == 0 { Ok(()) } else { Err(format!("a person ticked before stays selected {at}")) };
    gone(a.count("[data-testid=bulk-bar], [data-testid=bulk-delete]").await, "while the roles cannot be read")?;
    read_again(a, "[data-testid=user-row] [data-testid=select-row]").await?;
    a.settled().await?;
    gone(a.count("[data-testid=bulk-bar], [data-testid=user-row] [aria-checked=true]").await, "once the roles are read again")
}

/// A form that is open when the roles cannot be read keeps what was typed: a device of the person `user` is signed out while a name is typed
/// but not saved, the read after it fails, and the form is still there with that name, the error above it and the boxes of the roles.
async fn draft_stays(a: &Admin, user: &str) -> Result<(), String> {
    const TYPED: &str = "Typed, not saved";
    const NAME: &str = "document.querySelector('[data-testid=user-first-name]')?.value || ''";
    a.goto(&format!("/admin/users/{user}")).await?;
    a.wait("[data-testid=user-first-name]").await?;
    a.set_value("[data-testid=user-first-name]", TYPED).await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.wait("[data-testid=session-row]").await?;
    a.fail_reads("/roles?").await?;
    a.click_ready("[data-testid^=session-signout-]").await?;
    a.wait(ALERT).await?;
    a.settled().await?;
    let said = a.text(ALERT).await?;
    if a.count("[data-testid=user-save]").await != 1 || !said.contains("Nothing you typed is lost.") {
        return Err(format!("the open form of a person is gone when the roles cannot be read again; the page says {said:?}"));
    }
    a.click_ready("[data-testid=tab-roles]").await?;
    a.wait("[data-testid=user-roles] [role=checkbox]").await?;
    a.click_ready("[data-testid=tab-profile]").await?;
    a.wait("[data-testid=user-first-name]").await?;
    let kept: String = a.eval(NAME).await?;
    // The message that the device is signed out would cover the head in the picture.
    a.click_ready(".notification-close").await?;
    kit::pictured(a, (1802, "person-open")).await?;
    read_again(a, "[data-testid=user-save]").await?;
    a.settled().await?;
    let after: String = a.eval(NAME).await?;
    if kept != TYPED || after != TYPED {
        return Err(format!("the name typed before the roles could not be read again is {kept:?}, and {after:?} once they are read"));
    }
    Ok(())
}

/// Roles that cannot be read are an error for a person who may read them, on each page of people; what was typed before (on the page of
/// `user`, who is signed in somewhere) stays, and what was selected does not.
pub(super) async fn told_and_kept(a: &Admin, user: &str) -> Result<(), String> {
    for page in &UNREAD {
        let from = if page.picture == "users" { "/admin/activity" } else { "/admin/users" };
        a.goto(from).await?;
        told(a, page).await?;
    }
    nobody_stays_selected(a).await?;
    draft_stays(a, user).await
}
