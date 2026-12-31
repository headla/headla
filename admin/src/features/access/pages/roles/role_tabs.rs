//! The Two-factor and Details tabs of a role: the rule for second factors, and the name, key, description and delete. The name and
//! description are saved with Cancel and Save in the header of the page, as on the page of a person. Superuser is not a setting
//! (issue #508): the built-in Administrator role says what it is instead, and has no delete.

use super::access_policies::{policies_shown, PoliciesBlock};
use super::actions;
use super::addresses::{addresses_shown, AddressesBlock, AddressesDraft};
use super::base::{base_help, base_options, base_shown};
use super::details::{
    built_in_note, key_editable, panel_switch_editable, panel_switch_shown, Details,
};
use crate::app::state::AppState;
use crate::components::{Alert, Confirm, SelectField, Switch, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::access::KEY_MAX;
use headla_wire::access::{AccessPolicy, Role};

/// Two-factor sign-in for the people who hold the role.
#[component]
pub fn TwoFactorTab(role: Role, locked: bool, addresses: AddressesDraft) -> Element {
    let st = use_context::<AppState>();
    let id = role.id.clone();
    rsx! {
        // A person who may only read roles reads the switch in the read-only look of every settings form (issue #546).
        fieldset { class: "read-only-form", disabled: locked,
            div { class: "role-tab stack", "data-testid": "role-two-factor",
                p { class: "dimmed", style: "margin:0", {t!("access-two-factor-about")} }
                if role.built_in {
                    div { class: "description", {t!("access-two-factor-built-in")} }
                }
                Switch {
                    label: t!("access-roles-require-two-factor"), checked: role.require_two_factor, disabled: role.built_in || locked,
                    testid: "role-require-2fa", onchange: move |b: bool| actions::set_two_factor(st, id.clone(), b),
                }
                if addresses_shown(&role) { AddressesBlock { key: "{role.id}", role: role.clone(), locked, draft: addresses } }
            }
        }
    }
}

/// The name, description and key being edited on the Details tab: none until a field changes.
pub type DetailsDraft = Signal<Option<Details>>;

/// Cancel and Save of the Details tab in the header of the page, as on the page of a person (issue #508, review round 2).
#[component]
pub fn DetailsButtons(role: Role, draft: DetailsDraft) -> Element {
    let st = use_context::<AppState>();
    let mut draft = draft;
    // On while a save runs: Save is off, so a second press sends nothing (review round 1).
    let saving = use_signal(|| false);
    rsx! {
        button { class: "btn btn-default", r#type: "button", "data-testid": "role-details-cancel", onclick: move |_| draft.set(None), {t!("common-cancel")} }
        button {
            class: "btn btn-filled", r#type: "button", "data-testid": "role-details-save", disabled: saving(),
            onclick: move |_| actions::rename(st, role.clone(), draft, saving),
            {t!("common-save")}
        }
    }
}

/// The name and description (saved from the header), and the delete (not for a built-in role or the Administrator role). `locked`:
/// the person may only read roles, so the name and description are plain words, not fields (issue #546); `deletes`: the person may
/// delete roles.
#[component]
pub fn DetailsTab(
    role: Role,
    roles: Vec<Role>,
    access_policies: Vec<AccessPolicy>,
    draft: DetailsDraft,
    locked: bool,
    deletes: bool,
) -> Element {
    let id = role.id.clone();
    let delete = deletes && !role.built_in && !role.is_superuser;
    rsx! {
        div { class: "role-tab stack", "data-testid": "role-details",
            if role.built_in {
                div { class: "description", {built_in_note(&role, locked)} }
            }
            if role.is_superuser {
                Alert { title: t!("access-details-administrator-title"), testid: "role-administrator-note", {t!("access-details-administrator")} }
            }
            // The name, description and key of a built-in role cannot be changed by anyone, so for everyone they are text, not greyed
            // boxes (issue #495).
            if locked || role.built_in {
                DetailsRead { role: role.clone(), roles: roles.clone(), locked }
                // The built-in signed-in role keeps its words, but its switch is set here, saved with the header's Save.
                if built_in_switch(&role, locked) {
                    DetailsSwitch { role: role.clone(), draft }
                }
            } else {
                DetailsFields { role: role.clone(), roles, draft }
            }
            if policies_shown(&role) { PoliciesBlock { key: "{id}", role: role.clone(), policies: access_policies, locked } }
            // A person who may delete roles but not change them can still press it (issue #546 review).
            if delete { DeleteRole { id } }
        }
    }
}

/// The help under the key box, one short sentence a line (review round 1): that the key is fixed, or what it is for and how to type
/// one. A fixed key needs no typing rule (review of #239).
fn key_rule(fixed: bool) -> String {
    if fixed {
        return t!("access-details-key-fixed");
    }
    [
        t!("access-details-key-use"),
        t!("access-details-key-chars"),
        t!("access-details-key-marks"),
        t!("access-details-key-start"),
    ]
    .join("\n")
}

/// The name, key and description as plain words, for a person who may only read roles: no field, nothing greyed out. A built-in
/// role shows no key: nothing about it can be changed, and its key is a code word an editor has no use for (review of #239).
/// A reader types no key, so under a key stands only what it is for.
#[component]
fn DetailsRead(role: Role, roles: Vec<Role>, locked: bool) -> Element {
    let description = match role.description.as_str() {
        "" => t!("access-details-no-description"),
        d => d.to_string(),
    };
    let key = role.key.clone().unwrap_or_default();
    rsx! {
        dl { class: "kv details-read", "data-testid": "role-details-read",
            dt { {t!("common-name")} }
            dd { "data-testid": "role-name-read", "{role.name}" }
            if !role.built_in {
                dt { {t!("access-details-key")} }
                dd { class: "key-read",
                    if key.is_empty() {
                        div { class: "key-box empty", "data-testid": "role-key-read", {t!("access-details-no-key")} }
                    } else {
                        div { class: "key-box", "data-testid": "role-key-read", "{key}" }
                    }
                    // The value stands right under its label; what the key is for follows it (#914).
                    div { class: "description key-rule", {t!("access-details-key-use")} }
                }
            }
            dt { {t!("access-roles-description")} }
            dd { "data-testid": "role-description-read", "{description}" }
            if base_shown(&role) {
                dt { {t!("access-details-based-on")} }
                dd { class: "key-read",
                    div { "data-testid": "role-base-read", {base_name(&role, &roles)} }
                    div { class: "description key-rule", {base_help(&role.based_on.clone().unwrap_or_default(), &roles)} }
                }
            }
            if panel_switch_shown(&role) && !panel_switch_editable(&role, locked) {
                dt { {t!("access-details-admin-access")} }
                dd { class: "key-read",
                    div { "data-testid": "role-admin-access-read", if role.admin_access { {t!("common-yes")} } else { {t!("common-no")} } }
                    // Beside a plain value there is no switch to speak of: the sentence fits "Yes" and "No".
                    div { class: "description key-rule", "data-testid": "role-admin-access-help", {t!("access-details-admin-access-read-help")} }
                }
            }
        }
    }
}

/// Does the built-in role of this page show its switch as a control (the words stay plain)?
fn built_in_switch(role: &Role, locked: bool) -> bool {
    role.built_in && panel_switch_editable(role, locked)
}

/// "May use the admin" of a built-in role, saved with Save in the header.
#[component]
fn DetailsSwitch(role: Role, draft: DetailsDraft) -> Element {
    let shown = Details::of(&role, &draft());
    rsx! {
        Switch {
            label: t!("access-details-admin-access"), checked: shown.admin_access, testid: "role-admin-access",
            description: t!("access-details-admin-access-help"),
            onchange: move |b: bool| edit(draft, &role, |d| d.admin_access = b),
        }
    }
}

/// Change one value of the Details draft of `role` (starting from the role's own values).
fn edit(mut draft: DetailsDraft, role: &Role, f: impl FnOnce(&mut Details)) {
    let mut d = Details::of(role, &draft());
    f(&mut d);
    draft.set(Some(d));
}

/// The name, key and description fields of a person who may change roles; a change is kept in `draft` until Save in the header.
/// The key is under the name (issue #419), with its rule in words; a built-in role shows its key and cannot change it, and a key the
/// server refuses is said under the box.
#[component]
fn DetailsFields(role: Role, roles: Vec<Role>, draft: DetailsDraft) -> Element {
    let shown = Details::of(&role, &draft());
    let fixed = !key_editable(&role);
    let (r1, r2, r3, r4, r5) = (
        role.clone(),
        role.clone(),
        role.clone(),
        role.clone(),
        role.clone(),
    );
    rsx! {
        TextField {
            label: t!("common-name"), value: shown.name.clone(), disabled: role.built_in, testid: "role-name-input",
            oninput: move |v| edit(draft, &r1, |d| d.name = v),
        }
        TextField {
            label: t!("access-details-key"), value: shown.key.clone(), disabled: fixed, testid: "role-key-input",
            description: key_rule(fixed), error: shown.key_error.clone(), max_length: Some(KEY_MAX as u32),
            placeholder: t!("access-details-no-key"),
            oninput: move |v| edit(draft, &r2, |d| {
                d.key = v;
                d.key_error.clear();
            }),
        }
        TextField {
            label: t!("access-roles-description"), value: shown.description.clone(), disabled: role.built_in, testid: "role-description-input",
            oninput: move |v| edit(draft, &r3, |d| d.description = v),
        }
        if base_shown(&role) {
            SelectField {
                label: t!("access-details-based-on"), value: shown.based_on.clone(), testid: "role-based-on", options: base_choices(&role, &roles),
                description: base_help(&shown.based_on, &roles), error: shown.base_error.clone(),
                onchange: move |v: String| edit(draft, &r5, |d| {
                    d.based_on = v;
                    d.base_error.clear();
                }),
            }
        }
        if panel_switch_shown(&role) {
            Switch {
                label: t!("access-details-admin-access"), checked: shown.admin_access, testid: "role-admin-access",
                description: t!("access-details-admin-access-help"),
                onchange: move |b: bool| edit(draft, &r4, |d| d.admin_access = b),
            }
        }
    }
}

/// The options of "Based on": None, then the roles that can be a base.
fn base_choices(role: &Role, roles: &[Role]) -> Vec<(String, String)> {
    std::iter::once((String::new(), t!("access-details-based-on-none")))
        .chain(
            base_options(role, roles)
                .into_iter()
                .map(|r| (r.id.clone(), r.name.clone())),
        )
        .collect()
}

/// The name of the base of `role`, or "None".
fn base_name(role: &Role, roles: &[Role]) -> String {
    role.based_on
        .as_deref()
        .and_then(|id| roles.iter().find(|r| r.id == id))
        .map_or_else(|| t!("access-details-based-on-none"), |r| r.name.clone())
}

/// The delete of a role at the end of its Details tab, which asks first.
#[component]
fn DeleteRole(id: String) -> Element {
    let st = use_context::<AppState>();
    let mut confirm = use_signal(|| false);
    rsx! {
        div { class: "divider" }
        button { class: "btn btn-danger btn-sm", r#type: "button", "data-testid": "role-delete", onclick: move |_| confirm.set(true), {t!("access-roles-delete-role")} }
        if confirm() {
            Confirm {
                title: t!("access-roles-delete-role-2"), text: t!("access-roles-its-grants-and-row-policies"), confirm_label: t!("access-roles-delete-role"),
                on_confirm: move |_| actions::delete_role(st, id.clone(), confirm), on_close: move |_| confirm.set(false),
            }
        }
    }
}
