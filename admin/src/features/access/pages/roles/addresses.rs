//! "Allowed addresses" of a role (issue #1370), a block of the Two-factor tab: the networks its members may come from, in the admin and
//! in the API. An empty list means from anywhere. The list is edited as chips and saved with its own Save, closed until the
//! saved list is on the page; the server's reason for a refused entry, or for a list that would lock out the person saving it, stands
//! under the input.

use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::{tags_with_typed, TagsInput};
use crate::features::access::api as access_api;
use crate::i18n::t;
use crate::platform::focus;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_core::access::{ANON_ROLE, AUTHENTICATED_ROLE};
use headla_core::net::cidr::Network;
use headla_wire::access::Role;

/// Where the list being edited stands. Only an `Open` one can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Phase {
    #[default]
    Open,
    Saving,
    /// Saved, while the page still shows the role as it was before: until the read of the roles with this version ends.
    Saved(u64),
}

/// The list being edited on the tab of the role `id`, and the server's reason for refusing it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Addresses {
    id: String,
    list: Vec<String>,
    error: String,
    phase: Phase,
}

/// The list being edited: none until a chip changes. The page of the role holds it, so it outlives a look at another tab.
pub type AddressesDraft = Signal<Option<Addresses>>;

impl Addresses {
    /// What the block of `role` shows: the draft when it is this role's, else the role's own list.
    fn of(role: &Role, draft: &Option<Addresses>) -> Addresses {
        match draft {
            Some(d) if d.id == role.id => d.clone(),
            _ => Addresses {
                id: role.id.clone(),
                list: role.ip_allow.clone(),
                ..Addresses::default()
            },
        }
    }

    /// The list with the text still in the input, which becomes chips when it is saved.
    fn with_typed(self, typed: &str) -> Addresses {
        let list = tags_with_typed(&self.list, typed);
        Addresses { list, ..self }
    }

    /// Is a save of this list running, or its result not on the page yet?
    fn busy(&self) -> bool {
        self.phase != Phase::Open
    }

    /// Is there something to save?
    fn changed(&self, role: &Role) -> bool {
        !self.busy() && self.list != role.ip_allow
    }

    /// What the list on show means for the members: from anywhere, or only from its networks.
    fn help(&self) -> String {
        if self.list.is_empty() {
            t!("access-addresses-help")
        } else {
            t!("access-addresses-help-only")
        }
    }

    /// The entries of a refused list that are no network, read as the server reads them. None when it was refused for another reason.
    fn wrong(&self) -> Vec<String> {
        let refused = !self.error.is_empty();
        let bad = |entry: &&String| refused && Network::parse(entry).is_err();
        self.list.iter().filter(bad).cloned().collect()
    }
}

/// Does a list of addresses mean anything for this role? Not for the public role (nobody signed in) nor the signed-in role (it
/// stands for everybody): a limit there would be a limit on the whole server, which belongs to the network, not to a role.
pub fn addresses_shown(role: &Role) -> bool {
    role.id != ANON_ROLE && role.id != AUTHENTICATED_ROLE
}

/// The reason to show under the input: the server's sentence about the list, else its message.
fn reason(r: &Refused) -> String {
    let named = r.fields.iter().find(|f| f.field == "ip_allow");
    named.map_or_else(|| r.message.clone(), |f| f.message.clone())
}

/// Save `sent`, in a task that goes on when the tab or the page is left. `typed` is the text of the input, which is in `sent` already.
fn save(st: AppState, draft: AddressesDraft, typed: Signal<String>, sent: Addresses) {
    begin(draft, typed, sent.clone());
    dioxus::core::spawn_forever(save_now(st, draft, typed, sent));
}

/// The block shows `sent`, closed, and its input is empty.
fn begin(mut draft: AddressesDraft, mut typed: Signal<String>, sent: Addresses) {
    typed.set(String::new());
    draft.set(Some(Addresses {
        error: String::new(),
        phase: Phase::Saving,
        ..sent
    }));
}

