//! What stays of a role's "Allowed addresses" while its tab is left and its save runs, and the refusals of a whole list (issue #1517; a
//! helper of the step `role-addresses-page`, with no step of its own): unsaved networks are there after a look at another tab; the list is
//! closed while its save runs, the save goes on when the tab is left, and the sent list stays shown until the role is read again; a list of
//! more than 100 networks, and one on the owner's own role that would lock them out, are refused with the server's reason.
//!
//! The closest place is `role_addresses_page.rs`; it would pass its size limit with these.

use super::role_addresses_page::{add, api_list, open, read, saved, INPUT};
use crate::driver::Admin;
use crate::target::Target;
use headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;
use serde_json::json;

const SAVE: &str = "[data-testid=role-addresses-save]";
const CANCEL: &str = "[data-testid=role-addresses-cancel]";
const ERROR: &str = "[data-testid=role-addresses-error]";
/// The two networks the role `id` has when these proofs begin, and has again when they end.
const TWO: &str = "203.0.113.0/24|198.51.100.7/32";

pub(super) async fn proofs(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    let tab = tab_left(a).await?;
    let save = save_left(a, t, token, id).await?;
    let many = too_many(a, t, token, id).await?;
    let own = own_role(a, t, token).await?;
    open(a, id).await?;
    Ok(format!("{tab}; {save}; {many}; {own}"))
}

/// Look at the Members tab.
async fn leave(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=tab-members]").await?;
    a.wait_until("the other tab", "!document.querySelector('[data-testid=role-addresses]')").await
}

async fn come_back(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=tab-two-factor]").await?;
    a.wait("[data-testid=role-addresses]").await
}

/// The chips are `wanted`, or an error that says `when`.
async fn chips_are(a: &Admin, wanted: &str, when: &str) -> Result<(), String> {
    let [chips, ..] = read(a).await?;
    if chips != wanted {
        return Err(format!("{when} the list reads {chips:?}, not {wanted:?}"));
    }
    Ok(())
}

/// An unsaved network is still there, and can be saved, after a look at another tab; Cancel takes it away.
async fn tab_left(a: &Admin) -> Result<String, String> {
    add(a, "192.0.2.9/24").await?;
    leave(a).await?;
    come_back(a).await?;
    chips_are(a, &format!("{TWO}|192.0.2.9/24"), "after a look at another tab").await?;
    a.wait(&format!("{SAVE}:not(:disabled)")).await?;
    a.click(CANCEL).await?;
    chips_are(a, TWO, "after Cancel").await?;
    Ok("an unsaved network stayed while another tab was looked at".into())
}

/// The save is held on its way: the list is closed, also after a look at another tab. Then the read of the roles after it is held: the
/// sent list is still shown, and closed. At last the role's own list is there, in its normal form.
async fn save_left(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    let sent = format!("{TWO}|192.0.2.9/24");
    add(a, "192.0.2.9/24").await?;
    let mut save = a.hold(&format!("/roles/{id}")).await?;
    a.click(SAVE).await?;
    if !a.one_held(&mut save).await {
        return Err("Save sent nothing".into());
    }
    closed(a, &sent, "while the save runs").await?;
    leave(a).await?;
    come_back(a).await?;
    closed(a, &sent, "while the save runs, after a look at another tab").await?;
    leave(a).await?;
    a.let_go(save).await;
    let all = json!(["203.0.113.0/24", "198.51.100.7/32", "192.0.2.0/24"]);
    come_back(a).await?;
    saved(a, &format!("{TWO}|192.0.2.0/24")).await?;
    let api = api_list(t, token, id).await?;
    if api != all {
        return Err(format!("the save of a tab that was left gave {api}"));
    }
    // Taken out again, with the read of the roles held after the save.
    a.click("[data-testid=role-addresses-input-remove-2]").await?;
    add(a, "192.0.2.77/24").await?;
    let mut read_again = a.hold("/permissions").await?;
    a.click(SAVE).await?;
    if !a.one_held(&mut read_again).await {
        return Err("the roles were not read again after the save".into());
    }
    closed(a, &format!("{TWO}|192.0.2.77/24"), "before the role is read again").await?;
    a.let_go(read_again).await;
    saved(a, &format!("{TWO}|192.0.2.0/24")).await?;
    a.click("[data-testid=role-addresses-input-remove-2]").await?;
    a.click(SAVE).await?;
    saved(a, TWO).await?;
    Ok("a save went on when its tab was left, and the sent list stayed shown and closed until the role was read again".into())
}

/// The list shows `chips`, and nothing in the block can be changed or pressed.
async fn closed(a: &Admin, chips: &str, when: &str) -> Result<(), String> {
    const ON: &str = "[...document.querySelectorAll('[data-testid=role-addresses] :is(input, button)')].filter(e => !e.disabled).length";
    a.wait(&format!("{SAVE}[aria-busy=true]")).await.map_err(|e| format!("{when} Save is not busy: {e}"))?;
    chips_are(a, chips, when).await?;
    let on: u32 = a.eval(ON).await?;
    if on > 0 {
        return Err(format!("{when} {on} controls of the list can be used"));
    }
    Ok(())
}

/// Press Save, read the reason under the input, and take the change back with Cancel. The API still has `stored`.
async fn refused(a: &Admin, t: &Target, token: &str, id: &str, stored: serde_json::Value) -> Result<String, String> {
    a.click(SAVE).await?;
    a.wait(ERROR).await?;
    let said = a.text(ERROR).await?;
    let api = api_list(t, token, id).await?;
    if api != stored {
        return Err(format!("a refused list ({said}) left {api}"));
    }
    a.click(CANCEL).await?;
    a.wait_until("the reason to go", &format!("!document.querySelector('{ERROR}')")).await?;
    Ok(said)
}

/// A pasted list of 101 networks: none is dropped silently, and the server says how many a list may have.
async fn too_many(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    let networks: Vec<String> = (0..101).map(|n| format!("10.0.{n}.0/24")).collect();
    a.click(INPUT).await?;
    a.insert_text(&networks.join(", ")).await?;
    a.wait_until("the pasted chips", "document.querySelectorAll('[data-testid=role-addresses] .chip').length === 103").await?;
    let said = refused(a, t, token, id, json!(["203.0.113.0/24", "198.51.100.7/32"])).await?;
    if said != "An address list has at most 100 entries." {
        return Err(format!("a list of 103 networks is refused with {said:?}"));
    }
    chips_are(a, TWO, "after Cancel").await?;
    Ok("a pasted list of 101 networks was refused with the limit".into())
}

/// The owner holds the Administrator role: a list on it without their own address is refused, and the role stays open to them.
async fn own_role(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    open(a, ADMINISTRATOR_ROLE_ID).await?;
    add(a, "198.51.100.0/24").await?;
    let said = refused(a, t, token, ADMINISTRATOR_ROLE_ID, json!([])).await?;
    if !said.contains("would lock yourself out") {
        return Err(format!("a list that locks the owner out is refused with {said:?}"));
    }
    Ok("the owner could not lock themselves out of their own role".into())
}