/// Send the list. When it went through, the page's data is read again. When not, the list is open again with the server's reason, which is
/// a message too when the tab was left (its `typed` is gone then), because nobody sees the input.
async fn save_now(st: AppState, draft: AddressesDraft, typed: Signal<String>, sent: Addresses) {
    let answer = access_api::set_addresses(st, &sent.id, sent.list.clone()).await;
    let (error, phase) = match answer {
        Ok(()) => {
            st.bump();
            st.reload_abilities_soon();
            (String::new(), Phase::Saved(*st.version.peek()))
        }
        Err(r) => (reason(&r), Phase::Open),
    };
    if !error.is_empty() && typed.try_peek().is_err() {
        st.notify(format!("{}: {error}", t!("access-addresses")), true);
    }
    let end = Addresses {
        error,
        phase,
        ..sent
    };
    set_if_alive(draft, Some(end));
}

/// The page has read the roles as of `version`: a list saved before that is the role's own now, so its draft goes.
pub fn reloaded(mut draft: AddressesDraft, version: u64) {
    let phase = draft.peek().as_ref().map(|d| d.phase);
    if matches!(phase, Some(Phase::Saved(at)) if at <= version) {
        draft.set(None);
    }
}

/// The id of the block, which takes the focus when Cancel goes away.
const BLOCK: &str = "role-addresses";

/// The block: label, chips, help, the server's reason, and Cancel and Save.
#[component]
pub fn AddressesBlock(role: Role, locked: bool, draft: AddressesDraft) -> Element {
    let mut draft = draft;
    let typed = use_signal(String::new);
    let shown = Addresses::of(&role, &draft());
    let refused = !shown.error.is_empty();
    let before = shown.clone();
    rsx! {
        div { class: "divider" }
        div { class: "field role-addresses", id: BLOCK, tabindex: "-1", "data-testid": "role-addresses",
            div { class: "label", {t!("access-addresses")} }
            // No limit here: the server says how many networks a list may have.
            TagsInput {
                value: shown.list.clone(), testid: "role-addresses-input", aria_label: t!("access-addresses"), typed: Some(typed),
                // Nothing can be added to a list one may only read.
                placeholder: if locked { String::new() } else { t!("access-addresses-add") },
                describedby: if refused { "role-addresses-help role-addresses-error" } else { "role-addresses-help" },
                disabled: locked || shown.busy(), invalid: refused, wrong: shown.wrong(),
                onchange: move |list: Vec<String>| draft.set(Some(Addresses { list, error: String::new(), ..before.clone() })),
            }
            div { class: "description", id: "role-addresses-help", {shown.help()} }
            if refused {
                div { class: "error-text", id: "role-addresses-error", role: "alert", "data-testid": "role-addresses-error", "{shown.error}" }
            }
            if !locked { AddressesButtons { role, draft, typed } }
        }
    }
}

/// Save, on while the list, with the text still in the input, differs from the role's, and Cancel, there only then.
#[component]
fn AddressesButtons(role: Role, draft: AddressesDraft, typed: Signal<String>) -> Element {
    let st = use_context::<AppState>();
    let (mut draft, mut typed) = (draft, typed);
    let now = Addresses::of(&role, &draft()).with_typed(&typed());
    let (off, busy) = (!now.changed(&role), now.busy());
    // The input keeps the focus while a button is pressed. If it lost it, the typed text would become a chip between the press and the
    // release, and a new line of chips would move the button away from under the pointer.
    let keep_focus = |e: MouseEvent| e.prevent_default();
    let cancel = move |_| {
        typed.set(String::new());
        draft.set(None);
        focus::focus(BLOCK);
    };
    rsx! {
        div { class: "row end", style: "margin-top:0.75rem",
            if !off {
                button { class: "btn btn-default", r#type: "button", "data-testid": "role-addresses-cancel", onmousedown: keep_focus, onclick: cancel, {t!("common-cancel")} }
            }
            button { class: "btn btn-filled", r#type: "button", "data-testid": "role-addresses-save", disabled: off, "aria-busy": "{busy}", onmousedown: keep_focus, onclick: move |_| save(st, draft, typed, now.clone()), {t!("common-save")} }
        }
    }
}

#[cfg(test)]
#[path = "addresses_tests.rs"]
mod tests;
